//! System health score computation (0–100).

use crate::telemetry::SystemSnapshot;

/// Computes an overall system health score in `0..=100` from a [`SystemSnapshot`].
///
/// Combines weighted CPU headroom, physical RAM headroom, swap pressure penalty,
/// and a concentration penalty if a single non-protected app dominates system resources.
#[must_use]
pub fn calculate_health_score(snapshot: &SystemSnapshot) -> u8 {
    let cpu_headroom = 100.0 - snapshot.total_cpu_pct.clamp(0.0, 100.0);

    let ram_used_pct = if snapshot.total_memory_bytes > 0 {
        (snapshot.used_memory_bytes as f32 / snapshot.total_memory_bytes as f32 * 100.0)
            .clamp(0.0, 100.0)
    } else {
        0.0
    };
    let ram_headroom = 100.0 - ram_used_pct;

    let swap_used_pct = if snapshot.total_swap_bytes > 0 {
        (snapshot.used_swap_bytes as f32 / snapshot.total_swap_bytes as f32 * 100.0)
            .clamp(0.0, 100.0)
    } else {
        0.0
    };

    // Base score from CPU and RAM headroom (up to 100 points).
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
                id: "hog".to_string(),
                display_name: "Hog".to_string(),
                category: AppCategory::Other,
                total_cpu_pct: hog_impact,
                total_memory_bytes: 0,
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
    }

    #[test]
    fn overloaded_system_scores_low() {
        let snap = make_snapshot(95.0, 92.0, 80.0, 75.0);
        let score = calculate_health_score(&snap);
        assert!(score <= 10);
    }
}
