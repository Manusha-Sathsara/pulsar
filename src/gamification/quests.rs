//! Session quests, achievements, and reclaimed resource tracking.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::load_tier::LoadTier;

/// Completion status of a session quest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QuestStatus {
    /// Quest is currently in progress.
    Active,
    /// Quest objective has been fulfilled.
    Completed,
}

/// A short-lived session objective rewarding XP when completed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Quest {
    /// Stable quest identifier.
    pub id: String,
    /// Short display title.
    pub title: String,
    /// Objective description.
    pub description: String,
    /// Normalized progress in `0.0..=1.0`.
    pub progress: f32,
    /// XP awarded upon completion.
    pub xp_reward: u64,
    /// Current completion state.
    pub status: QuestStatus,
}

/// Persistent milestone achievement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Achievement {
    /// Stable achievement identifier.
    pub id: String,
    /// Achievement display title.
    pub title: String,
    /// Description of how to unlock the achievement.
    pub description: String,
    /// Whether the achievement has been unlocked.
    pub unlocked: bool,
    /// Timestamp when the achievement was unlocked, if applicable.
    pub unlocked_at: Option<DateTime<Utc>>,
}

/// Tracks active session quests, achievements, and reclaimed system resources.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestTracker {
    /// Active and completed quests for the current session.
    pub quests: Vec<Quest>,
    /// Milestone achievements.
    pub achievements: Vec<Achievement>,
    /// Total RAM reclaimed in this session (bytes).
    pub reclaimed_ram_bytes: u64,
    /// Cumulative CPU percentage reclaimed in this session.
    pub reclaimed_cpu_pct: f32,
    /// Current consecutive Zen-tier duration in seconds.
    pub zen_streak_secs: f32,
    /// Number of Boss Hogs or heavy processes tamed in this session.
    pub processes_tamed: u32,
}

impl Default for QuestTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl QuestTracker {
    /// Creates a new [`QuestTracker`] populated with default session quests and achievements.
    #[must_use]
    pub fn new() -> Self {
        Self {
            quests: vec![
                Quest {
                    id: "trim_the_herd".to_string(),
                    title: "Trim the Herd".to_string(),
                    description: "Reclaim 256 MB of physical RAM from heavy apps".to_string(),
                    progress: 0.0,
                    xp_reward: 120,
                    status: QuestStatus::Active,
                },
                Quest {
                    id: "zen_streak".to_string(),
                    title: "Zen Streak".to_string(),
                    description: "Maintain Zen load tier for 30 consecutive seconds".to_string(),
                    progress: 0.0,
                    xp_reward: 100,
                    status: QuestStatus::Active,
                },
                Quest {
                    id: "watchlist_guardian".to_string(),
                    title: "Watchlist Guardian".to_string(),
                    description: "Pin at least 1 application to your Watchlist".to_string(),
                    progress: 0.0,
                    xp_reward: 75,
                    status: QuestStatus::Active,
                },
            ],
            achievements: vec![
                Achievement {
                    id: "first_reclaim".to_string(),
                    title: "Clean Sweep".to_string(),
                    description: "Reclaim memory or CPU by terminating a runaway app".to_string(),
                    unlocked: false,
                    unlocked_at: None,
                },
                Achievement {
                    id: "zen_master".to_string(),
                    title: "Orbital Calm".to_string(),
                    description: "Hold Zen tier for 60 seconds".to_string(),
                    unlocked: false,
                    unlocked_at: None,
                },
            ],
            reclaimed_ram_bytes: 0,
            reclaimed_cpu_pct: 0.0,
            zen_streak_secs: 0.0,
            processes_tamed: 0,
        }
    }

    /// Records reclaimed RAM and CPU after terminating a process or application group.
    pub fn record_reclaim(&mut self, ram_bytes: u64, cpu_pct: f32) {
        self.reclaimed_ram_bytes = self.reclaimed_ram_bytes.saturating_add(ram_bytes);
        self.reclaimed_cpu_pct += cpu_pct.max(0.0);
        self.processes_tamed = self.processes_tamed.saturating_add(1);
        self.unlock_achievement("first_reclaim");
    }

    /// Advances quest and achievement progress for the current tick.
    ///
    /// Returns the total XP newly earned from quests completed during this update.
    pub fn update(&mut self, tier: LoadTier, elapsed_secs: f32, watchlist_count: usize) -> u64 {
        const TRIM_TARGET_BYTES: f32 = 256.0 * 1024.0 * 1024.0;
        const ZEN_TARGET_SECS: f32 = 30.0;

        if tier == LoadTier::Zen {
            self.zen_streak_secs += elapsed_secs.max(0.0);
        } else {
            self.zen_streak_secs = 0.0;
        }

        if self.zen_streak_secs >= 60.0 {
            self.unlock_achievement("zen_master");
        }

        let mut earned_xp = 0_u64;

        for quest in &mut self.quests {
            if quest.status == QuestStatus::Completed {
                continue;
            }

            let new_progress = match quest.id.as_str() {
                "trim_the_herd" => (self.reclaimed_ram_bytes as f32 / TRIM_TARGET_BYTES).min(1.0),
                "zen_streak" => (self.zen_streak_secs / ZEN_TARGET_SECS).min(1.0),
                "watchlist_guardian" => {
                    if watchlist_count >= 1 {
                        1.0
                    } else {
                        0.0
                    }
                }
                _ => quest.progress,
            };

            quest.progress = new_progress.clamp(0.0, 1.0);
            if quest.progress >= 1.0 {
                quest.status = QuestStatus::Completed;
                earned_xp = earned_xp.saturating_add(quest.xp_reward);
            }
        }

        earned_xp
    }

    fn unlock_achievement(&mut self, id: &str) {
        if let Some(ach) = self
            .achievements
            .iter_mut()
            .find(|a| a.id == id && !a.unlocked)
        {
            ach.unlocked = true;
            ach.unlocked_at = Some(Utc::now());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quests_complete_and_award_xp() {
        let mut tracker = QuestTracker::new();
        let xp1 = tracker.update(LoadTier::Zen, 31.0, 1);
        // Both zen_streak (100 XP) and watchlist_guardian (75 XP) should complete.
        assert_eq!(xp1, 175);

        tracker.record_reclaim(300 * 1024 * 1024, 15.0);
        let xp2 = tracker.update(LoadTier::Flow, 1.0, 1);
        assert_eq!(xp2, 120);
        assert!(tracker
            .achievements
            .iter()
            .any(|a| a.id == "first_reclaim" && a.unlocked));
    }
}
