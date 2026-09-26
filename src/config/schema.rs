//! Configuration schema types and defaults for PULSAR.

use serde::{Deserialize, Serialize};

use crate::diagnostics::OptimizationMode;

/// Visual theme preset identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ThemeId {
    /// Deep-space dark cockpit theme (default).
    #[default]
    ObsidianCockpit,
    /// Crisp light telemetry theme.
    PaperTelemetry,
    /// High-contrast accessibility theme.
    HighContrast,
}

impl ThemeId {
    /// Returns all available theme variants in display order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::ObsidianCockpit,
            Self::PaperTelemetry,
            Self::HighContrast,
        ]
    }

    /// Returns a human-readable label for the theme.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ObsidianCockpit => "Obsidian Cockpit",
            Self::PaperTelemetry => "Paper Telemetry",
            Self::HighContrast => "High Contrast",
        }
    }
}

/// Active resource focus lens for filtering and impact weighting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ResourceLens {
    /// Combined CPU, memory, and I/O impact (default).
    #[default]
    Combined,
    /// CPU utilization focus.
    Cpu,
    /// Physical memory utilization focus.
    Memory,
    /// Disk I/O throughput focus.
    Disk,
    /// Network activity focus.
    Network,
}

impl ResourceLens {
    /// Returns all available resource lenses in display order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::Combined,
            Self::Cpu,
            Self::Memory,
            Self::Disk,
            Self::Network,
        ]
    }

    /// Returns a human-readable label for the resource lens.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Combined => "Combined",
            Self::Cpu => "CPU",
            Self::Memory => "Memory",
            Self::Disk => "Disk",
            Self::Network => "Network",
        }
    }
}

/// Primary visualization mode in the cockpit canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum VisualizationMode {
    /// Orbital core with orbiting application satellites (default).
    #[default]
    OrbitalCore,
    /// Proportional territory treemap of resource consumers.
    TerritoryMap,
    /// Historical pulse trend charts.
    PulseTrends,
}

impl VisualizationMode {
    /// Returns all available visualization modes in display order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[Self::OrbitalCore, Self::TerritoryMap, Self::PulseTrends]
    }

    /// Returns a human-readable label for the visualization mode.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::OrbitalCore => "Orbital Core",
            Self::TerritoryMap => "Territory Map",
            Self::PulseTrends => "Pulse Trends",
        }
    }
}

/// User-configurable settings persisted to `config.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    /// Telemetry polling interval in milliseconds.
    pub tick_rate_ms: u64,
    /// Selected visual theme.
    pub theme: ThemeId,
    /// Default resource lens on startup.
    pub default_lens: ResourceLens,
    /// Whether to render orbiting app satellites around the core.
    pub show_satellites: bool,
    /// Default optimization profile for background cleanup scanning.
    pub default_mode: OptimizationMode,
    /// System CPU percentage threshold above which a spike event is logged.
    pub cpu_alert_threshold_pct: f32,
    /// System RAM percentage threshold above which a spike event is logged.
    pub mem_alert_threshold_pct: f32,
    /// Whether to allow overriding protected-process guardrails (kernel/self remain locked).
    pub allow_protected_override: bool,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            tick_rate_ms: 1000,
            theme: ThemeId::ObsidianCockpit,
            default_lens: ResourceLens::Combined,
            show_satellites: true,
            default_mode: OptimizationMode::Balanced,
            cpu_alert_threshold_pct: 70.0,
            mem_alert_threshold_pct: 85.0,
            allow_protected_override: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_roundtrip_toml() {
        let defaults = UserSettings::default();
        let serialized = toml::to_string(&defaults);
        assert!(serialized.is_ok());
        if let Ok(toml_str) = serialized {
            let parsed: Result<UserSettings, _> = toml::from_str(&toml_str);
            assert_eq!(parsed.ok(), Some(defaults));
        }
    }

    #[test]
    fn partial_toml_uses_defaults_for_missing_fields() {
        let partial = "tick_rate_ms = 500\ntheme = \"HighContrast\"\n";
        let parsed: Result<UserSettings, _> = toml::from_str(partial);
        assert!(parsed.is_ok());
        if let Ok(settings) = parsed {
            assert_eq!(settings.tick_rate_ms, 500);
            assert_eq!(settings.theme, ThemeId::HighContrast);
            assert_eq!(settings.default_lens, ResourceLens::Combined);
            assert!(settings.show_satellites);
        }
    }
}
