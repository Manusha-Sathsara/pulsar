//! Clean 48px Top Header Bar for PULSAR.

use egui::{Align, CornerRadius, Key, Layout, RichText, Stroke, TextEdit, Ui};

use pulsar::config::ThemeId;
use pulsar::telemetry::SystemSnapshot;

use super::sidebar::NavSection;
use super::theme::ThemePalette;

/// Refresh rate options exposed in the Top Header Bar.
pub const REFRESH_PRESETS_MS: [u64; 4] = [500, 1000, 2000, 5000];

/// Actions emitted by the Top Header Bar during a frame.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HeaderOutput {
    /// New polling interval in milliseconds, if changed.
    pub new_tick_rate_ms: Option<u64>,
    /// Whether the user toggled live/paused telemetry updates.
    pub toggle_freeze: bool,
    /// Whether the user clicked the theme toggle.
    pub cycle_theme: bool,
}

/// Draws the `48px` Top Header Bar and returns any user actions triggered this frame.
#[allow(clippy::too_many_arguments)]
pub fn draw_header(
    ui: &mut Ui,
    palette: &ThemePalette,
    section: NavSection,
    snapshot: Option<&SystemSnapshot>,
    active_theme: ThemeId,
    search_query: &mut String,
    tick_rate_ms: u64,
    is_frozen: bool,
) -> HeaderOutput {
    let mut out = HeaderOutput::default();
    let search_id = ui.make_persistent_id("pulsar_header_search");

    // Handle Ctrl+K shortcut to focus the search box.
    if ui.input(|i| i.modifiers.command && i.key_pressed(Key::K)) {
        ui.memory_mut(|m| m.request_focus(search_id));
    }

    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 40.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;

            // Current NavSection title
            ui.label(
                RichText::new(section.label())
                    .size(16.0)
                    .strong()
                    .color(palette.text_primary),
            );

            // Hardware spec chip (OS · NC · N GB)
            if let Some(snap) = snapshot {
                let ram_gb = (snap.total_memory_bytes as f64 / (1024.0 * 1024.0 * 1024.0)).round();
                let short_os = snap.os_version.split_whitespace().next().unwrap_or("OS");
                let spec_text = format!("{short_os} · {}C · {ram_gb:.0} GB", snap.cpu_cores);
                egui::Frame::NONE
                    .fill(palette.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                    .corner_radius(CornerRadius::same(255))
                    .inner_margin(egui::Margin::symmetric(10, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(spec_text)
                                .size(11.0)
                                .monospace()
                                .color(palette.text_secondary),
                        );
                    });
            }

            // Right-aligned controls
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;

                // Theme toggle (Dark / Light / Contrast)
                let theme_label = match active_theme {
                    ThemeId::ObsidianCockpit => "Dark",
                    ThemeId::PaperTelemetry => "Light",
                    ThemeId::HighContrast => "Contrast",
                };
                let theme_btn = egui::Button::new(
                    RichText::new(theme_label)
                        .size(11.5)
                        .color(palette.text_secondary),
                )
                .fill(palette.bg_elevated)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(6));
                if ui
                    .add(theme_btn)
                    .on_hover_text("Switch color theme (Dark / Light / High Contrast)")
                    .clicked()
                {
                    out.cycle_theme = true;
                }

                // Pause / Live toggle
                let live_label = if is_frozen { "Paused" } else { "● Live" };
                let live_color = if is_frozen {
                    palette.elevated
                } else {
                    palette.healthy
                };
                let live_fill = if is_frozen {
                    palette.elevated.gamma_multiply(0.18)
                } else {
                    palette.healthy.gamma_multiply(0.14)
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(live_label).size(11.5).color(live_color))
                            .fill(live_fill)
                            .stroke(Stroke::new(1.0_f32, live_color.gamma_multiply(0.6)))
                            .corner_radius(CornerRadius::same(6)),
                    )
                    .on_hover_text("Pause or resume live telemetry updates")
                    .clicked()
                {
                    out.toggle_freeze = true;
                }

                // Refresh rate selector
                let rate_label = match tick_rate_ms {
                    500 => "500ms".to_string(),
                    1000 => "1s".to_string(),
                    2000 => "2s".to_string(),
                    5000 => "5s".to_string(),
                    other => format!("{other}ms"),
                };
                egui::ComboBox::from_id_salt("pulsar_tick_rate_combo")
                    .width(64.0)
                    .selected_text(RichText::new(rate_label).size(11.5).monospace())
                    .show_ui(ui, |ui| {
                        for &ms in &REFRESH_PRESETS_MS {
                            let lbl = match ms {
                                500 => "500ms",
                                2000 => "2s",
                                5000 => "5s",
                                _ => "1s",
                            };
                            if ui.selectable_label(tick_rate_ms == ms, lbl).clicked() {
                                out.new_tick_rate_ms = Some(ms);
                            }
                        }
                    });

                // Search box (Ctrl+K)
                if !search_query.is_empty()
                    && ui
                        .add(
                            egui::Button::new(
                                RichText::new("×").size(12.0).color(palette.text_secondary),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Clear search")
                        .clicked()
                {
                    search_query.clear();
                }

                ui.add_sized(
                    [180.0, 26.0],
                    TextEdit::singleline(search_query)
                        .id(search_id)
                        .hint_text("Search apps (Ctrl+K)"),
                );
            });
        },
    );

    out
}
