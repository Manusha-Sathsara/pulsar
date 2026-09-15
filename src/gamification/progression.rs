//! Persistent player progression (XP, level curve, and lifetime stats).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tracing::warn;

use crate::error::ConfigError;

/// Persistent player profile saved to `state.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerProfile {
    /// Total accumulated experience points.
    pub xp: u64,
    /// Current player level (starts at `1`).
    pub level: u32,
    /// Lifetime RAM reclaimed in megabytes.
    pub total_reclaimed_mb: f64,
    /// Longest recorded Zen streak in seconds.
    pub best_zen_streak_secs: u64,
    /// Lifetime count of tamed processes/groups.
    pub bosses_tamed: u32,
}

impl Default for PlayerProfile {
    fn default() -> Self {
        Self {
            xp: 0,
            level: 1,
            total_reclaimed_mb: 0.0,
            best_zen_streak_secs: 0,
            bosses_tamed: 0,
        }
    }
}

impl PlayerProfile {
    /// Returns the total XP threshold required to advance past the given `level`.
    #[must_use]
    pub const fn xp_for_next_level(level: u32) -> u64 {
        let lvl = if level == 0 { 1 } else { level } as u64;
        100 * lvl * lvl
    }

    /// Adds XP and updates `level`, returning `true` if at least one level-up occurred.
    pub fn add_xp(&mut self, amount: u64) -> bool {
        self.xp = self.xp.saturating_add(amount);
        let start_level = self.level;
        while self.xp >= Self::xp_for_next_level(self.level) {
            self.level = self.level.saturating_add(1);
        }
        self.level > start_level
    }

    /// Returns normalized progress (`0.0..=1.0`) toward the next level.
    #[must_use]
    pub fn level_progress(&self) -> f32 {
        let prev_threshold = if self.level <= 1 {
            0
        } else {
            Self::xp_for_next_level(self.level - 1)
        };
        let next_threshold = Self::xp_for_next_level(self.level);
        let span = next_threshold.saturating_sub(prev_threshold).max(1);
        let into_level = self.xp.saturating_sub(prev_threshold);
        (into_level as f32 / span as f32).clamp(0.0, 1.0)
    }

    /// Loads [`PlayerProfile`] from `path`, falling back to defaults if missing or corrupt.
    #[must_use]
    pub fn load_from_path(path: &Path) -> Self {
        let Ok(contents) = fs::read_to_string(path) else {
            return Self::default();
        };

        match serde_json::from_str::<Self>(&contents) {
            Ok(profile) => profile,
            Err(err) => {
                warn!(
                    path = %path.display(),
                    error = %err,
                    "corrupt state.json; falling back to default PlayerProfile"
                );
                Self::default()
            }
        }
    }

    /// Saves [`PlayerProfile`] to `path` as pretty-printed JSON.
    ///
    /// # Errors
    /// Returns [`ConfigError`] if directory creation, JSON serialization, or writing fails.
    pub fn save_to_path(&self, path: &Path) -> Result<(), ConfigError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn xp_curve_levels_up_correctly() {
        let mut profile = PlayerProfile::default();
        assert_eq!(profile.level, 1);
        assert!(!profile.add_xp(50));
        assert_eq!(profile.level, 1);

        assert!(profile.add_xp(50)); // reaches 100 -> level 2
        assert_eq!(profile.level, 2);
        assert!(profile.level_progress() >= 0.0);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = std::env::temp_dir().join(format!("pulsar_profile_{nanos}.json"));

        let mut profile = PlayerProfile::default();
        profile.add_xp(250);
        profile.total_reclaimed_mb = 512.5;
        profile.best_zen_streak_secs = 42;
        profile.bosses_tamed = 3;

        assert!(profile.save_to_path(&path).is_ok());
        let loaded = PlayerProfile::load_from_path(&path);
        assert_eq!(loaded, profile);

        let _ = fs::remove_file(&path);
    }
}
