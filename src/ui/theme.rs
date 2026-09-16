//! Visual themes, semantic color tokens, and shared formatting helpers for PULSAR.

use egui::{Color32, CornerRadius, Stroke, Visuals};

use pulsar::config::ThemeId;
use pulsar::gamification::LoadTier;
use pulsar::telemetry::AppCategory;

/// 10-slice colorblind-considerate process palette from `VISUAL_IDENTITY.md`.
pub const SLICE_PALETTE: [Color32; 10] = [
    Color32::from_rgb(0x38, 0xBD, 0xF8), // 0: Orbital Cyan
    Color32::from_rgb(0xF5, 0x9E, 0x0B), // 1: Solar Amber
    Color32::from_rgb(0x14, 0xB8, 0xA6), // 2: Bio Teal
    Color32::from_rgb(0xFB, 0x71, 0x85), // 3: Signal Coral
    Color32::from_rgb(0x81, 0x8C, 0xF8), // 4: Indigo Pulse
    Color32::from_rgb(0x84, 0xCC, 0x16), // 5: Lime Telemetry
    Color32::from_rgb(0xFB, 0x92, 0x3C), // 6: Apricot Spark
    Color32::from_rgb(0xE8, 0x79, 0xF9), // 7: Magenta Drift
    Color32::from_rgb(0x60, 0xA5, 0xFA), // 8: Cobalt Deep
    Color32::from_rgb(0xEA, 0xCC, 0x15), // 9: Gold Ochre
];

/// Neutral slate color for aggregated `"Other"` long-tail slices.
pub const OTHER_SLICE_COLOR: Color32 = Color32::from_rgb(0x47, 0x55, 0x69);

/// Complete color token set for a PULSAR visual theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePalette {
    /// Primary window canvas background.
    pub bg_canvas: Color32,
    /// Cards, panels, and orbital well background.
    pub bg_surface: Color32,
    /// Modals, tooltips, and hovered rows.
    pub bg_elevated: Color32,
    /// Hairline dividers and card borders.
    pub border_subtle: Color32,
    /// Headings and primary metrics.
    pub text_primary: Color32,
    /// Labels, metadata, and PIDs.
    pub text_secondary: Color32,
    /// Inactive hints and axis ticks.
    pub text_muted: Color32,
    /// Interactive focus and active tab accent.
    pub accent_primary: Color32,
    /// Zen tier semantic color.
    pub zen: Color32,
    /// Flow tier semantic color.
    pub flow: Color32,
    /// Charged tier semantic color.
    pub charged: Color32,
    /// Overdrive tier semantic color.
    pub overdrive: Color32,
    /// Critical tier semantic color.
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
                bg_canvas: Color32::from_rgb(0x0B, 0x0F, 0x17),
                bg_surface: Color32::from_rgb(0x12, 0x18, 0x24),
                bg_elevated: Color32::from_rgb(0x19, 0x22, 0x33),
                border_subtle: Color32::from_rgb(0x23, 0x2F, 0x46),
                text_primary: Color32::from_rgb(0xE6, 0xED, 0xF7),
                text_secondary: Color32::from_rgb(0x8B, 0x9B, 0xB4),
                text_muted: Color32::from_rgb(0x5A, 0x6B, 0x84),
                accent_primary: Color32::from_rgb(0x38, 0xBD, 0xF8),
                zen: Color32::from_rgb(0x2D, 0xD4, 0xBF),
                flow: Color32::from_rgb(0x38, 0xBD, 0xF8),
                charged: Color32::from_rgb(0xFB, 0xBF, 0x24),
                overdrive: Color32::from_rgb(0xFB, 0x92, 0x3C),
                critical: Color32::from_rgb(0xF4, 0x3F, 0x5E),
                is_light: false,
            },
            ThemeId::PaperTelemetry => Self {
                bg_canvas: Color32::from_rgb(0xF4, 0xF6, 0xFA),
                bg_surface: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                bg_elevated: Color32::from_rgb(0xE9, 0xEE, 0xF6),
                border_subtle: Color32::from_rgb(0xD5, 0xDC, 0xE8),
                text_primary: Color32::from_rgb(0x0F, 0x17, 0x2A),
                text_secondary: Color32::from_rgb(0x47, 0x55, 0x69),
                text_muted: Color32::from_rgb(0x94, 0xA3, 0xB8),
                accent_primary: Color32::from_rgb(0x02, 0x84, 0xC7),
                zen: Color32::from_rgb(0x0D, 0x94, 0x88),
                flow: Color32::from_rgb(0x02, 0x84, 0xC7),
                charged: Color32::from_rgb(0xD9, 0x77, 0x06),
                overdrive: Color32::from_rgb(0xEA, 0x58, 0x0C),
                critical: Color32::from_rgb(0xDC, 0x26, 0x26),
                is_light: true,
            },
            ThemeId::HighContrast => Self {
                bg_canvas: Color32::from_rgb(0x00, 0x00, 0x00),
                bg_surface: Color32::from_rgb(0x0A, 0x0A, 0x0A),
                bg_elevated: Color32::from_rgb(0x14, 0x14, 0x14),
                border_subtle: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                text_primary: Color32::from_rgb(0xFF, 0xFF, 0xFF),
                text_secondary: Color32::from_rgb(0xE2, 0xE8, 0xF0),
                text_muted: Color32::from_rgb(0xCB, 0xD5, 0xE1),
                accent_primary: Color32::from_rgb(0x00, 0xE5, 0xFF),
                zen: Color32::from_rgb(0x00, 0xFF, 0xAA),
                flow: Color32::from_rgb(0x00, 0xE5, 0xFF),
                charged: Color32::from_rgb(0xFF, 0xD6, 0x00),
                overdrive: Color32::from_rgb(0xFF, 0x88, 0x00),
                critical: Color32::from_rgb(0xFF, 0x2A, 0x55),
                is_light: false,
            },
        }
    }
}

/// Returns the semantic color for a [`LoadTier`] using the active [`ThemePalette`].
#[must_use]
pub const fn load_tier_color(tier: LoadTier, palette: &ThemePalette) -> Color32 {
    match tier {
        LoadTier::Zen => palette.zen,
        LoadTier::Flow => palette.flow,
        LoadTier::Charged => palette.charged,
        LoadTier::Overdrive => palette.overdrive,
        LoadTier::Critical => palette.critical,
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
