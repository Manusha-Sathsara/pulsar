//! Configuration management and persistence for PULSAR.

pub mod schema;

use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use tracing::warn;

use crate::error::ConfigError;

pub use schema::{ResourceLens, ThemeId, UserSettings, VisualizationMode};

/// Manages loading and saving [`UserSettings`] to `config.toml` and resolving data paths.
#[derive(Debug, Clone)]
pub struct ConfigManager {
    config_path: PathBuf,
    data_dir: PathBuf,
}

impl ConfigManager {
    /// Creates a [`ConfigManager`] using OS-standard directories via `directories::ProjectDirs`.
    ///
    /// # Errors
    /// Returns [`ConfigError::DirectoryUnavailable`] if the OS home/config directory cannot be resolved.
    pub fn new() -> Result<Self, ConfigError> {
        let dirs =
            ProjectDirs::from("io", "pulsar", "Pulsar").ok_or(ConfigError::DirectoryUnavailable)?;
        Ok(Self {
            config_path: dirs.config_dir().join("config.toml"),
            data_dir: dirs.data_local_dir().to_path_buf(),
        })
    }

    /// Creates a [`ConfigManager`] rooted at an explicit directory (useful for tests).
    #[must_use]
    pub fn with_dir(base_dir: impl AsRef<Path>) -> Self {
        let base = base_dir.as_ref();
        Self {
            config_path: base.join("config.toml"),
            data_dir: base.to_path_buf(),
        }
    }

    /// Returns the path to `config.toml`.
    #[must_use]
    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    /// Returns the local data directory used for state persistence (`state.json`).
    #[must_use]
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Returns the path to `state.json` inside the data directory.
    #[must_use]
    pub fn state_path(&self) -> PathBuf {
        self.data_dir.join("state.json")
    }

    /// Loads [`UserSettings`] from `config.toml`, falling back to defaults if missing or corrupt.
    #[must_use]
    pub fn load(&self) -> UserSettings {
        let Ok(contents) = fs::read_to_string(&self.config_path) else {
            return UserSettings::default();
        };

        match toml::from_str::<UserSettings>(&contents) {
            Ok(settings) => settings,
            Err(err) => {
                warn!(
                    path = %self.config_path.display(),
                    error = %err,
                    "corrupt config.toml; falling back to defaults"
                );
                UserSettings::default()
            }
        }
    }

    /// Saves [`UserSettings`] to `config.toml`, creating parent directories if necessary.
    ///
    /// # Errors
    /// Returns [`ConfigError`] if directory creation, TOML serialization, or file writing fails.
    pub fn save(&self, settings: &UserSettings) -> Result<(), ConfigError> {
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let serialized = toml::to_string_pretty(settings)?;
        fs::write(&self.config_path, serialized)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_test_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        std::env::temp_dir().join(format!("pulsar_test_{name}_{nanos}"))
    }

    #[test]
    fn load_missing_file_returns_defaults() {
        let dir = temp_test_dir("missing");
        let mgr = ConfigManager::with_dir(&dir);
        let loaded = mgr.load();
        assert_eq!(loaded, UserSettings::default());
    }

    #[test]
    fn load_corrupt_file_falls_back_to_defaults() {
        let dir = temp_test_dir("corrupt");
        let mgr = ConfigManager::with_dir(&dir);
        assert!(fs::create_dir_all(&dir).is_ok());
        assert!(fs::write(mgr.config_path(), "not valid = [ toml").is_ok());

        let loaded = mgr.load();
        assert_eq!(loaded, UserSettings::default());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = temp_test_dir("roundtrip");
        let mgr = ConfigManager::with_dir(&dir);
        let custom = UserSettings {
            tick_rate_ms: 250,
            theme: ThemeId::PaperTelemetry,
            default_lens: ResourceLens::Memory,
            show_satellites: false,
            default_mode: crate::diagnostics::OptimizationMode::WorkFocus,
            cpu_alert_threshold_pct: 80.0,
            mem_alert_threshold_pct: 90.0,
            allow_protected_override: true,
        };

        assert!(mgr.save(&custom).is_ok());
        let loaded = mgr.load();
        assert_eq!(loaded, custom);

        let _ = fs::remove_dir_all(&dir);
    }
}
