//! Live OS telemetry provider backed by `sysinfo`.

use std::time::Instant;

use chrono::Utc;
use sysinfo::{
    CpuRefreshKind, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System,
};

use crate::actions::process_guard::is_protected_process;
use crate::error::TelemetryError;

use super::grouping::{classify_app, group_processes};
use super::{ProcessSample, SystemSnapshot, TelemetryProvider};

/// Live system telemetry collector using `sysinfo::System`.
pub struct SysinfoProvider {
    system: System,
    self_pid: u32,
    host_name: String,
    os_version: String,
    last_sample: Instant,
}

impl std::fmt::Debug for SysinfoProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SysinfoProvider")
            .field("self_pid", &self.self_pid)
            .field("host_name", &self.host_name)
            .field("os_version", &self.os_version)
            .finish_non_exhaustive()
    }
}

impl SysinfoProvider {
    /// Initializes a new [`SysinfoProvider`] and performs an initial baseline refresh
    /// so subsequent `sample()` calls yield accurate CPU and disk deltas.
    #[must_use]
    pub fn new() -> Self {
        let refresh = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::everything())
            .with_memory(MemoryRefreshKind::everything())
            .with_processes(ProcessRefreshKind::everything());

        let mut system = System::new_with_specifics(refresh);
        system.refresh_cpu_usage();
        system.refresh_memory();
        system.refresh_processes(ProcessesToUpdate::All, true);

        let host_name = System::host_name().unwrap_or_else(|| "localhost".to_string());
        let os_version = System::long_os_version().unwrap_or_else(|| "Unknown OS".to_string());

        Self {
            system,
            self_pid: std::process::id(),
            host_name,
            os_version,
            last_sample: Instant::now(),
        }
    }
}

impl Default for SysinfoProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryProvider for SysinfoProvider {
    fn sample(&mut self) -> Result<SystemSnapshot, TelemetryError> {
        let now = Instant::now();
        let elapsed_secs = now
            .duration_since(self.last_sample)
            .as_secs_f64()
            .max(0.001);
        self.last_sample = now;

        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes(ProcessesToUpdate::All, true);

        let cpu_cores = self.system.cpus().len().max(1);
        let total_cpu_pct = self.system.global_cpu_usage().clamp(0.0, 100.0);
        let total_memory_bytes = self.system.total_memory();
        let used_memory_bytes = self.system.used_memory();
        let total_swap_bytes = self.system.total_swap();
        let used_swap_bytes = self.system.used_swap();

        let mut processes = Vec::with_capacity(self.system.processes().len());
        for (pid, proc_info) in self.system.processes() {
            let pid_u32 = pid.as_u32();
            let name = proc_info.name().to_string_lossy().into_owned();
            let exe_path = proc_info.exe().map(|p| p.to_string_lossy().into_owned());

            // Normalize per-process CPU% across all logical cores so shares sum within 0..=100%.
            let cpu_pct = (proc_info.cpu_usage() / cpu_cores as f32).clamp(0.0, 100.0);
            let disk = proc_info.disk_usage();
            let disk_read_bps = (disk.read_bytes as f64 / elapsed_secs) as u64;
            let disk_write_bps = (disk.written_bytes as f64 / elapsed_secs) as u64;
            let category = classify_app(&name);
            let is_protected = is_protected_process(pid_u32, &name, self.self_pid);

            processes.push(ProcessSample {
                pid: pid_u32,
                name,
                exe_path,
                cpu_pct,
                memory_bytes: proc_info.memory(),
                disk_read_bps,
                disk_write_bps,
                status: format!("{:?}", proc_info.status()),
                category,
                is_protected,
            });
        }

        let groups = group_processes(&processes, total_memory_bytes);

        Ok(SystemSnapshot {
            timestamp: Utc::now(),
            total_cpu_pct,
            total_memory_bytes,
            used_memory_bytes,
            total_swap_bytes,
            used_swap_bytes,
            cpu_cores,
            host_name: self.host_name.clone(),
            os_version: self.os_version.clone(),
            groups,
            processes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sysinfo_provider_produces_bounded_snapshot() {
        let mut provider = SysinfoProvider::new();
        let result = provider.sample();
        assert!(result.is_ok());
        if let Ok(snap) = result {
            assert!(snap.cpu_cores >= 1);
            assert!((0.0..=100.0).contains(&snap.total_cpu_pct));
            assert_ne!(snap.processes, []);
        }
    }
}
