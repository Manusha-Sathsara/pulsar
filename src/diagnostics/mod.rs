//! System diagnostics engine unifying health scoring, process knowledge, optimization, and spike logging.

pub mod health;
pub mod optimizer;
pub mod process_kb;
pub mod spike_log;

use crate::telemetry::SystemSnapshot;

pub use health::{calculate_health_score, status_summary, StatusTracker, SystemStatus};
pub use optimizer::{scan_background_candidates, BloatCandidate, OptimizationMode};
pub use process_kb::{lookup_process_info, ProcessKnowledge, SafetyAdvice};
pub use spike_log::{SpikeEvent, SpikeLog};

/// Orchestrates all real-time system diagnostics and optimization state.
#[derive(Debug, Clone)]
pub struct DiagnosticsEngine {
    /// Current overall system health score (`0..=100`).
    pub health_score: u8,
    /// Hysteresis-smoothed system status tracker.
    pub status_tracker: StatusTracker,
    /// Plain-English summary of current system health.
    pub status_summary: String,
    /// Bounded log of recent CPU, RAM, and single-app spikes.
    pub spike_log: SpikeLog,
    /// Active optimization profile for background cleanup scanning.
    pub active_mode: OptimizationMode,
    /// Current background/idle bloat candidates sorted by memory descending.
    pub candidates: Vec<BloatCandidate>,
    /// Cumulative physical memory reclaimed by user cleanup actions in this session (bytes).
    pub reclaimed_ram_bytes: u64,
    /// Cumulative number of processes closed by user cleanup actions in this session.
    pub closed_process_count: u64,
}

impl Default for DiagnosticsEngine {
    fn default() -> Self {
        Self::new(OptimizationMode::Balanced, 70.0, 85.0)
    }
}

impl DiagnosticsEngine {
    /// Creates a new [`DiagnosticsEngine`] with the given optimization mode and alert thresholds.
    #[must_use]
    pub fn new(
        active_mode: OptimizationMode,
        cpu_alert_threshold_pct: f32,
        mem_alert_threshold_pct: f32,
    ) -> Self {
        Self {
            health_score: 100,
            status_tracker: StatusTracker::default(),
            status_summary: "Waiting for initial system telemetry.".to_string(),
            spike_log: SpikeLog::with_thresholds(cpu_alert_threshold_pct, mem_alert_threshold_pct),
            active_mode,
            candidates: Vec::new(),
            reclaimed_ram_bytes: 0,
            closed_process_count: 0,
        }
    }

    /// Returns the current hysteresis-smoothed [`SystemStatus`].
    #[must_use]
    pub const fn current_status(&self) -> SystemStatus {
        self.status_tracker.current()
    }

    /// Updates all diagnostics subsystems from a fresh [`SystemSnapshot`].
    pub fn update(&mut self, snapshot: &SystemSnapshot) {
        self.health_score = calculate_health_score(snapshot);
        let mem_pct = health::memory_used_pct(snapshot);
        let composite_load = 0.50 * snapshot.total_cpu_pct.clamp(0.0, 100.0) + 0.50 * mem_pct;
        self.status_tracker.update(composite_load);
        self.status_summary = status_summary(snapshot, self.health_score);
        self.spike_log.record_snapshot(snapshot);
        self.candidates = scan_background_candidates(snapshot, self.active_mode);
    }

    /// Records RAM and process count reclaimed after a user-initiated cleanup action.
    pub fn record_reclaimed(&mut self, bytes: u64, process_count: u64) {
        self.reclaimed_ram_bytes = self.reclaimed_ram_bytes.saturating_add(bytes);
        self.closed_process_count = self.closed_process_count.saturating_add(process_count);
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::telemetry::{AppCategory, AppGroup};

    #[test]
    fn engine_updates_health_status_spikes_and_candidates() {
        let mut engine = DiagnosticsEngine::default();
        let mib = 1024 * 1024;
        let snap = SystemSnapshot {
            timestamp: Utc::now(),
            total_cpu_pct: 78.0,
            total_memory_bytes: 16 * 1024 * mib,
            used_memory_bytes: 14 * 1024 * mib,
            total_swap_bytes: 4 * 1024 * mib,
            used_swap_bytes: 0,
            cpu_cores: 8,
            host_name: "test".to_string(),
            os_version: "Windows".to_string(),
            groups: vec![AppGroup {
                id: "onedrive".to_string(),
                display_name: "OneDrive".to_string(),
                category: AppCategory::Background,
                total_cpu_pct: 1.0,
                total_memory_bytes: 180 * mib,
                total_disk_bps: 0,
                combined_impact_pct: 10.0,
                pids: vec![4242],
                processes: Vec::new(),
                is_protected: false,
            }],
            processes: Vec::new(),
        };

        engine.update(&snap);
        assert!(engine.health_score < 50);
        assert_eq!(engine.current_status(), SystemStatus::HighLoad);
        assert_eq!(engine.spike_log.len(), 2);
        assert_eq!(engine.candidates.len(), 1);

        engine.record_reclaimed(180 * mib, 1);
        assert_eq!(engine.reclaimed_ram_bytes, 180 * mib);
        assert_eq!(engine.closed_process_count, 1);
    }
}
