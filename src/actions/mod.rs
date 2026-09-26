//! Process control actions, safety guardrails, and user watchlist.

pub mod process_guard;
pub mod watchlist;

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System};

use crate::error::ActionError;
use crate::telemetry::AppGroup;

use process_guard::{is_hard_locked_pid, is_protected_process};
pub use watchlist::Watchlist;

/// Abstraction for terminating processes and application groups safely.
pub trait ProcessController: Send {
    /// Terminates a single OS process by PID, enforcing [`process_guard`] rules.
    ///
    /// # Errors
    /// Returns [`ActionError::ProtectedProcess`] if the process is protected (and override is
    /// disabled or the PID is hard-locked), [`ActionError::ProcessNotFound`] if the PID does not
    /// exist, or [`ActionError::TerminationFailed`] if the OS refuses termination.
    fn terminate_pid(
        &mut self,
        pid: u32,
        allow_protected_override: bool,
    ) -> Result<(), ActionError>;

    /// Terminates all processes belonging to an [`AppGroup`].
    ///
    /// Returns the number of processes successfully terminated.
    ///
    /// # Errors
    /// Returns [`ActionError::EmptyGroup`] if the group has no PIDs, or any
    /// [`ActionError`] encountered while terminating member processes.
    fn terminate_group(
        &mut self,
        group: &AppGroup,
        allow_protected_override: bool,
    ) -> Result<usize, ActionError>;
}

/// Live process controller backed by `sysinfo::System`.
pub struct SysinfoProcessController {
    system: System,
    self_pid: u32,
}

impl std::fmt::Debug for SysinfoProcessController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SysinfoProcessController")
            .field("self_pid", &self.self_pid)
            .finish_non_exhaustive()
    }
}

impl SysinfoProcessController {
    /// Creates a new [`SysinfoProcessController`] bound to the current process's PID.
    #[must_use]
    pub fn new() -> Self {
        let refresh = RefreshKind::nothing().with_processes(ProcessRefreshKind::nothing());
        Self {
            system: System::new_with_specifics(refresh),
            self_pid: std::process::id(),
        }
    }
}

impl Default for SysinfoProcessController {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessController for SysinfoProcessController {
    fn terminate_pid(
        &mut self,
        pid: u32,
        allow_protected_override: bool,
    ) -> Result<(), ActionError> {
        if is_hard_locked_pid(pid, self.self_pid) {
            return Err(ActionError::ProtectedProcess {
                pid,
                name: "Kernel/Self".to_string(),
            });
        }

        let sys_pid = Pid::from_u32(pid);
        self.system
            .refresh_processes(ProcessesToUpdate::Some(&[sys_pid]), true);

        let proc_info = self
            .system
            .process(sys_pid)
            .ok_or(ActionError::ProcessNotFound(pid))?;

        let name = proc_info.name().to_string_lossy().into_owned();
        if !allow_protected_override && is_protected_process(pid, &name, self.self_pid) {
            return Err(ActionError::ProtectedProcess { pid, name });
        }

        if proc_info.kill() {
            Ok(())
        } else {
            Err(ActionError::TerminationFailed {
                pid,
                reason: "OS denied process termination".to_string(),
            })
        }
    }

    fn terminate_group(
        &mut self,
        group: &AppGroup,
        allow_protected_override: bool,
    ) -> Result<usize, ActionError> {
        if group.pids.is_empty() {
            return Err(ActionError::EmptyGroup(group.display_name.clone()));
        }

        let mut terminated = 0usize;
        for &pid in &group.pids {
            match self.terminate_pid(pid, allow_protected_override) {
                Ok(()) => terminated += 1,
                // A helper process may exit on its own after the parent is killed.
                Err(ActionError::ProcessNotFound(_)) => {}
                Err(err) => return Err(err),
            }
        }
        Ok(terminated)
    }
}

/// Opens the OS file manager highlighting the given executable path.
///
/// On Windows, runs `explorer.exe /select,<exe_path>`.
///
/// # Errors
/// Returns [`ActionError::UtilityFailed`] if `exe_path` is empty or the file manager
/// cannot be launched.
pub fn open_file_location(exe_path: &str) -> Result<(), ActionError> {
    let trimmed = exe_path.trim();
    if trimmed.is_empty() {
        return Err(ActionError::UtilityFailed {
            action: "open_file_location".to_string(),
            reason: "executable path is empty".to_string(),
        });
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(format!("/select,{trimmed}"))
            .spawn()
            .map(|_| ())
            .map_err(|err| ActionError::UtilityFailed {
                action: "open_file_location".to_string(),
                reason: err.to_string(),
            })
    }

    #[cfg(not(target_os = "windows"))]
    {
        let parent = std::path::Path::new(trimmed)
            .parent()
            .unwrap_or_else(|| std::path::Path::new("/"));
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        std::process::Command::new(opener)
            .arg(parent)
            .spawn()
            .map(|_| ())
            .map_err(|err| ActionError::UtilityFailed {
                action: "open_file_location".to_string(),
                reason: err.to_string(),
            })
    }
}

/// Gracefully restarts Windows File Explorer (`explorer.exe`) to recover a frozen taskbar or shell.
///
/// # Errors
/// Returns [`ActionError::UtilityFailed`] if `explorer.exe` cannot be restarted or if called on
/// a non-Windows operating system.
pub fn restart_explorer() -> Result<(), ActionError> {
    #[cfg(target_os = "windows")]
    {
        let kill_status = std::process::Command::new("taskkill")
            .args(["/F", "/IM", "explorer.exe"])
            .status()
            .map_err(|err| ActionError::UtilityFailed {
                action: "restart_explorer".to_string(),
                reason: format!("failed to stop explorer.exe: {err}"),
            })?;

        // Exit code 128 means explorer.exe was not running; we can still launch it cleanly.
        if !kill_status.success() && kill_status.code() != Some(128) {
            return Err(ActionError::UtilityFailed {
                action: "restart_explorer".to_string(),
                reason: format!("taskkill exited with status {kill_status}"),
            });
        }

        std::process::Command::new("explorer.exe")
            .spawn()
            .map(|_| ())
            .map_err(|err| ActionError::UtilityFailed {
                action: "restart_explorer".to_string(),
                reason: format!("failed to start explorer.exe: {err}"),
            })
    }

    #[cfg(not(target_os = "windows"))]
    {
        Err(ActionError::UtilityFailed {
            action: "restart_explorer".to_string(),
            reason: "restarting Windows Explorer is only supported on Windows".to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_to_terminate_self_or_kernel_pids() {
        let mut ctrl = SysinfoProcessController::new();
        let self_pid = std::process::id();

        let err_self = ctrl.terminate_pid(self_pid, true);
        assert!(matches!(
            err_self,
            Err(ActionError::ProtectedProcess { .. })
        ));

        let err_sys = ctrl.terminate_pid(4, true);
        assert!(matches!(err_sys, Err(ActionError::ProtectedProcess { .. })));

        let err_idle = ctrl.terminate_pid(0, false);
        assert!(matches!(
            err_idle,
            Err(ActionError::ProtectedProcess { .. })
        ));
    }

    #[test]
    fn open_file_location_rejects_empty_path() {
        let res = open_file_location("   ");
        assert!(matches!(res, Err(ActionError::UtilityFailed { .. })));
    }
}
