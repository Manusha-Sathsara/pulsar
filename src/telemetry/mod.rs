//! System telemetry models, grouping, history, and providers.

pub mod grouping;
pub mod history;
pub mod mock_provider;
pub mod sysinfo_provider;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::TelemetryError;

pub use grouping::{classify_app, group_processes, normalize_app_name};
pub use history::RingBuffer;
pub use mock_provider::MockTelemetryProvider;
pub use sysinfo_provider::SysinfoProvider;

/// High-level semantic category assigned to a process or application group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AppCategory {
    /// Web browsers (Chrome, Edge, Firefox, Brave, etc.).
    Browser,
    /// Developer tools, IDEs, compilers, and terminals.
    DevTools,
    /// Core operating system and desktop shell processes.
    System,
    /// Games and 3D/rendering engines.
    Games3D,
    /// Audio, video, and creative media applications.
    Media,
    /// Chat, video conferencing, and email clients.
    Comms,
    /// Containers, virtual machines, and WSL subsystems.
    Containers,
    /// Local AI/LLM inference servers and runtimes.
    AiLocal,
    /// Background sync, indexing, and helper daemons.
    Background,
    /// Uncategorized applications.
    Other,
}

impl AppCategory {
    /// Returns a human-readable display label for the category.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Browser => "Browser",
            Self::DevTools => "Dev Tools",
            Self::System => "System",
            Self::Games3D => "Games & 3D",
            Self::Media => "Media",
            Self::Comms => "Comms",
            Self::Containers => "Containers",
            Self::AiLocal => "Local AI",
            Self::Background => "Background",
            Self::Other => "Other",
        }
    }
}

/// Telemetry sample for an individual OS process.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessSample {
    /// Numeric OS process identifier.
    pub pid: u32,
    /// Raw process executable or service name.
    pub name: String,
    /// Full path to the executable, if accessible.
    pub exe_path: Option<String>,
    /// Normalized CPU usage percentage (`0.0..=100.0` of total system capacity).
    pub cpu_pct: f32,
    /// Resident physical memory in bytes.
    pub memory_bytes: u64,
    /// Disk read throughput in bytes per second.
    pub disk_read_bps: u64,
    /// Disk write throughput in bytes per second.
    pub disk_write_bps: u64,
    /// Human-readable OS process status (e.g., `"Run"`, `"Sleep"`).
    pub status: String,
    /// Automatically classified application category.
    pub category: AppCategory,
    /// Whether this process is protected by [`crate::actions::process_guard`].
    pub is_protected: bool,
}

/// Aggregated application group combining all processes sharing a normalized name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppGroup {
    /// Stable normalized identifier (e.g., `"chrome"`).
    pub id: String,
    /// Human-friendly display name (e.g., `"Chrome"`).
    pub display_name: String,
    /// Classified application category.
    pub category: AppCategory,
    /// Sum of normalized CPU usage across member processes.
    pub total_cpu_pct: f32,
    /// Sum of resident memory in bytes across member processes.
    pub total_memory_bytes: u64,
    /// Combined disk read + write throughput in bytes per second.
    pub total_disk_bps: u64,
    /// Weighted combined resource impact score (`0.0..=100.0`).
    pub combined_impact_pct: f32,
    /// All active PIDs belonging to this group.
    pub pids: Vec<u32>,
    /// Individual process samples in this group.
    pub processes: Vec<ProcessSample>,
    /// `true` if any process in the group is protected.
    pub is_protected: bool,
}

/// Point-in-time snapshot of overall system health and active workloads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemSnapshot {
    /// UTC timestamp when the snapshot was captured.
    pub timestamp: DateTime<Utc>,
    /// Total system CPU utilization percentage (`0.0..=100.0`).
    pub total_cpu_pct: f32,
    /// Total installed physical RAM in bytes.
    pub total_memory_bytes: u64,
    /// Currently used physical RAM in bytes.
    pub used_memory_bytes: u64,
    /// Total configured swap/pagefile size in bytes.
    pub total_swap_bytes: u64,
    /// Currently used swap/pagefile in bytes.
    pub used_swap_bytes: u64,
    /// Number of logical CPU cores.
    pub cpu_cores: usize,
    /// Machine hostname.
    pub host_name: String,
    /// Operating system name and version string.
    pub os_version: String,
    /// Aggregated application groups sorted by descending impact.
    pub groups: Vec<AppGroup>,
    /// Flat list of individual process samples.
    pub processes: Vec<ProcessSample>,
}

/// Abstraction for querying system telemetry snapshots.
pub trait TelemetryProvider: Send {
    /// Captures and returns the latest [`SystemSnapshot`].
    ///
    /// # Errors
    /// Returns [`TelemetryError`] if the underlying provider fails to sample metrics.
    fn sample(&mut self) -> Result<SystemSnapshot, TelemetryError>;
}
