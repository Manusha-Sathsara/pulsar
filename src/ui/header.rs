//! Top Command Bar (`52px`) for PULSAR.

use egui::{Align, CornerRadius, Key, Layout, RichText, Stroke, TextEdit, Ui};

use pulsar::config::{ResourceLens, ThemeId};
use pulsar::gamification::PlayerProfile;
use pulsar::telemetry::SystemSnapshot;

use super::theme::ThemePalette;

/// Refresh rate options exposed in the Top Command Bar.
pub const REFRESH_PRESETS_MS: [u64; 4] = [500, 1000, 2000, 5000];

/// Actions emitted by the Top Command Bar during a frame.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct HeaderOutput {
    /// New resource lens selected by the user, if changed.
    pub new_lens: Option<ResourceLens>,
    /// New polling interval in milliseconds, if changed.
    pub new_tick_rate_ms: Option<u64>,
    /// Whether the user toggled telemetry freeze.
    pub toggle_freeze: bool,
    /// Whether the user clicked the theme quick-toggle.
    pub cycle_theme: bool,
    /// Whether the user clicked the settings button.
    pub open_settings: bool,
}

/// Draws the `52px` Top Command Bar and returns any user actions triggered this frame.
#[allow(clippy::too_many_arguments)]
pub fn draw_header(
    ui: &mut Ui,
    palette: &ThemePalette,
    snapshot: Option<&SystemSnapshot>,
    active_lens: ResourceLens,
    active_theme: ThemeId,
    profile: &PlayerProfile,
    search_query: &mut String,
    tick_rate_ms: u64,
    is_frozen: bool,
) -> HeaderOutput {
    let mut out = HeaderOutput::default();
    let search_id = ui.make_persistent_id("pulsar_header_search");

    // Handle Ctrl+K shortcut to focus the quick search input.
    if ui.input(|i| i.modifiers.command && i.key_pressed(Key::K)) {
        ui.memory_mut(|m| m.request_focus(search_id));
    }

    ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), 52.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            // Brand mark
            ui.label(
                RichText::new("PULSAR")
                    .size(16.0)
                    .strong()
                    .color(palette.accent_primary),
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
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(spec_text)
                                .size(11.0)
                                .monospace()
                                .color(palette.text_secondary),
                        );
                    });
            }

            ui.separator();

            // 5-way ResourceLens segmented switcher
            for lens in ResourceLens::all() {
                let selected = *lens == active_lens;
                let label = match lens {
                    ResourceLens::Combined => "Combined",
                    ResourceLens::Cpu => "CPU",
                    ResourceLens::Memory => "RAM",
                    ResourceLens::Disk => "Disk",
                    ResourceLens::Network => "Net",
                };
                let fill = if selected {
                    palette.accent_primary.gamma_multiply(0.22)
                } else {
                    palette.bg_surface
                };
                let stroke_color = if selected {
                    palette.accent_primary
                } else {
                    palette.border_subtle
                };
                let text_color = if selected {
                    palette.text_primary
                } else {
                    palette.text_secondary
                };
                let btn = egui::Button::new(RichText::new(label).size(12.0).color(text_color))
                    .fill(fill)
                    .stroke(Stroke::new(1.0_f32, stroke_color))
                    .corner_radius(CornerRadius::same(6));
                if ui.add(btn).clicked() && !selected {
                    out.new_lens = Some(*lens);
                }
            }

            // Right-aligned controls
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                // Settings gear button
                let gear_btn =
                    egui::Button::new(RichText::new("⚙").size(14.0).color(palette.text_primary))
                        .fill(palette.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                        .corner_radius(CornerRadius::same(6));
                if ui.add(gear_btn).on_hover_text("Settings").clicked() {
                    out.open_settings = true;
                }

                // Theme quick-toggle
                let theme_short = match active_theme {
                    ThemeId::ObsidianCockpit => "Obsidian",
                    ThemeId::PaperTelemetry => "Paper",
                    ThemeId::HighContrast => "Contrast",
                };
                let theme_btn = egui::Button::new(
                    RichText::new(theme_short)
                        .size(11.0)
                        .color(palette.text_secondary),
                )
                .fill(palette.bg_elevated)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(6));
                if ui
                    .add(theme_btn)
                    .on_hover_text("Cycle visual theme")
                    .clicked()
                {
                    out.cycle_theme = true;
                }

                // Refresh rate selector + Freeze
                let freeze_label = if is_frozen { "Frozen" } else { "Freeze" };
                let freeze_fill = if is_frozen {
                    palette.charged.gamma_multiply(0.25)
                } else {
                    palette.bg_elevated
                };
                let freeze_stroke = if is_frozen {
                    palette.charged
                } else {
                    palette.border_subtle
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(freeze_label).size(11.0).color(
                            if is_frozen {
                                palette.charged
                            } else {
                                palette.text_secondary
                            },
                        ))
                        .fill(freeze_fill)
                        .stroke(Stroke::new(1.0_f32, freeze_stroke))
                        .corner_radius(CornerRadius::same(6)),
                    )
                    .on_hover_text("Pause/Resume live telemetry updates")
                    .clicked()
                {
                    out.toggle_freeze = true;
                }

                let rate_label = match tick_rate_ms {
                    500 => "500ms".to_string(),
                    1000 => "1s".to_string(),
                    2000 => "2s".to_string(),
                    5000 => "5s".to_string(),
                    other => format!("{other}ms"),
                };
                egui::ComboBox::from_id_salt("pulsar_tick_rate_combo")
                    .width(62.0)
                    .selected_text(RichText::new(rate_label).size(11.0).monospace())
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

                // Quick search box (Ctrl+K)
                let search_edit = TextEdit::singleline(search_query)
                    .id(search_id)
                    .desired_width(140.0)
                    .hint_text("Search (Ctrl+K)");
                ui.add(search_edit);

                // Level & XP pill
                let lvl_text = format!("LVL {} · {} XP", profile.level, profile.xp);
                egui::Frame::NONE
                    .fill(palette.bg_elevated)
                    .stroke(Stroke::new(
                        1.0_f32,
                        palette.accent_primary.gamma_multiply(0.5),
                    ))
                    .corner_radius(CornerRadius::same(255))
                    .inner_margin(egui::Margin::symmetric(10, 3))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(lvl_text)
                                .size(11.0)
                                .monospace()
                                .strong()
                                .color(palette.accent_primary),
                        );
                    })
                    .response
                    .on_hover_text(format!(
                        "Level {} ({:.0}% to next) · {:.1} MB reclaimed · {} bosses tamed",
                        profile.level,
                        profile.level_progress() * 100.0,
                        profile.total_reclaimed_mb,
                        profile.bosses_tamed
                    ));
            });
        },
    );

    out
}
