//! Visual themes, semantic color tokens, and shared formatting helpers for PULSAR.

use egui::{Color32, CornerRadius, Stroke, Visuals};

use pulsar::config::ThemeId;
use pulsar::diagnostics::SystemStatus;
use pulsar::telemetry::AppCategory;

/// 10-slice colorblind-considerate process palette.
pub const SLICE_PALETTE: [Color32; 10] = [
    Color32::from_rgb(0x00, 0xC4, 0xFF), // 0: Cyan Accent
    Color32::from_rgb(0xF5, 0x9E, 0x0B), // 1: Amber
    Color32::from_rgb(0x10, 0xD9, 0x94), // 2: Emerald
    Color32::from_rgb(0xFB, 0x71, 0x85), // 3: Coral
    Color32::from_rgb(0x81, 0x8C, 0xF8), // 4: Indigo
    Color32::from_rgb(0x84, 0xCC, 0x16), // 5: Lime
    Color32::from_rgb(0xFB, 0x92, 0x3C), // 6: Orange
    Color32::from_rgb(0xE8, 0x79, 0xF9), // 7: Magenta
    Color32::from_rgb(0x60, 0xA5, 0xFA), // 8: Cobalt
    Color32::from_rgb(0xEA, 0xCC, 0x15), // 9: Gold
];

/// Neutral slate color for aggregated `"Other"` long-tail slices.
pub const OTHER_SLICE_COLOR: Color32 = Color32::from_rgb(0x47, 0x55, 0x69);

/// Complete color token set for a PULSAR visual theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    /// Left navigation sidebar background.
    pub bg_sidebar: Color32,
    /// Primary window canvas background.
    pub bg_canvas: Color32,
    /// Cards, panels, and chart containers.
    pub bg_surface: Color32,
    /// Hovered rows, inputs, and elevated surfaces.
    pub bg_elevated: Color32,
    /// Hairline dividers and card borders.
    pub border_subtle: Color32,
    /// Headings and primary metrics.
    pub text_primary: Color32,
    /// Labels, metadata, and descriptions.
    pub text_secondary: Color32,
    /// Inactive hints and axis ticks.
    pub text_muted: Color32,
    /// Interactive focus and active navigation accent.
    pub accent_primary: Color32,
    /// Healthy / Optimal status color.
    pub healthy: Color32,
    /// Moderate workload status color.
    pub moderate: Color32,
    /// Elevated workload status color.
    pub elevated: Color32,
    /// High-load status color.
    pub high_load: Color32,
    /// Critical saturation / danger color.
    pub critical: Color32,
    /// Whether this theme is a light-mode palette.
    pub is_light: bool,
}

impl ThemePalette {
    /// Resolves the [`ThemePalette`] for a given [`ThemeId`].
    #[must_use]
    pub const fn from_id(id: ThemeId) -> Self {
        match id {
            ThemeId::ObsidianCockpit => Self {
                bg_sidebar: Color32::from_rgb(0x0D, 0x15, 0x20),
                bg_canvas: Color32::from_rgb(0x11, 0x1B, 0x2B),
                bg_surface: Color32::from_rgb(0x17, 0x23, 0x36),
                bg_elevated: Color32::from_rgb(0x1E, 0x2D, 0x44),
                border_subtle: Color32::from_rgb(0x23, 0x33, 0x4B),
                text_primary: Color32::from_rgb(0xEB, 0xF2, 0xFA),
                text_secondary: Color32::from_rgb(0x94, 0xA3, 0xB8),
                text_muted: Color32::from_rgb(0x64, 0x74, 0x8B),
                accent_primary: Color32::from_rgb(0x00, 0xC4, 0xFF),
                healthy: Color32::from_rgb(0x10, 0xD9, 0x94),
                moderate: Color32::from_rgb(0x00, 0xC4, 0xFF),
                elevated: Color32::from_rgb(0xF5, 0x9E, 0x0B),
                high_load: Color32::from_rgb(0xFB, 0x92, 0x3C),
                critical: Color32::from_rgb(0xEF, 0x44, 0x44),
                is_light: false,
            },
            ThemeId::PaperTelemetry => Self {
                bg_sidebar: Color32::from_rgb(0xEA, 0xEF, 0xF6),
                bg_canvas: Color32::from_rgb(0xF4, 0xF6, 0xFA),
                bg_surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                bg_elevated: Color32::from_rgb(0xE9, 0xEE, 0xF6),
                border_subtle: Color32::from_rgb(0xD5, 0xDC, 0xE8),
                text_primary: Color32::from_rgb(0x0F, 0x17, 0x2A),
                text_secondary: Color32::from_rgb(0x47, 0x55, 0x69),
                text_muted: Color32::from_rgb(0x94, 0xA3, 0xB8),
                accent_primary: Color32::from_rgb(0x02, 0x84, 0xC7),
                healthy: Color32::from_rgb(0x05, 0x96, 0x69),
                moderate: Color32::from_rgb(0x02, 0x84, 0xC7),
                elevated: Color32::from_rgb(0xD9, 0x77, 0x06),
                high_load: Color32::from_rgb(0xEA, 0x58, 0x0C),
                critical: Color32::from_rgb(0xDC, 0x26, 0x26),
                is_light: true,
            },
            ThemeId::HighContrast => Self {
                bg_sidebar: Color32::from_rgb(0x00, 0x00, 0x00),
                bg_canvas: Color32::from_rgb(0x00, 0x00, 0x00),
                bg_surface: Color32::from_rgb(0x0A, 0x0A, 0x0A),
                bg_elevated: Color32::from_rgb(0x16, 0x16, 0x16),
                border_subtle: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                text_primary: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                text_secondary: Color32::from_rgb(0xE2, 0xE8, 0xF0),
                text_muted: Color32::from_rgb(0xCB, 0xD5, 0xE1),
                accent_primary: Color32::from_rgb(0x00, 0xE5, 0xFF),
                healthy: Color32::from_rgb(0x00, 0xFF, 0xAA),
                moderate: Color32::from_rgb(0x00, 0xE5, 0xFF),
                elevated: Color32::from_rgb(0xFF, 0xD6, 0x00),
                high_load: Color32::from_rgb(0xFF, 0x88, 0x00),
                critical: Color32::from_rgb(0xFF, 0x2A, 0x55),
                is_light: false,
            },
        }
    }
}

