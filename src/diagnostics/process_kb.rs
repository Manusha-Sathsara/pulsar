//! Plain-English Process Knowledge Base for common Windows and developer processes.

use serde::{Deserialize, Serialize};

use crate::telemetry::normalize_app_name;

/// Guidance on whether a process is safe for the user to terminate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SafetyAdvice {
    /// User application or optional helper that can be closed safely (unsaved work may be lost).
    SafeToClose,
    /// Closing may interrupt an active workflow, audio, shell, or background service.
    CautionClose,
    /// Core operating system or security process; must not be terminated.
    SystemCritical,
}

impl SafetyAdvice {
    /// Returns a human-readable label for the safety advice.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::SafeToClose => "Safe to Close",
            Self::CautionClose => "Close with Caution",
            Self::SystemCritical => "System Critical",
        }
    }
}

/// Plain-English metadata describing a known process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessKnowledge {
    /// Human-friendly display name for the process.
    pub friendly_name: &'static str,
    /// Plain-English explanation of what the process does.
    pub description: &'static str,
    /// Safety guidance for closing this process.
    pub safety: SafetyAdvice,
}

struct KbEntry {
    key: &'static str,
    info: ProcessKnowledge,
}

const fn entry(
    key: &'static str,
    friendly_name: &'static str,
    description: &'static str,
    safety: SafetyAdvice,
) -> KbEntry {
    KbEntry {
        key,
        info: ProcessKnowledge {
            friendly_name,
            description,
            safety,
        },
    }
}

