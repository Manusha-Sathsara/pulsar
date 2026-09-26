//! Background bloat scanner and optimization mode presets.

use serde::{Deserialize, Serialize};

use crate::telemetry::{AppCategory, AppGroup, SystemSnapshot};

use super::process_kb::{lookup_process_info, SafetyAdvice};

const MIB: u64 = 1024 * 1024;

/// System optimization profile controlling which background apps are flagged for cleanup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum OptimizationMode {
    /// Flags idle background helpers and heavy unused apps while preserving active work (default).
    #[default]
    Balanced,
    /// Keeps developer tools, containers, and local AI active; targets games, media, and idle chat.
    WorkFocus,
    /// Keeps games active; targets browsers, background sync, and idle dev/container workloads.
    GameBoost,
}

impl OptimizationMode {
    /// Returns all available optimization modes in display order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[Self::Balanced, Self::WorkFocus, Self::GameBoost]
    }

    /// Returns a human-readable label for the optimization mode.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::WorkFocus => "Work Focus",
            Self::GameBoost => "Game Boost",
        }
    }

    /// Returns a concise explanation of what this mode targets.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Balanced => "Targets idle background helpers and high-memory unused apps.",
            Self::WorkFocus => {
                "Protects dev tools and containers; clears game launchers, media, and idle apps."
            }
            Self::GameBoost => {
                "Protects active games; clears browsers, sync agents, and idle background apps."
            }
        }
    }
}

/// A non-protected application group recommended for trimming or closing to free resources.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BloatCandidate {
    /// Normalized application group identifier.
    pub group_id: String,
    /// Human-friendly display name.
    pub display_name: String,
    /// Plain-English reason why this group was flagged.
    pub reason: String,
    /// Resident physical memory that can be reclaimed (bytes).
    pub memory_bytes: u64,
    /// Current normalized CPU usage percentage.
    pub cpu_pct: f32,
    /// Active PIDs belonging to this group.
    pub pids: Vec<u32>,
    /// Whether the candidate is pre-selected for batch cleanup.
    pub selected: bool,
}

/// Scans a [`SystemSnapshot`] for non-protected background, launcher, media, or idle high-memory
/// application groups that are safe to trim or close under the given [`OptimizationMode`].
///
/// Results are sorted by `memory_bytes` descending so the highest-impact wins appear first.
#[must_use]
pub fn scan_background_candidates(
    snapshot: &SystemSnapshot,
    mode: OptimizationMode,
) -> Vec<BloatCandidate> {
    let mut candidates = Vec::new();

    for group in &snapshot.groups {
        if group.is_protected || group.pids.is_empty() || group.category == AppCategory::System {
            continue;
        }

        let kb_info = lookup_process_info(&group.id);
        if matches!(
            kb_info.map(|info| info.safety),
            Some(SafetyAdvice::SystemCritical)
        ) {
            continue;
        }

        if let Some((reason, default_selected)) = evaluate_candidate(group, mode, kb_info) {
            candidates.push(BloatCandidate {
                group_id: group.id.clone(),
                display_name: group.display_name.clone(),
                reason,
                memory_bytes: group.total_memory_bytes,
                cpu_pct: group.total_cpu_pct,
                pids: group.pids.clone(),
                selected: default_selected,
            });
        }
    }

    candidates.sort_by_key(|c| std::cmp::Reverse(c.memory_bytes));
    candidates
}

