//! Embedded Settings view for PULSAR preferences, spike thresholds, and safety guardrails.

use egui::{CornerRadius, RichText, ScrollArea, Stroke, Ui};

use pulsar::config::{ResourceLens, ThemeId, UserSettings};
use pulsar::diagnostics::OptimizationMode;

use super::header::REFRESH_PRESETS_MS;
use super::theme::ThemePalette;

/// Draws the embedded Settings page and returns `true` if any setting was modified.
pub fn draw_settings_view(
    ui: &mut Ui,
    palette: &ThemePalette,
    settings: &mut UserSettings,
) -> bool {
    let mut changed = false;

    ScrollArea::vertical()
        .id_salt("pulsar_settings_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 14.0;

            // 1. Appearance & Telemetry Card
            egui::Frame::NONE
                .fill(palette.bg_surface)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Appearance & Telemetry")
                            .size(14.5)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.add_space(10.0);

                    // Visual Theme
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Visual Theme:")
                                .size(12.5)
                                .color(palette.text_secondary),
                        );
                        ui.add_space(8.0);
                        for &theme in ThemeId::all() {
                            if ui
                                .selectable_label(settings.theme == theme, theme.label())
                                .clicked()
                                && settings.theme != theme
                            {
                                settings.theme = theme;
                                changed = true;
                            }
                        }
                    });

                    ui.add_space(6.0);

                    // Polling Interval
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Refresh Rate:")
                                .size(12.5)
                                .color(palette.text_secondary),
                        );
                        ui.add_space(8.0);
                        for &ms in &REFRESH_PRESETS_MS {
                            let lbl = match ms {
                                500 => "500ms",
                                2000 => "2s",
                                5000 => "5s",
                                _ => "1s",
                            };
                            if ui
                                .selectable_label(settings.tick_rate_ms == ms, lbl)
                                .clicked()
                                && settings.tick_rate_ms != ms
                            {
                                settings.tick_rate_ms = ms;
                                changed = true;
                            }
                        }
                    });

                    ui.add_space(6.0);

                    // Default Resource Lens
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Default Resource Lens:")
                                .size(12.5)
                                .color(palette.text_secondary),
                        );
                        ui.add_space(8.0);
                        for &lens in ResourceLens::all() {
                            if ui
                                .selectable_label(settings.default_lens == lens, lens.label())
                                .clicked()
                                && settings.default_lens != lens
                            {
                                settings.default_lens = lens;
                                changed = true;
                            }
                        }
                    });

                    ui.add_space(6.0);

                    // Default Optimization Mode
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Default Optimization Mode:")
                                .size(12.5)
                                .color(palette.text_secondary),
                        );
                        ui.add_space(8.0);
                        for &mode in OptimizationMode::all() {
                            if ui
                                .selectable_label(settings.default_mode == mode, mode.label())
                                .clicked()
                                && settings.default_mode != mode
                            {
                                settings.default_mode = mode;
                                changed = true;
                            }
                        }
                    });
                });

            // 2. Spike & Bottleneck Alert Thresholds Card
            egui::Frame::NONE
                .fill(palette.bg_surface)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Spike & Bottleneck Alert Thresholds")
                            .size(14.5)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.label(
                        RichText::new(
                            "Events exceeding these thresholds are recorded in the Performance Spike Log.",
                        )
                        .size(11.5)
                        .color(palette.text_muted),
                    );
                    ui.add_space(10.0);

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("CPU Spike Alert (%):")
                                .size(12.5)
                                .color(palette.text_secondary),
                        );
                        if ui
                            .add(
                                egui::Slider::new(
                                    &mut settings.cpu_alert_threshold_pct,
                                    30.0..=98.0,
                                )
                                .step_by(1.0)
                                .suffix("%"),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });

                    ui.add_space(6.0);

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("RAM Spike Alert (%):")
                                .size(12.5)
                                .color(palette.text_secondary),
                        );
                        if ui
                            .add(
                                egui::Slider::new(
                                    &mut settings.mem_alert_threshold_pct,
                                    40.0..=98.0,
                                )
                                .step_by(1.0)
                                .suffix("%"),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });
                });

            // 3. Process Safety Guardrails Card
            egui::Frame::NONE
                .fill(palette.bg_surface)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("Process Safety Guardrails")
                            .size(14.5)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.add_space(8.0);

                    if ui
                        .checkbox(
                            &mut settings.allow_protected_override,
                            "Allow terminating protected OS/system processes (Expert)",
                        )
                        .changed()
                    {
                        changed = true;
                    }

                    ui.add_space(4.0);
                    if settings.allow_protected_override {
                        ui.label(
                            RichText::new(
                                "Warning: Ending critical Windows processes can cause system instability or an immediate crash. Kernel PIDs (0, 4) and PULSAR itself remain permanently locked.",
                            )
                            .size(11.5)
                            .color(palette.critical),
                        );
                    } else {
                        ui.label(
                            RichText::new(
                                "Protected OS processes (lsass.exe, csrss.exe, dwm.exe, etc.) are shielded from accidental termination.",
                            )
                            .size(11.5)
                            .color(palette.healthy),
                        );
                    }
                });
        });

    changed
}
