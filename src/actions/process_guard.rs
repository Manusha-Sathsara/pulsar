//! Critical OS and self-process protection guardrails.

/// Protected Windows and core OS process names (lowercased, without `.exe`).
const PROTECTED_NAMES: &[&str] = &[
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
];

/// Returns `true` if the given PID or process name represents a critical OS process or PULSAR itself.
///
/// Always protects PID `0`, PID `4`, `self_pid`, and core Windows system processes
/// (matched case-insensitively with or without the `.exe` suffix).
#[must_use]
pub fn is_protected_process(pid: u32, name: &str, self_pid: u32) -> bool {
    if pid == 0 || pid == 4 || pid == self_pid {
        return true;
    }
    let normalized = normalize_for_guard(name);
    PROTECTED_NAMES.contains(&normalized.as_str())
}

/// Returns `true` if the PID is unconditionally locked (PID 0, PID 4, or PULSAR itself)
/// and must never be terminated even when `allow_protected_override` is enabled.
#[must_use]
pub const fn is_hard_locked_pid(pid: u32, self_pid: u32) -> bool {
    pid == 0 || pid == 4 || pid == self_pid
}

fn normalize_for_guard(name: &str) -> String {
    let trimmed = name.trim().to_ascii_lowercase();
    trimmed
        .strip_suffix(".exe")
        .map_or(trimmed.clone(), ToString::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protects_critical_pids_and_self() {
        assert!(is_protected_process(0, "System Idle Process", 9999));
        assert!(is_protected_process(4, "System", 9999));
        assert!(is_protected_process(9999, "pulsar.exe", 9999));
    }

    #[test]
    fn protects_os_process_names_case_insensitively() {
        let protected = [
            "smss.exe",
            "CSRSS.EXE",
            "wininit.exe",
            "services.exe",
            "lsass.exe",
            "svchost.exe",
            "dwm.exe",
            "winlogon.exe",
            "fontdrvhost.exe",
            "System",
            "Registry",
            "Memory Compression",
        ];
        for name in protected {
            assert!(
                is_protected_process(1234, name, 9999),
                "{name} should be protected"
            );
        }
    }

    #[test]
    fn allows_regular_user_processes() {
        assert!(!is_protected_process(4321, "chrome.exe", 9999));
        assert!(!is_protected_process(5678, "code.exe", 9999));
    }
}
