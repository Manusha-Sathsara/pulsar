//! System health score, load status classification with hysteresis, and plain-English summaries.

use serde::{Deserialize, Serialize};

use crate::telemetry::SystemSnapshot;

/// Overall system resource status tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum SystemStatus {
    /// Quiet, low-utilization baseline (< 25% load).
    #[default]
    Optimal,
    /// Healthy active workload (25%–50% load).
    Moderate,
    /// Elevated sustained workload (50%–72% load).
    Elevated,
    /// Heavy resource pressure (72%–88% load).
    HighLoad,
    /// Severe saturation (>= 88% load).
    Critical,
}

impl SystemStatus {
    /// Returns a human-readable label for the status.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Optimal => "Optimal",
            Self::Moderate => "Moderate",
            Self::Elevated => "Elevated",
            Self::HighLoad => "High Load",
            Self::Critical => "Critical",
        }
    }

    /// Maps a raw composite load percentage (`0.0..=100.0`) to a [`SystemStatus`] without hysteresis.
    #[must_use]
    pub fn from_load_pct(load_pct: f32) -> Self {
        let pct = load_pct.clamp(0.0, 100.0);
        if pct < 25.0 {
            Self::Optimal
        } else if pct < 50.0 {
            Self::Moderate
        } else if pct < 72.0 {
            Self::Elevated
        } else if pct < 88.0 {
            Self::HighLoad
        } else {
            Self::Critical
        }
    }

    const fn rank(self) -> u8 {
        match self {
            Self::Optimal => 0,
            Self::Moderate => 1,
            Self::Elevated => 2,
            Self::HighLoad => 3,
            Self::Critical => 4,
        }
    }

    const fn upper_threshold(self) -> f32 {
        match self {
            Self::Optimal => 25.0,
            Self::Moderate => 50.0,
            Self::Elevated => 72.0,
            Self::HighLoad => 88.0,
            Self::Critical => 101.0,
        }
    }

    const fn lower_threshold(self) -> f32 {
        match self {
            Self::Optimal => -1.0,
            Self::Moderate => 25.0,
            Self::Elevated => 50.0,
            Self::HighLoad => 72.0,
            Self::Critical => 88.0,
        }
    }
}

/// Tracks the active [`SystemStatus`] using a hysteresis deadband to prevent rapid flickering.
#[derive(Debug, Clone)]
pub struct StatusTracker {
    current: SystemStatus,
    hysteresis_margin: f32,
}

impl Default for StatusTracker {
    fn default() -> Self {
        Self::new(4.0)
    }
}

impl StatusTracker {
    /// Creates a new [`StatusTracker`] with the given deadband margin in percentage points.
    #[must_use]
    pub fn new(hysteresis_margin: f32) -> Self {
        Self {
            current: SystemStatus::Optimal,
            hysteresis_margin: hysteresis_margin.max(0.0),
        }
    }

    /// Returns the current [`SystemStatus`].
    #[must_use]
    pub const fn current(&self) -> SystemStatus {
        self.current
    }

    /// Updates the tracked status from a composite load percentage (`0.0..=100.0`) and returns it.
    ///
    /// Stepping *down* to a calmer status requires dropping at least `hysteresis_margin` below the
    /// boundary; stepping *up* triggers immediately once the threshold is crossed.
    pub fn update(&mut self, load_pct: f32) -> SystemStatus {
        let pct = load_pct.clamp(0.0, 100.0);
        let candidate = SystemStatus::from_load_pct(pct);

        if candidate.rank() > self.current.rank() {
            if pct >= self.current.upper_threshold() {
                self.current = candidate;
            }
        } else if candidate.rank() < self.current.rank() {
            // Require dropping cleanly below the lower boundary to avoid oscillating on noise.
            if pct < (self.current.lower_threshold() - self.hysteresis_margin) {
                self.current = candidate;
            }
        }

        self.current
    }
}

/// Computes an overall system health score in `0..=100` from a [`SystemSnapshot`].
///
/// Combines weighted CPU headroom, physical RAM headroom, swap pressure penalty,
/// and a concentration penalty if a single non-protected app dominates system resources.
#[must_use]
pub fn calculate_health_score(snapshot: &SystemSnapshot) -> u8 {
    let cpu_headroom = 100.0 - snapshot.total_cpu_pct.clamp(0.0, 100.0);

    let ram_used_pct = memory_used_pct(snapshot);
    let ram_headroom = 100.0 - ram_used_pct;

    let swap_used_pct = if snapshot.total_swap_bytes > 0 {
        (snapshot.used_swap_bytes as f32 / snapshot.total_swap_bytes as f32 * 100.0)
            .clamp(0.0, 100.0)
    } else {
        0.0
    };

    let base_score = 0.50 * cpu_headroom + 0.50 * ram_headroom;
    // Swap thrashing degrades responsiveness even when CPU is idle.
    let swap_penalty = swap_used_pct * 0.15;

    // Penalize single-app resource monopolies above 40% combined impact.
    let top_hog_impact = snapshot
        .groups
        .iter()
        .filter(|g| !g.is_protected)
        .map(|g| g.combined_impact_pct)
        .fold(0.0_f32, f32::max);
    let concentration_penalty = ((top_hog_impact - 40.0).max(0.0) * 0.25).min(12.0);

    let score = (base_score - swap_penalty - concentration_penalty).clamp(0.0, 100.0);
    score.round() as u8
}