const PROCESS_KB: &[KbEntry] = &[
    // Core Windows / OS Critical
    entry(
        "system",
        "Windows Kernel & System",
        "Core Windows kernel and hardware driver host; required for the OS to run.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "registry",
        "Windows Registry Hive",
        "Kernel-managed storage for Windows configuration and system settings.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "memory compression",
        "Windows Memory Compression",
        "Compresses inactive memory pages in RAM to reduce slow disk paging.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "smss",
        "Windows Session Manager",
        "Starts user sessions and core subsystems during Windows boot.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "csrss",
        "Client/Server Runtime Subsystem",
        "Manages Windows console windows and core graphical subsystem threads.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "wininit",
        "Windows Start-Up Application",
        "Launches critical background services when Windows boots.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "services",
        "Service Control Manager",
        "Starts, stops, and manages all Windows background services.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "lsass",
        "Local Security Authority",
        "Enforces Windows security policies, user logins, and password verification.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "winlogon",
        "Windows Logon Manager",
        "Handles interactive sign-in, lock screen, and Ctrl+Alt+Del sequences.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "svchost",
        "Windows Service Host",
        "Shared host container for essential Windows background services.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "dwm",
        "Desktop Window Manager",
        "Composites the Windows desktop, window animations, and transparency effects.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "fontdrvhost",
        "Usermode Font Driver Host",
        "Renders system and application fonts in an isolated sandbox.",
        SafetyAdvice::SystemCritical,
    ),
    entry(
        "msmpeng",
        "Microsoft Defender Antivirus",
        "Real-time malware scanning and threat protection service.",
        SafetyAdvice::SystemCritical,
    ),
    // Windows Shell & Services (Caution)
    entry(
        "explorer",
        "Windows File Explorer",
        "Provides the desktop, taskbar, Start menu, and file manager windows.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "runtimebroker",
        "Windows Runtime Broker",
        "Manages permissions for Microsoft Store and UWP apps (camera, location, files).",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "searchindexer",
        "Windows Search Indexer",
        "Indexes local files and emails so Windows Search returns instant results.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "searchhost",
        "Windows Search Host",
        "Powers the Windows taskbar search box and results flyout.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "audiodg",
        "Windows Audio Device Graph",
        "Processes system audio streams and sound effects; closing mutes audio briefly.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "spoolsv",
        "Windows Print Spooler",
        "Queues and manages print jobs sent to local and network printers.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "ctfmon",
        "Windows Text Input Service",
        "Handles alternative text input, language bars, and IME keyboards.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "shellexperiencehost",
        "Shell Experience Host",
        "Renders Windows shell flyouts such as the calendar, clock, and notifications.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "startmenuexperiencehost",
        "Start Menu Host",
        "Renders the Windows Start menu interface.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "taskmgr",
        "Windows Task Manager",
        "Built-in Windows process and performance monitor.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "widgetservice",
        "Windows Widgets Service",
        "Background host for the Windows 11 taskbar widgets board.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "phoneexperiencehost",
        "Windows Phone Link",
        "Syncs notifications, messages, and calls with a paired smartphone.",
        SafetyAdvice::SafeToClose,
    ),
    // Browsers
    entry(
        "msedge",
        "Microsoft Edge",
        "Chromium-based web browser; uses one process per tab and extension.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "chrome",
        "Google Chrome",
        "Web browser; spawns separate sandboxed processes for tabs and extensions.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "firefox",
        "Mozilla Firefox",
        "Web browser with multi-process content isolation.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "brave",
        "Brave Browser",
        "Privacy-focused Chromium web browser.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "opera",
        "Opera Browser",
        "Chromium-based web browser with built-in sidebar tools.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "arc",
        "Arc Browser",
        "Workspace-oriented web browser.",
        SafetyAdvice::SafeToClose,
    ),
    // Dev Tools, Terminals & Containers
    entry(
        "code",
        "Visual Studio Code",
        "Source code editor and extension host.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "cursor",
        "Cursor Editor",
        "AI-assisted code editor built on VS Code.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "rust-analyzer",
        "Rust Language Server",
        "Provides IDE code completion, diagnostics, and type info for Rust projects.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "rustc",
        "Rust Compiler",
        "Compiles Rust crates into native binaries or libraries.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "cargo",
        "Cargo Build Tool",
        "Manages Rust builds, dependencies, and test runs.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "git",
        "Git CLI",
        "Version control command-line tool; closing may abort an active repo operation.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "node",
        "Node.js Runtime",
        "JavaScript/TypeScript runtime used by dev servers, bundlers, and Electron tools.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "python",
        "Python Interpreter",
        "Runs Python scripts, data tools, or local backend servers.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "powershell",
        "Windows PowerShell",
        "Command-line shell and scripting host.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "pwsh",
        "PowerShell 7+",
        "Cross-platform modern PowerShell command-line shell.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "cmd",
        "Windows Command Prompt",
        "Classic Windows command-line interpreter.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "windowsterminal",
        "Windows Terminal",
        "Tabbed terminal host for PowerShell, Command Prompt, and WSL.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "wt",
        "Windows Terminal",
        "Windows Terminal launcher and tabbed shell host.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "docker",
        "Docker CLI / Desktop",
        "Manages Linux/Windows containers; closing stops container management.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "com.docker.backend",
        "Docker Desktop Backend",
        "Runs the Docker engine and container networking stack.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "vmmem",
        "WSL2 / Hyper-V VM Memory",
        "Represents RAM allocated to WSL2 Linux distros or Hyper-V virtual machines.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "vmmemwsl",
        "WSL2 Virtual Machine Memory",
        "Memory used by active Windows Subsystem for Linux (WSL2) distributions.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "ollama",
        "Ollama Local AI Server",
        "Serves local large language models (LLMs) in memory/VRAM.",
        SafetyAdvice::SafeToClose,
    ),
    // Comms, Cloud Sync & Productivity
    entry(
        "discord",
        "Discord",
        "Voice, video, and text chat client.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "teams",
        "Microsoft Teams",
        "Workplace chat, meetings, and video conferencing app.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "ms-teams",
        "Microsoft Teams",
        "Workplace chat, meetings, and video conferencing app.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "slack",
        "Slack",
        "Team messaging and collaboration client.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "zoom",
        "Zoom Workplace",
        "Video conferencing and screen-sharing client.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "onedrive",
        "Microsoft OneDrive",
        "Background cloud file sync client; safe to close if not actively syncing.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "dropbox",
        "Dropbox",
        "Background cloud file sync client; safe to close if not actively syncing.",
        SafetyAdvice::SafeToClose,
    ),
    // Gaming, GPU & Media
    entry(
        "steam",
        "Steam Client",
        "PC game store, library manager, and overlay.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "steamwebhelper",
        "Steam Web Helper",
        "Embedded browser process used for Steam store pages and chat.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "epicgameslauncher",
        "Epic Games Launcher",
        "Game storefront and background updater.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "battle.net",
        "Battle.net Launcher",
        "Blizzard game launcher and patcher.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "riotclientservices",
        "Riot Client",
        "Riot Games launcher and background updater.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "nvidia",
        "NVIDIA Graphics Helper",
        "NVIDIA driver/overlay component for display settings and capture.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "nvcontainer",
        "NVIDIA Container",
        "Hosts NVIDIA driver telemetry, GeForce Experience, and ShadowPlay services.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "nvidia share",
        "NVIDIA GeForce Overlay",
        "In-game FPS counter, instant replay, and screen recording overlay.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "spotify",
        "Spotify",
        "Music and podcast streaming client.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "vlc",
        "VLC Media Player",
        "Audio and video playback application.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "obs64",
        "OBS Studio",
        "Video recording and live-streaming studio; close only when not recording.",
        SafetyAdvice::CautionClose,
    ),
    entry(
        "adobeipcbroker",
        "Adobe IPC Broker",
        "Background inter-process helper for Adobe Creative Cloud apps.",
        SafetyAdvice::SafeToClose,
    ),
    entry(
        "ccxprocess",
        "Adobe Creative Cloud Experience",
        "Background panel and asset sync helper for Adobe apps.",
        SafetyAdvice::SafeToClose,
    ),
];

