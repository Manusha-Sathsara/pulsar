//! Bounded bottleneck and resource spike event log with per-source cooldown.

use std::collections::{HashMap, VecDeque};

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::telemetry::SystemSnapshot;

use super::health::memory_used_pct;

const MAX_SPIKE_EVENTS: usize = 50;
const DEFAULT_CPU_THRESHOLD_PCT: f32 = 70.0;
const DEFAULT_MEM_THRESHOLD_PCT: f32 = 85.0;
const SINGLE_APP_CPU_THRESHOLD_PCT: f32 = 35.0;
const DEFAULT_COOLDOWN_SECS: i64 = 30;

/// Recorded resource bottleneck or single-application spike event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpikeEvent {
    /// UTC timestamp when the spike was observed.
    pub timestamp: DateTime<Utc>,
    /// Application display name or `"System"` for global CPU/RAM bottlenecks.
    pub app_name: String,
    /// Metric that spiked (`"CPU"` or `"RAM"`).
    pub metric: String,
    /// Observed percentage value (`0.0..=100.0`).
    pub value_pct: f32,
    /// Plain-English description of the bottleneck.
    pub detail: String,
}

/// Bounded ring buffer of recent [`SpikeEvent`]s with cooldown-based deduplication.
#[derive(Debug, Clone)]
pub struct SpikeLog {
    events: VecDeque<SpikeEvent>,
    cpu_threshold_pct: f32,
    mem_threshold_pct: f32,
    app_cpu_threshold_pct: f32,
    cooldown: Duration,
    last_logged: HashMap<String, DateTime<Utc>>,
}

impl Default for SpikeLog {
    fn default() -> Self {
        Self::new()
    }
}

impl SpikeLog {
    /// Creates a new [`SpikeLog`] with default thresholds (70% CPU, 85% RAM, 30s cooldown).
    #[must_use]
    pub fn new() -> Self {
        Self::with_thresholds(DEFAULT_CPU_THRESHOLD_PCT, DEFAULT_MEM_THRESHOLD_PCT)
    }

    /// Creates a new [`SpikeLog`] with custom system CPU and RAM alert thresholds.
    #[must_use]
    pub fn with_thresholds(cpu_threshold_pct: f32, mem_threshold_pct: f32) -> Self {
        Self {
            events: VecDeque::with_capacity(MAX_SPIKE_EVENTS),
            cpu_threshold_pct: cpu_threshold_pct.clamp(10.0, 100.0),
            mem_threshold_pct: mem_threshold_pct.clamp(10.0, 100.0),
            app_cpu_threshold_pct: SINGLE_APP_CPU_THRESHOLD_PCT,
            cooldown: Duration::seconds(DEFAULT_COOLDOWN_SECS),
            last_logged: HashMap::new(),
        }
    }

    /// Updates the system CPU and RAM alert thresholds dynamically.
    pub fn set_thresholds(&mut self, cpu_threshold_pct: f32, mem_threshold_pct: f32) {
        self.cpu_threshold_pct = cpu_threshold_pct.clamp(10.0, 100.0);
        self.mem_threshold_pct = mem_threshold_pct.clamp(10.0, 100.0);
    }

    /// Inspects a [`SystemSnapshot`] and logs any CPU, RAM, or single-app CPU spikes
    /// that are outside their cooldown window.
    pub fn record_snapshot(&mut self, snapshot: &SystemSnapshot) {
        let now = snapshot.timestamp;

        if snapshot.total_cpu_pct >= self.cpu_threshold_pct {
            let top_app = snapshot
                .groups
                .iter()
                .max_by(|a, b| a.total_cpu_pct.total_cmp(&b.total_cpu_pct))
                .map_or_else(
                    || "multiple processes".to_string(),
                    |g| format!("{} at {:.0}%", g.display_name, g.total_cpu_pct),
                );
            self.push_with_cooldown(
                "system:cpu",
                SpikeEvent {
                    timestamp: now,
                    app_name: "System".to_string(),
                    metric: "CPU".to_string(),
                    value_pct: snapshot.total_cpu_pct,
                    detail: format!(
                        "System CPU reached {:.0}% (top: {top_app})",
                        snapshot.total_cpu_pct
                    ),
                },
            );
        }

        let ram_pct = memory_used_pct(snapshot);
        if ram_pct >= self.mem_threshold_pct {
            self.push_with_cooldown(
                "system:ram",
                SpikeEvent {
                    timestamp: now,
                    app_name: "System".to_string(),
                    metric: "RAM".to_string(),
                    value_pct: ram_pct,
                    detail: format!("Physical memory usage reached {ram_pct:.0}%"),
                },
            );
        }

        for group in &snapshot.groups {
            if !group.is_protected && group.total_cpu_pct >= self.app_cpu_threshold_pct {
                let key = format!("app:cpu:{}", group.id);
                self.push_with_cooldown(
                    &key,
                    SpikeEvent {
                        timestamp: now,
                        app_name: group.display_name.clone(),
                        metric: "CPU".to_string(),
                        value_pct: group.total_cpu_pct,
                        detail: format!(
                            "{} spiked to {:.0}% CPU",
                            group.display_name, group.total_cpu_pct
                        ),
                    },
                );
            }
        }
    }