/// Generates a concise, plain-English diagnosis of current system health.
#[must_use]
pub fn status_summary(snapshot: &SystemSnapshot, score: u8) -> String {
    let cpu = snapshot.total_cpu_pct.clamp(0.0, 100.0);
    let ram_pct = memory_used_pct(snapshot);

    if score >= 85 {
        return "Your PC is running smoothly with plenty of memory headroom.".to_string();
    }

    if score >= 65 {
        if ram_pct >= 70.0 {
            return format!(
                "System is responsive, though memory usage is climbing ({ram_pct:.0}% used)."
            );
        }
        if cpu >= 60.0 {
            return format!("System is handling an active CPU workload ({cpu:.0}% total).");
        }
        return "Your PC is running well under a moderate workload.".to_string();
    }

    if score >= 45 {
        if ram_pct >= 80.0 {
            return format!(
                "Memory headroom is getting tight ({ram_pct:.0}% used); closing unused apps may help."
            );
        }
        return format!("System load is elevated ({cpu:.0}% CPU, {ram_pct:.0}% RAM).");
    }

    if score >= 25 {
        if let Some(top) = snapshot.groups.iter().find(|g| !g.is_protected) {
            if top.combined_impact_pct >= 30.0 {
                return format!(
                    "Heavy load detected — {} is using significant resources ({:.0}% CPU).",
                    top.display_name, top.total_cpu_pct
                );
            }
        }
        return "Heavy resource pressure; responsiveness may feel sluggish.".to_string();
    }

    "Critical resource saturation — CPU or memory is nearly exhausted.".to_string()
}

pub(crate) fn memory_used_pct(snapshot: &SystemSnapshot) -> f32 {
    if snapshot.total_memory_bytes > 0 {
        (snapshot.used_memory_bytes as f32 / snapshot.total_memory_bytes as f32 * 100.0)
            .clamp(0.0, 100.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::telemetry::{AppCategory, AppGroup};

    fn make_snapshot(cpu: f32, ram_pct: f32, swap_pct: f32, hog_impact: f32) -> SystemSnapshot {
        let total_mem = 10_000_000_000_u64;
        let total_swap = 4_000_000_000_u64;
        let groups = if hog_impact > 0.0 {
            vec![AppGroup {
                id: "chrome".to_string(),
                display_name: "Chrome".to_string(),
                category: AppCategory::Browser,
                total_cpu_pct: hog_impact,
                total_memory_bytes: 2_000_000_000,
                total_disk_bps: 0,
                combined_impact_pct: hog_impact,
                pids: vec![123],
                processes: Vec::new(),
                is_protected: false,
            }]
        } else {
            Vec::new()
        };

        SystemSnapshot {
            timestamp: Utc::now(),
            total_cpu_pct: cpu,
            total_memory_bytes: total_mem,
            used_memory_bytes: ((total_mem as f32) * (ram_pct / 100.0)) as u64,
            total_swap_bytes: total_swap,
            used_swap_bytes: ((total_swap as f32) * (swap_pct / 100.0)) as u64,
            cpu_cores: 8,
            host_name: "test".to_string(),
            os_version: "Windows".to_string(),
            groups,
            processes: Vec::new(),
        }
    }

    #[test]
    fn idle_system_scores_near_100() {
        let snap = make_snapshot(5.0, 20.0, 0.0, 5.0);
        let score = calculate_health_score(&snap);
        assert!(score >= 85);
        assert!(status_summary(&snap, score).contains("smoothly"));
    }

    #[test]
    fn overloaded_system_scores_low() {
        let snap = make_snapshot(95.0, 92.0, 80.0, 75.0);
        let score = calculate_health_score(&snap);
        assert!(score <= 10);
        assert!(status_summary(&snap, score).contains("Critical"));
    }

    #[test]
    fn hysteresis_prevents_flicker_near_boundary() {
        let mut tracker = StatusTracker::new(4.0);
        assert_eq!(tracker.update(20.0), SystemStatus::Optimal);

        // Crosses 25% -> enters Moderate.
        assert_eq!(tracker.update(26.0), SystemStatus::Moderate);

        // Dips slightly to 23% (within 4% deadband of 25%) -> stays Moderate.
        assert_eq!(tracker.update(23.0), SystemStatus::Moderate);

        // Drops cleanly below 21% -> returns to Optimal.
        assert_eq!(tracker.update(20.5), SystemStatus::Optimal);
    }

    #[test]
    fn summary_mentions_top_consumer_under_heavy_load() {
        let snap = make_snapshot(75.0, 60.0, 0.0, 65.0);
        let score = 30;
        let msg = status_summary(&snap, score);
        assert!(msg.contains("Chrome"));
    }
}
