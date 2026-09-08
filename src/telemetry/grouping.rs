//! Application name normalization, classification, and process grouping.

use std::collections::HashMap;

use super::{AppCategory, AppGroup, ProcessSample};

/// Normalizes a raw executable or process name into a stable lowercase grouping key.
///
/// Strips trailing `.exe` (case-insensitively) and trims surrounding whitespace.
#[must_use]
pub fn normalize_app_name(name: &str) -> String {
    let trimmed = name.trim().to_ascii_lowercase();
    let stripped = trimmed.strip_suffix(".exe").unwrap_or(&trimmed);
    stripped.to_string()
}

/// Derives a clean display name from a raw process name.
#[must_use]
fn to_display_name(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_ext =
        if trimmed.len() > 4 && trimmed[trimmed.len() - 4..].eq_ignore_ascii_case(".exe") {
            &trimmed[..trimmed.len() - 4]
        } else {
            trimmed
        };
    if without_ext.is_empty() {
        return "Unknown".to_string();
    }
    let mut chars = without_ext.chars();
    match chars.next() {
        Some(first) => {
            let mut out = first.to_uppercase().to_string();
            out.push_str(chars.as_str());
            out
        }
        None => "Unknown".to_string(),
    }
}

const CATEGORY_RULES: &[(AppCategory, &[&str])] = &[
    (
        AppCategory::Browser,
        &[
            "chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc", "safari",
            "waterfox", "chromium",
        ],
    ),
    (
        AppCategory::DevTools,
        &[
            "code",
            "cursor",
            "rustc",
            "cargo",
            "rust-analyzer",
            "node",
            "python",
            "python3",
            "java",
            "idea64",
            "clion64",
            "devenv",
            "git",
            "powershell",
            "pwsh",
            "cmd",
            "windowsterminal",
            "wt",
            "alacritty",
            "wezterm",
            "zed",
        ],
    ),
    (
        AppCategory::System,
        &[
            "system",
            "registry",
            "memory compression",
            "smss",
            "csrss",
            "wininit",
            "services",
            "lsass",
            "svchost",
            "dwm",
            "winlogon",
            "fontdrvhost",
            "explorer",
            "taskmgr",
            "ntoskrnl",
            "systemd",
        ],
    ),
    (
        AppCategory::Games3D,
        &[
            "steam",
            "epicgameslauncher",
            "unreal",
            "unity",
            "valorant",
            "cs2",
            "dota2",
            "minecraft",
            "blender",
        ],
    ),
    (
        AppCategory::Media,
        &[
            "spotify",
            "vlc",
            "obs64",
            "obs",
            "premiere",
            "photoshop",
            "audiodg",
            "mpv",
            "itunes",
        ],
    ),
    (
        AppCategory::Comms,
        &[
            "discord",
            "slack",
            "teams",
            "ms-teams",
            "zoom",
            "telegram",
            "whatsapp",
            "signal",
            "thunderbird",
            "outlook",
        ],
    ),
    (
        AppCategory::Containers,
        &[
            "docker",
            "dockerd",
            "com.docker.backend",
            "podman",
            "wsl",
            "wslhost",
            "vmmem",
            "vmmemwsl",
            "kubectl",
            "containerd",
        ],
    ),
    (
        AppCategory::AiLocal,
        &[
            "ollama",
            "llama-server",
            "lmstudio",
            "stable-diffusion",
            "koboldcpp",
        ],
    ),
    (
        AppCategory::Background,
        &[
            "searchindexer",
            "searchhost",
            "runtimebroker",
            "backgroundtaskhost",
            "onedrive",
            "dropbox",
            "widgets",
        ],
    ),
];

/// Automatically classifies an executable or process name into an [`AppCategory`].
#[must_use]
pub fn classify_app(name: &str) -> AppCategory {
    let key = normalize_app_name(name);
    let s = key.as_str();

    for &(category, candidates) in CATEGORY_RULES {
        if matches_any(s, candidates) {
            return category;
        }
    }

    AppCategory::Other
}