fn evaluate_candidate(
    group: &AppGroup,
    mode: OptimizationMode,
    kb_info: Option<super::process_kb::ProcessKnowledge>,
) -> Option<(String, bool)> {
    let mem_mib = group.total_memory_bytes / MIB;
    let is_caution = matches!(
        kb_info.map(|info| info.safety),
        Some(SafetyAdvice::CautionClose)
    );
    let is_idle = group.total_cpu_pct < 2.0;

    match mode {
        OptimizationMode::Balanced => match group.category {
            AppCategory::Background if mem_mib >= 50 || group.total_cpu_pct >= 2.0 => Some((
                format!("Background helper using {mem_mib} MB RAM"),
                !is_caution,
            )),
            AppCategory::Browser | AppCategory::Media | AppCategory::Comms | AppCategory::Other
                if mem_mib >= 300 && is_idle =>
            {
                Some((format!("Idle app holding {mem_mib} MB RAM"), !is_caution))
            }
            AppCategory::Games3D if mem_mib >= 150 && is_idle => Some((
                format!("Idle game/launcher holding {mem_mib} MB RAM"),
                !is_caution,
            )),
            _ => None,
        },
        OptimizationMode::WorkFocus => match group.category {
            AppCategory::Games3D if mem_mib >= 50 => Some((
                format!("Game/launcher active during Work Focus ({mem_mib} MB RAM)"),
                !is_caution,
            )),
            AppCategory::Media | AppCategory::Comms if mem_mib >= 80 && is_idle => Some((
                format!("Idle media/chat app holding {mem_mib} MB RAM"),
                !is_caution,
            )),
            AppCategory::Background if mem_mib >= 30 => Some((
                format!("Background sync/helper using {mem_mib} MB RAM"),
                !is_caution,
            )),
            AppCategory::Browser | AppCategory::Other if mem_mib >= 200 && is_idle => {
                Some((format!("Idle app holding {mem_mib} MB RAM"), !is_caution))
            }
            // DevTools, Containers, and AiLocal are preserved in Work Focus mode.
            _ => None,
        },
        OptimizationMode::GameBoost => match group.category {
            AppCategory::Browser if mem_mib >= 100 => Some((
                format!("Browser holding {mem_mib} MB RAM during Game Boost"),
                !is_caution,
            )),
            AppCategory::Background if mem_mib >= 20 => Some((
                format!("Background helper using {mem_mib} MB RAM"),
                !is_caution,
            )),
            AppCategory::Media | AppCategory::Comms if mem_mib >= 80 => Some((
                format!("Background media/chat using {mem_mib} MB RAM"),
                !is_caution,
            )),
            AppCategory::DevTools | AppCategory::Containers | AppCategory::AiLocal
                if mem_mib >= 150 && group.total_cpu_pct < 5.0 =>
            {
                Some((
                    format!("Idle dev/VM workload holding {mem_mib} MB RAM"),
                    false,
                ))
            }
            AppCategory::Other if mem_mib >= 150 && is_idle => {
                Some((format!("Idle app holding {mem_mib} MB RAM"), !is_caution))
            }
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn make_group(
        id: &str,
        display_name: &str,
        category: AppCategory,
        cpu: f32,
        mem_mib: u64,
        is_protected: bool,
    ) -> AppGroup {
        AppGroup {
            id: id.to_string(),
            display_name: display_name.to_string(),
            category,
            total_cpu_pct: cpu,
            total_memory_bytes: mem_mib * MIB,
            total_disk_bps: 0,
            combined_impact_pct: cpu,
            pids: vec![1001],
            processes: Vec::new(),
            is_protected,
        }
    }

    fn make_snapshot(groups: Vec<AppGroup>) -> SystemSnapshot {
        SystemSnapshot {
            timestamp: Utc::now(),
            total_cpu_pct: 30.0,
            total_memory_bytes: 16 * 1024 * MIB,
            used_memory_bytes: 8 * 1024 * MIB,
            total_swap_bytes: 4 * 1024 * MIB,
            used_swap_bytes: 0,
            cpu_cores: 8,
            host_name: "test".to_string(),
            os_version: "Windows".to_string(),
            groups,
            processes: Vec::new(),
        }
    }

    #[test]
    fn never_flags_protected_or_system_groups() {
        let snap = make_snapshot(vec![
            make_group("svchost", "Svchost", AppCategory::System, 1.0, 600, true),
            make_group(
                "msmpeng",
                "Defender",
                AppCategory::Background,
                1.0,
                500,
                false,
            ),
            make_group(
                "onedrive",
                "OneDrive",
                AppCategory::Background,
                0.5,
                120,
                false,
            ),
        ]);

        let found = scan_background_candidates(&snap, OptimizationMode::Balanced);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].group_id, "onedrive");
    }

    #[test]
    fn sorts_candidates_by_memory_descending() {
        let snap = make_snapshot(vec![
            make_group(
                "onedrive",
                "OneDrive",
                AppCategory::Background,
                0.2,
                80,
                false,
            ),
            make_group("chrome", "Chrome", AppCategory::Browser, 0.5, 900, false),
            make_group("spotify", "Spotify", AppCategory::Media, 0.1, 350, false),
        ]);

        let found = scan_background_candidates(&snap, OptimizationMode::Balanced);
        let ids: Vec<&str> = found.iter().map(|c| c.group_id.as_str()).collect();
        assert_eq!(ids, vec!["chrome", "spotify", "onedrive"]);
    }

    #[test]
    fn work_focus_preserves_devtools_and_flags_games() {
        let snap = make_snapshot(vec![
            make_group("code", "VS Code", AppCategory::DevTools, 1.0, 800, false),
            make_group("steam", "Steam", AppCategory::Games3D, 0.5, 250, false),
        ]);

        let found = scan_background_candidates(&snap, OptimizationMode::WorkFocus);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].group_id, "steam");
    }

    #[test]
    fn game_boost_preserves_games_and_flags_browsers() {
        let snap = make_snapshot(vec![
            make_group("steam", "Steam", AppCategory::Games3D, 15.0, 1200, false),
            make_group("msedge", "Edge", AppCategory::Browser, 3.0, 450, false),
        ]);

        let found = scan_background_candidates(&snap, OptimizationMode::GameBoost);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].group_id, "msedge");
    }
}