    /// Returns the recorded [`SpikeEvent`]s in chronological order (oldest first, newest last).
    #[must_use]
    pub fn events(&self) -> &VecDeque<SpikeEvent> {
        &self.events
    }

    /// Returns the number of recorded events.
    #[must_use]
    pub fn len(&self) -> usize {
        self.events.len()
    }

    /// Returns `true` if no spike events have been recorded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Clears all recorded spike events and cooldown history.
    pub fn clear(&mut self) {
        self.events.clear();
        self.last_logged.clear();
    }

    fn push_with_cooldown(&mut self, key: &str, event: SpikeEvent) {
        if let Some(&prev) = self.last_logged.get(key) {
            if event.timestamp - prev < self.cooldown {
                return;
            }
        }
        self.last_logged.insert(key.to_string(), event.timestamp);

        if self.events.len() >= MAX_SPIKE_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(event);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::{AppCategory, AppGroup};

    fn make_snapshot(
        timestamp: DateTime<Utc>,
        cpu: f32,
        ram_pct: f32,
        app_id: Option<(&str, f32)>,
    ) -> SystemSnapshot {
        let total_mem = 10_000_000_000_u64;
        let groups = app_id.map_or_default(|(id, app_cpu)| {
            vec![AppGroup {
                id: id.to_string(),
                display_name: id.to_string(),
                category: AppCategory::Other,
                total_cpu_pct: app_cpu,
                total_memory_bytes: 500_000_000,
                total_disk_bps: 0,
                combined_impact_pct: app_cpu,
                pids: vec![101],
                processes: Vec::new(),
                is_protected: false,
            }]
        });

        SystemSnapshot {
            timestamp,
            total_cpu_pct: cpu,
            total_memory_bytes: total_mem,
            used_memory_bytes: ((total_mem as f32) * (ram_pct / 100.0)) as u64,
            total_swap_bytes: 0,
            used_swap_bytes: 0,
            cpu_cores: 8,
            host_name: "test".to_string(),
            os_version: "Windows".to_string(),
            groups,
            processes: Vec::new(),
        }
    }

    #[test]
    fn logs_cpu_ram_and_app_spikes_with_cooldown() {
        let mut log = SpikeLog::new();
        let t0 = Utc::now();

        log.record_snapshot(&make_snapshot(t0, 82.0, 90.0, Some(("Encoder", 45.0))));
        assert_eq!(log.len(), 3);

        // 5 seconds later: within 30s cooldown -> should not duplicate.
        let t1 = t0 + Duration::seconds(5);
        log.record_snapshot(&make_snapshot(t1, 85.0, 91.0, Some(("Encoder", 48.0))));
        assert_eq!(log.len(), 3);

        // 35 seconds later: outside cooldown -> logs new events.
        let t2 = t0 + Duration::seconds(35);
        log.record_snapshot(&make_snapshot(t2, 85.0, 91.0, Some(("Encoder", 48.0))));
        assert_eq!(log.len(), 6);
    }

    #[test]
    fn enforces_bounded_ring_of_50_events() {
        let mut log = SpikeLog::new();
        let t0 = Utc::now();

        for i in 0..75_i64 {
            let ts = t0 + Duration::seconds(i * 40);
            log.record_snapshot(&make_snapshot(ts, 80.0, 50.0, None));
        }

        assert_eq!(log.len(), MAX_SPIKE_EVENTS);
    }
}