/// Returns the semantic color for a [`SystemStatus`] using the active [`ThemePalette`].
#[must_use]
pub const fn status_color(status: SystemStatus, palette: &ThemePalette) -> Color32 {
    match status {
        SystemStatus::Optimal => palette.healthy,
        SystemStatus::Moderate => palette.moderate,
        SystemStatus::Elevated => palette.elevated,
        SystemStatus::HighLoad => palette.high_load,
        SystemStatus::Critical => palette.critical,
    }
}

/// Returns a consistent perceptual color for an [`AppCategory`].
#[must_use]
pub const fn category_color(category: AppCategory) -> Color32 {
    match category {
        AppCategory::Browser => SLICE_PALETTE[0],
        AppCategory::DevTools => SLICE_PALETTE[4],
        AppCategory::System => SLICE_PALETTE[8],
        AppCategory::Games3D => SLICE_PALETTE[3],
        AppCategory::Media => SLICE_PALETTE[7],
        AppCategory::Comms => SLICE_PALETTE[2],
        AppCategory::Containers => SLICE_PALETTE[1],
        AppCategory::AiLocal => SLICE_PALETTE[5],
        AppCategory::Background => SLICE_PALETTE[6],
        AppCategory::Other => OTHER_SLICE_COLOR,
    }
}

/// Applies the given [`ThemePalette`] to the `egui::Context` visuals and spacing.
pub fn apply_theme(ctx: &egui::Context, palette: &ThemePalette) {
    let mut visuals = if palette.is_light {
        Visuals::light()
    } else {
        Visuals::dark()
    };

    visuals.panel_fill = palette.bg_canvas;
    visuals.window_fill = palette.bg_surface;
    visuals.extreme_bg_color = palette.bg_canvas;
    visuals.faint_bg_color = palette.bg_elevated;
    visuals.override_text_color = Some(palette.text_primary);

    visuals.selection.bg_fill = palette.accent_primary.gamma_multiply(0.28);
    visuals.selection.stroke = Stroke::new(1.0_f32, palette.accent_primary);

    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.window_stroke = Stroke::new(1.0_f32, palette.border_subtle);

    visuals.widgets.noninteractive.bg_fill = palette.bg_surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, palette.border_subtle);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, palette.text_secondary);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = palette.bg_elevated;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, palette.border_subtle);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, palette.text_primary);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = palette.bg_elevated;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, palette.accent_primary);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.5_f32, palette.text_primary);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = palette.accent_primary.gamma_multiply(0.25);
    visuals.widgets.active.bg_stroke = Stroke::new(1.5_f32, palette.accent_primary);
    visuals.widgets.active.fg_stroke = Stroke::new(1.5_f32, palette.text_primary);
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    ctx.set_visuals(visuals);
}

/// Formats a byte count into a human-readable string (`B`, `KB`, `MB`, `GB`).
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Formats a bytes-per-second throughput into a compact string.
#[must_use]
pub fn format_bps(bps: u64) -> String {
    format!("{}/s", format_bytes(bps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_match_theme_brightness() {
        assert!(!ThemePalette::from_id(ThemeId::ObsidianCockpit).is_light);
        assert!(ThemePalette::from_id(ThemeId::PaperTelemetry).is_light);
        assert!(!ThemePalette::from_id(ThemeId::HighContrast).is_light);
    }

    #[test]
    fn format_bytes_scales_cleanly() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2 KB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MB");
    }
}
