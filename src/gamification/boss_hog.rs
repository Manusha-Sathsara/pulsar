//! Boss Hog detection for highlighting top non-protected resource heavyweights.

use serde::{Deserialize, Serialize};

use crate::telemetry::{AppCategory, SystemSnapshot};

/// High-impact non-protected application group flagged for user attention.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossHog {
    /// Display name of the offending application group.
    pub app_name: String,
    /// Classified application category.
    pub category: AppCategory,
    /// Combined resource impact percentage (`0.0..=100.0`).
    pub impact_pct: f32,
    /// Total CPU usage percentage.
    pub cpu_pct: f32,
    /// Total resident physical memory in bytes.
    pub memory_bytes: u64,
    /// Plain-English Boss title (e.g., `"Memory Titan"`, `"CPU Inferno"`, `"Disk Storm"`).
    pub title: String,
    /// Concise explanation of why this app was flagged.
    pub reason: String,
}

/// Detects the top 1–3 non-protected resource heavyweights exceeding CPU or memory thresholds.
#[must_use]
pub fn detect_boss_hogs(
    snapshot: &SystemSnapshot,
    cpu_thresh: f32,
    mem_thresh: f32,
) -> Vec<BossHog> {
    let total_mem = snapshot.total_memory_bytes.max(1) as f32;
    let mut hogs: Vec<BossHog> = snapshot
        .groups
        .iter()
        .filter(|g| !g.is_protected)
        .filter_map(|g| {
            let mem_pct = (g.total_memory_bytes as f32 / total_mem) * 100.0;
            let cpu_exceeded = g.total_cpu_pct >= cpu_thresh;
            let mem_exceeded = mem_pct >= mem_thresh;

            if !cpu_exceeded && !mem_exceeded {
                return None;
            }

            let (title, reason) = classify_boss_title(g.total_cpu_pct, mem_pct, g.total_disk_bps);

            Some(BossHog {
                app_name: g.display_name.clone(),
                category: g.category,
                impact_pct: g.combined_impact_pct,
                cpu_pct: g.total_cpu_pct,
                memory_bytes: g.total_memory_bytes,
                title,
                reason,
            })
        })
        .collect();

    hogs.sort_by(|a, b| {
        b.impact_pct
            .total_cmp(&a.impact_pct)
            .then_with(|| a.app_name.cmp(&b.app_name))
    });
    hogs.truncate(3);
    hogs
}

fn classify_boss_title(cpu_pct: f32, mem_pct: f32, disk_bps: u64) -> (String, String) {
    const DISK_STORM_BPS: u64 = 50 * 1024 * 1024;
    if disk_bps >= DISK_STORM_BPS && cpu_pct < 35.0 && mem_pct < 25.0 {
        let mb_s = disk_bps as f64 / (1024.0 * 1024.0);
        return (
            "Disk Storm".to_string(),
            format!("Sustained disk I/O at {mb_s:.1} MB/s"),
        );
    }
    if cpu_pct >= mem_pct * 1.3 {
        (
            "CPU Inferno".to_string(),
            format!("Consuming {cpu_pct:.1}% total CPU"),
        )
    } else {
        (
            "Memory Titan".to_string(),
            format!("Holding {mem_pct:.1}% of physical RAM"),
        )
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::telemetry::AppGroup;

    fn make_group(
        id: &str,
        cpu: f32,
        mem_bytes: u64,
        disk_bps: u64,
        is_protected: bool,
    ) -> AppGroup {
        AppGroup {
            id: id.to_string(),
            display_name: id.to_string(),
            category: AppCategory::Other,
            total_cpu_pct: cpu,
            total_memory_bytes: mem_bytes,
            total_disk_bps: disk_bps,
            combined_impact_pct: (0.55 * cpu + 0.45 * (mem_bytes as f32 / 1e8)).min(100.0),
            pids: vec![1],
            processes: Vec::new(),
            is_protected,
        }
    }

    #[test]
    fn detects_top_three_non_protected_hogs() {
        let total_mem = 10_000_000_000_u64;
        let snap = SystemSnapshot {
            timestamp: Utc::now(),
            total_cpu_pct: 60.0,
            total_memory_bytes: total_mem,
            used_memory_bytes: 5_000_000_000,
            total_swap_bytes: 0,
            used_swap_bytes: 0,
            cpu_cores: 8,
            host_name: "host".to_string(),
            os_version: "Windows".to_string(),
            groups: vec![
                make_group("svchost", 80.0, 2_000_000_000, 0, true),
                make_group("chrome", 10.0, 3_000_000_000, 0, false),
                make_group("rustc", 55.0, 500_000_000, 0, false),
                make_group("docker", 30.0, 2_000_000_000, 0, false),
                make_group("node", 26.0, 200_000_000, 0, false),
            ],
            processes: Vec::new(),
        };

        let hogs = detect_boss_hogs(&snap, 25.0, 15.0);
        assert_eq!(hogs.len(), 3);
        assert!(hogs.iter().all(|h| h.app_name != "svchost"));
        assert!(hogs.iter().any(|h| h.title == "CPU Inferno"));
        assert!(hogs.iter().any(|h| h.title == "Memory Titan"));
    }
}
