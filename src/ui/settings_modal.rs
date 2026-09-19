//! Settings modal for configuring telemetry rate, theme, Boss thresholds, and guardrails.

use egui::{Align2, RichText, Slider, Window};

use pulsar::config::{ThemeId, UserSettings};

use super::header::REFRESH_PRESETS_MS;
use super::theme::ThemePalette;

/// Output emitted by the Settings modal when open.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SettingsModalOutput {
    /// Whether any setting was modified this frame.
    pub changed: bool,
    /// Whether the polling tick rate was modified.
    pub tick_rate_changed: bool,
    /// Whether the theme was modified.
    pub theme_changed: bool,
}

/// Draws the Settings modal window when `open` is `true`.
pub fn draw_settings_modal(
    ctx: &egui::Context,
    palette: &ThemePalette,
    settings: &mut UserSettings,
    open: &mut bool,
) -> SettingsModalOutput {
    let mut out = SettingsModalOutput::default();
    if !*open {
        return out;
    }

    let mut is_open = *open;
    Window::new("PULSAR Settings")
        .open(&mut is_open)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .default_width(380.0)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;

            // Theme selector
            ui.horizontal(|ui| {
                ui.label(RichText::new("Visual Theme").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("settings_theme_combo")
                        .selected_text(settings.theme.label())
                        .show_ui(ui, |ui| {
                            for &theme in ThemeId::all() {
                                if ui
                                    .selectable_value(&mut settings.theme, theme, theme.label())
                                    .changed()
                                {
                                    out.changed = true;
                                    out.theme_changed = true;
                                }
                            }
                        });
                });
            });

            // Tick rate selector
            ui.horizontal(|ui| {
                ui.label(RichText::new("Telemetry Refresh Rate").strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for &ms in REFRESH_PRESETS_MS.iter().rev() {
                        let label = match ms {
                            500 => "500ms",
                            2000 => "2s",
                            5000 => "5s",
                            _ => "1s",
                        };
                        if ui
                            .selectable_label(settings.tick_rate_ms == ms, label)
                            .clicked()
                            && settings.tick_rate_ms != ms
                        {
                            settings.tick_rate_ms = ms;
                            out.changed = true;
                            out.tick_rate_changed = true;
                        }
                    }
                });
            });

            ui.separator();

            // Boss thresholds
            ui.label(RichText::new("Boss Hog Detection Thresholds").strong());
            if ui
                .add(
                    Slider::new(&mut settings.boss_cpu_threshold_pct, 5.0..=90.0)
                        .text("CPU % threshold")
                        .suffix("%"),
                )
                .changed()
            {
                out.changed = true;
            }
            if ui
                .add(
                    Slider::new(&mut settings.boss_mem_threshold_pct, 5.0..=80.0)
                        .text("RAM % threshold")
                        .suffix("%"),
                )
                .changed()
            {
                out.changed = true;
            }

            ui.separator();

            // Feature toggles
            if ui
                .checkbox(&mut settings.show_satellites, "Show Orbital Satellite Orbs & Boss Reticle")
                .changed()
            {
                out.changed = true;
            }
            if ui
                .checkbox(&mut settings.show_quests, "Show Quests & Achievements Strip")
                .changed()
            {
                out.changed = true;
            }

            ui.separator();

            // Protected-process override with explicit safety warning
            if ui
                .checkbox(
                    &mut settings.allow_protected_override,
                    "Allow Protected Process Override",
                )
                .changed()
            {
                out.changed = true;
            }
            if settings.allow_protected_override {
                ui.label(
                    RichText::new(
                        "⚠ Warning: Overriding ProcessGuard allows terminating system services. \
                         Kernel PIDs (0, 4) and PULSAR itself remain hard-locked.",
                    )
                    .size(11.0)
                    .color(palette.overdrive),
                );
            } else {
                ui.label(
                    RichText::new(
                        "ProcessGuard is active: critical OS processes are protected from termination.",
                    )
                    .size(11.0)
                    .color(palette.text_muted),
                );
            }
        });

    *open = is_open;
    out
}