/// Looks up plain-English process metadata by executable or normalized process name.
///
/// Matches case-insensitively and strips any trailing `.exe` suffix.
#[must_use]
pub fn lookup_process_info(name: &str) -> Option<ProcessKnowledge> {
    let normalized = normalize_app_name(name);
    PROCESS_KB
        .iter()
        .find(|entry| entry.key == normalized)
        .map(|entry| entry.info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kb_contains_at_least_50_entries() {
        assert!(
            PROCESS_KB.len() >= 50,
            "expected >= 50 KB entries, found {}",
            PROCESS_KB.len()
        );
    }

    #[test]
    fn lookup_handles_case_and_exe_suffix() {
        let edge = lookup_process_info("MSEDGE.EXE");
        assert!(edge.is_some());
        if let Some(info) = edge {
            assert_eq!(info.friendly_name, "Microsoft Edge");
            assert_eq!(info.safety, SafetyAdvice::SafeToClose);
        }

        let lsass = lookup_process_info("lsass");
        assert!(lsass.is_some());
        if let Some(info) = lsass {
            assert_eq!(info.safety, SafetyAdvice::SystemCritical);
        }
    }

    #[test]
    fn all_requested_processes_are_present() {
        let required = [
            "msedge",
            "chrome",
            "firefox",
            "svchost",
            "msmpeng",
            "dwm",
            "memory compression",
            "explorer",
            "runtimebroker",
            "searchindexer",
            "vmmem",
            "docker",
            "code",
            "rust-analyzer",
            "csrss",
            "lsass",
            "smss",
            "wininit",
            "services",
            "winlogon",
            "audiodg",
            "discord",
            "steam",
            "nvidia",
            "onedrive",
            "dropbox",
            "teams",
            "ollama",
            "git",
            "powershell",
            "cmd",
            "windowsterminal",
        ];
        for name in required {
            assert!(
                lookup_process_info(name).is_some(),
                "missing process KB entry for '{name}'"
            );
        }
    }

    #[test]
    fn unknown_process_returns_none() {
        assert!(lookup_process_info("totally_nonexistent_app_xyz").is_none());
    }
}
