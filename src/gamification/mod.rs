//! Gamification engine unifying health score, load tiers, Boss Hogs, quests, and XP.

pub mod boss_hog;
pub mod health;
pub mod load_tier;
pub mod progression;
pub mod quests;

use std::path::PathBuf;

use chrono::{DateTime, Utc};
use tracing::warn;

use crate::config::UserSettings;
use crate::telemetry::SystemSnapshot;

pub use boss_hog::{detect_boss_hogs, BossHog};
pub use health::calculate_health_score;
pub use load_tier::{LoadTier, LoadTierTracker};
pub use progression::PlayerProfile;
pub use quests::{Achievement, Quest, QuestStatus, QuestTracker};

/// Orchestrates all gamification subsystems on each incoming [`SystemSnapshot`].
#[derive(Debug, Clone)]
pub struct GamificationEngine {
    /// Latest computed system health score (`0..=100`).
    pub health_score: u8,
    /// Load tier tracker with hysteresis.
    pub load_tier_tracker: LoadTierTracker,
    /// Currently detected Boss Hogs (top 0–3 heavyweights).
    pub boss_hogs: Vec<BossHog>,
    /// Session quest and achievement tracker.
    pub quest_tracker: QuestTracker,
    /// Persistent player XP and lifetime stats.
    pub profile: PlayerProfile,
    last_tick: Option<DateTime<Utc>>,
    state_path: Option<PathBuf>,
}

impl GamificationEngine {
    /// Creates a new [`GamificationEngine`], loading persisted [`PlayerProfile`] if `state_path`
    /// is provided and exists.
    #[must_use]
    pub fn new(state_path: Option<PathBuf>) -> Self {
        let profile = state_path
            .as_deref()
            .map_or_else(PlayerProfile::default, PlayerProfile::load_from_path);

        Self {
            health_score: 100,
            load_tier_tracker: LoadTierTracker::default(),
            boss_hogs: Vec::new(),
            quest_tracker: QuestTracker::new(),
            profile,
            last_tick: None,
            state_path,
        }
    }

    /// Returns the current [`LoadTier`].
    #[must_use]
    pub const fn current_tier(&self) -> LoadTier {
        self.load_tier_tracker.current()
    }

    /// Updates health score, load tier, Boss Hogs, quests, and XP from a [`SystemSnapshot`].
    pub fn update(
        &mut self,
        snapshot: &SystemSnapshot,
        settings: &UserSettings,
        watchlist_count: usize,
    ) {
        self.health_score = calculate_health_score(snapshot);

        let ram_pct = if snapshot.total_memory_bytes > 0 {
            (snapshot.used_memory_bytes as f32 / snapshot.total_memory_bytes as f32) * 100.0
        } else {
            0.0
        };
        let composite_load = 0.60 * snapshot.total_cpu_pct + 0.40 * ram_pct;
        let tier = self.load_tier_tracker.update(composite_load);

        self.boss_hogs = detect_boss_hogs(
            snapshot,
            settings.boss_cpu_threshold_pct,
            settings.boss_mem_threshold_pct,
        );

        let elapsed_secs = self.last_tick.map_or(1.0, |prev| {
            let ms = snapshot
                .timestamp
                .signed_duration_since(prev)
                .num_milliseconds();
            (ms.max(0) as f32 / 1000.0).min(10.0)
        });
        self.last_tick = Some(snapshot.timestamp);

        let quest_xp = self
            .quest_tracker
            .update(tier, elapsed_secs, watchlist_count);

        let streak_secs = self.quest_tracker.zen_streak_secs as u64;
        if streak_secs > self.profile.best_zen_streak_secs {
            self.profile.best_zen_streak_secs = streak_secs;
        }

        if quest_xp > 0 {
            self.profile.add_xp(quest_xp);
            self.persist_profile();
        }
    }

    /// Records reclaimed RAM and CPU after a user-initiated process termination.
    pub fn record_process_reclaimed(&mut self, ram_bytes: u64, cpu_pct: f32) {
        self.quest_tracker.record_reclaim(ram_bytes, cpu_pct);
        self.profile.total_reclaimed_mb += ram_bytes as f64 / (1024.0 * 1024.0);
        self.profile.bosses_tamed = self.profile.bosses_tamed.saturating_add(1);
        self.profile.add_xp(25);
        self.persist_profile();
    }

    /// Persists [`PlayerProfile`] to `state_path` if configured, logging a warning on failure.
    pub fn persist_profile(&self) {
        if let Some(path) = &self.state_path {
            if let Err(err) = self.profile.save_to_path(path) {
                warn!(path = %path.display(), error = %err, "failed to save player state");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;
    use crate::telemetry::{AppCategory, AppGroup};

    fn test_snapshot(ts: DateTime<Utc>, cpu: f32, used_mem_gb: u64) -> SystemSnapshot {
        let total_mem = 16 * 1024 * 1024 * 1024_u64;
        SystemSnapshot {
            timestamp: ts,
            total_cpu_pct: cpu,
            total_memory_bytes: total_mem,
            used_memory_bytes: used_mem_gb * 1024 * 1024 * 1024,
            total_swap_bytes: 0,
            used_swap_bytes: 0,
            cpu_cores: 8,
            host_name: "test".to_string(),
            os_version: "Windows".to_string(),
            groups: vec![AppGroup {
                id: "chrome".to_string(),
                display_name: "Chrome".to_string(),
                category: AppCategory::Browser,
                total_cpu_pct: cpu,
                total_memory_bytes: used_mem_gb * 1024 * 1024 * 1024,
                total_disk_bps: 0,
                combined_impact_pct: cpu,
                pids: vec![1001],
                processes: Vec::new(),
                is_protected: false,
            }],
            processes: Vec::new(),
        }
    }

    #[test]
    fn engine_updates_tier_boss_hogs_and_reclaim_stats() {
        let mut engine = GamificationEngine::new(None);
        let settings = UserSettings::default();
        let t0 = Utc::now();

        let idle = test_snapshot(t0, 8.0, 2);
        engine.update(&idle, &settings, 1);
        assert_eq!(engine.current_tier(), LoadTier::Zen);
        assert!(engine.health_score >= 85);
        assert_eq!(engine.boss_hogs, []);

        let busy = test_snapshot(t0 + Duration::seconds(1), 85.0, 12);
        engine.update(&busy, &settings, 1);
        assert_eq!(engine.current_tier(), LoadTier::Overdrive);
        assert_eq!(engine.boss_hogs.len(), 1);

        engine.record_process_reclaimed(512 * 1024 * 1024, 40.0);
        assert_eq!(engine.profile.bosses_tamed, 1);
        assert!(engine.profile.xp >= 25);
    }
}