fn matches_any(key: &str, candidates: &[&str]) -> bool {
    candidates.iter().any(|&c| key == c || key.starts_with(c))
}

/// Groups individual [`ProcessSample`] records by normalized application name.
///
/// Computes per-group CPU, memory, disk I/O, and weighted `combined_impact_pct`,
/// returning groups sorted descending by `combined_impact_pct`.
#[must_use]
pub fn group_processes(processes: &[ProcessSample], total_memory_bytes: u64) -> Vec<AppGroup> {
    let mut buckets: HashMap<String, Vec<ProcessSample>> = HashMap::new();
    for proc_sample in processes {
        let key = normalize_app_name(&proc_sample.name);
        buckets.entry(key).or_default().push(proc_sample.clone());
    }

    let total_mem_f = total_memory_bytes.max(1) as f32;
    let mut groups: Vec<AppGroup> = buckets
        .into_iter()
        .map(|(id, procs)| {
            let display_name = procs
                .first()
                .map_or_else(|| to_display_name(&id), |p| to_display_name(&p.name));
            let category = procs
                .first()
                .map_or_else(|| classify_app(&id), |p| p.category);
            let total_cpu_pct: f32 = procs
                .iter()
                .map(|p| p.cpu_pct)
                .sum::<f32>()
                .clamp(0.0, 100.0);
            let total_memory_bytes: u64 = procs.iter().map(|p| p.memory_bytes).sum();
            let total_disk_bps: u64 = procs
                .iter()
                .map(|p| p.disk_read_bps.saturating_add(p.disk_write_bps))
                .sum();
            let mem_pct = (total_memory_bytes as f32 / total_mem_f) * 100.0;
            let combined_impact_pct = (0.55 * total_cpu_pct + 0.45 * mem_pct).clamp(0.0, 100.0);
            let pids = procs.iter().map(|p| p.pid).collect();
            let is_protected = procs.iter().any(|p| p.is_protected);

            AppGroup {
                id,
                display_name,
                category,
                total_cpu_pct,
                total_memory_bytes,
                total_disk_bps,
                combined_impact_pct,
                pids,
                processes: procs,
                is_protected,
            }
        })
        .collect();

    groups.sort_by(|a, b| {
        b.combined_impact_pct
            .total_cmp(&a.combined_impact_pct)
            .then_with(|| a.id.cmp(&b.id))
    });

    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_proc(pid: u32, name: &str, cpu: f32, mem_mb: u64) -> ProcessSample {
        ProcessSample {
            pid,
            name: name.to_string(),
            exe_path: None,
            cpu_pct: cpu,
            memory_bytes: mem_mb * 1024 * 1024,
            disk_read_bps: 0,
            disk_write_bps: 0,
            status: "Run".to_string(),
            category: classify_app(name),
            is_protected: false,
        }
    }

    #[test]
    fn normalize_and_classify_work_as_expected() {
        assert_eq!(normalize_app_name("Chrome.EXE"), "chrome");
        assert_eq!(normalize_app_name("  code.exe "), "code");
        assert_eq!(classify_app("chrome.exe"), AppCategory::Browser);
        assert_eq!(classify_app("rust-analyzer.exe"), AppCategory::DevTools);
        assert_eq!(classify_app("vmmemWSL"), AppCategory::Containers);
        assert_eq!(classify_app("ollama.exe"), AppCategory::AiLocal);
        assert_eq!(classify_app("unknown_widget"), AppCategory::Other);
    }

    #[test]
    fn group_processes_aggregates_and_sorts_by_impact() {
        let total_mem = 16 * 1024 * 1024 * 1024; // 16 GiB
        let procs = vec![
            sample_proc(101, "chrome.exe", 12.0, 1024),
            sample_proc(102, "chrome.exe", 8.0, 2048),
            sample_proc(201, "code.exe", 35.0, 1024),
        ];

        let groups = group_processes(&procs, total_mem);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].id, "code");
        assert_eq!(groups[1].id, "chrome");
        assert_eq!(groups[1].pids, vec![101, 102]);
        assert_eq!(groups[1].total_memory_bytes, 3072 * 1024 * 1024);
    }
}
