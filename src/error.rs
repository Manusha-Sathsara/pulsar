//! Typed error definitions for PULSAR's domain core.

use thiserror::Error;

/// Top-level application error encompassing configuration, telemetry, and process actions.
#[derive(Debug, Error)]
pub enum AppError {
    /// Configuration loading, parsing, or persistence error.
    #[error("configuration error: {0}")]
    Config(#[from] ConfigError),

    /// System telemetry collection or provider error.
    #[error("telemetry error: {0}")]
    Telemetry(#[from] TelemetryError),

    /// Process action or guardrail error.
    #[error("action error: {0}")]
    Action(#[from] ActionError),

    /// Generic filesystem or I/O error.
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Errors arising from reading, parsing, or writing configuration and state files.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// Could not resolve an OS-standard project directory.
    #[error("unable to determine application config or data directory")]
    DirectoryUnavailable,

    /// Filesystem I/O failure.
    #[error("configuration I/O error: {0}")]
    Io(#[from] std::io::Error),

    /// TOML deserialization failure.
    #[error("failed to parse TOML configuration: {0}")]
    TomlParse(#[from] toml::de::Error),

    /// TOML serialization failure.
    #[error("failed to serialize TOML configuration: {0}")]
    TomlSerialize(#[from] toml::ser::Error),

    /// JSON deserialization/serialization failure for persisted state.
    #[error("failed to process JSON state: {0}")]
    Json(#[from] serde_json::Error),
}

/// Errors arising from system telemetry sampling.
#[derive(Debug, Error)]
pub enum TelemetryError {
    /// The underlying telemetry source failed to refresh metrics.
    #[error("telemetry refresh failed: {0}")]
    RefreshFailed(String),

    /// A scripted or mock telemetry provider has no remaining samples.
    #[error("no more telemetry samples available")]
    NoMoreSamples,

    /// Required system metadata could not be queried.
    #[error("system information unavailable: {0}")]
    SystemInfoUnavailable(String),
}

/// Errors arising from process control actions and safety guardrails.
#[derive(Debug, Error)]
pub enum ActionError {
    /// Attempted to terminate a protected OS or self process without valid override.
    #[error("refused to terminate protected process '{name}' (PID {pid})")]
    ProtectedProcess {
        /// Process identifier.
        pid: u32,
        /// Process name.
        name: String,
    },

    /// Target PID could not be found in the active process table.
    #[error("process with PID {0} was not found")]
    ProcessNotFound(u32),

    /// OS refused or failed to terminate the target process.
    #[error("failed to terminate process PID {pid}: {reason}")]
    TerminationFailed {
        /// Process identifier.
        pid: u32,
        /// Human-readable failure reason.
        reason: String,
    },

    /// Attempted to act on an application group with no active PIDs.
    #[error("application group '{0}' contains no active processes")]
    EmptyGroup(String),

    /// A system utility helper action failed.
    #[error("utility action '{action}' failed: {reason}")]
    UtilityFailed {
        /// Utility action name.
        action: String,
        /// Human-readable failure reason.
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_display_messages_are_descriptive() {
        let err = AppError::from(ActionError::ProtectedProcess {
            pid: 4,
            name: "System".to_string(),
        });
        assert!(err.to_string().contains("System"));
        assert!(err.to_string().contains('4'));

        let tel = AppError::from(TelemetryError::NoMoreSamples);
        assert!(tel.to_string().contains("no more telemetry samples"));
    }
}
