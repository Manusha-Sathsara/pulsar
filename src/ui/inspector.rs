//! Selected App/Process Inspector drawer with plain-English info, 30s sparkline, and safe actions.

use egui::{CornerRadius, RichText, Sense, Stroke, Ui};

use pulsar::actions::{open_file_location, Watchlist};
use pulsar::diagnostics::{lookup_process_info, SafetyAdvice};
use pulsar::telemetry::AppGroup;

use super::territory_map::{draw_sparkline, TelemetryHistory};
use super::theme::{category_color, format_bps, format_bytes, ThemePalette};

/// State for the two-step safe termination confirmation and feedback in the Inspector.
#[derive(Debug, Default, Clone)]
pub struct InspectorState {
    /// App ID awaiting second-click confirmation to terminate.
    pub pending_terminate_app: Option<String>,
    /// Optional status feedback message from the last action attempt (`(message, is_ok)`).
    pub last_action_status: Option<(String, bool)>,
}

/// Actions emitted by the Inspector drawer.
#[derive(Debug, Default, Clone)]
pub struct InspectorOutput {
    /// App ID whose Watchlist pin state should be toggled.
    pub toggle_pin: Option<String>,
    /// Confirmed App ID to terminate.
    pub terminate_app: Option<String>,
    /// Whether the user clicked the close (`×`) button on the drawer.
    pub close_drawer: bool,
}

/// Draws the Selected App/Process Inspector drawer.
#[allow(clippy::too_many_arguments)]
pub fn draw_inspector(
    ui: &mut Ui,
    palette: &ThemePalette,
    state: &mut InspectorState,
    group: Option<&AppGroup>,
    history: &TelemetryHistory,
    watchlist: &Watchlist,
    allow_protected_override: bool,
) -> InspectorOutput {
    let mut out = InspectorOutput::default();

    egui::Frame::NONE
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            let Some(app) = group else {
                ui.label(
                    RichText::new("App Inspector")
                        .size(14.0)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Select any application to inspect its details and actions.")
                        .size(12.0)
                        .color(palette.text_muted),
                );
                return;
            };

            if state.pending_terminate_app.as_deref() != Some(app.id.as_str()) {
                state.pending_terminate_app = None;
            }

            let kb_info = lookup_process_info(&app.id);
            let friendly_name = kb_info.map_or(app.display_name.as_str(), |kb| kb.friendly_name);

            // Header: Friendly Name + Close button + Pin toggle
            ui.horizontal(|ui| {
                let name_w = (ui.available_width() - 105.0).max(100.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(name_w, 24.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(friendly_name)
                                    .size(15.0)
                                    .strong()
                                    .color(palette.text_primary),
                            )
                            .truncate(),
                        );
                    },
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("×").size(14.0).color(palette.text_secondary),
                            )
                            .frame(false),
                        )
                        .on_hover_text("Close Inspector")
                        .clicked()
                    {
                        out.close_drawer = true;
                    }

                    let is_pinned = watchlist.contains(&app.id);
                    let pin_label = if is_pinned { "★ Pinned" } else { "☆ Pin" };
                    let btn = egui::Button::new(RichText::new(pin_label).size(11.0).color(
                        if is_pinned {
                            palette.elevated
                        } else {
                            palette.text_secondary
                        },
                    ))
                    .fill(palette.bg_elevated)
                    .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                    .corner_radius(CornerRadius::same(6));
                    if ui.add(btn).clicked() {
                        out.toggle_pin = Some(app.id.clone());
                    }
                });
            });

            ui.add_space(4.0);

            // Category + Safety Advice badges
            ui.horizontal_wrapped(|ui| {
                let cat_col = category_color(app.category);
                egui::Frame::NONE
                    .fill(cat_col.gamma_multiply(0.18))
                    .stroke(Stroke::new(1.0_f32, cat_col))
                    .corner_radius(CornerRadius::same(255))
                    .inner_margin(egui::Margin::symmetric(8, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(app.category.label())
                                .size(10.5)
                                .color(cat_col),
                        );
                    });

                if let Some(kb) = kb_info {
                    let s_col = match kb.safety {
                        SafetyAdvice::SafeToClose => palette.healthy,
                        SafetyAdvice::CautionClose => palette.elevated,
                        SafetyAdvice::SystemCritical => palette.critical,
                    };
                    egui::Frame::NONE
                        .fill(s_col.gamma_multiply(0.18))
                        .stroke(Stroke::new(1.0_f32, s_col))
                        .corner_radius(CornerRadius::same(255))
                        .inner_margin(egui::Margin::symmetric(8, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(kb.safety.label()).size(10.5).color(s_col));
                        });
                }
            });

            // Plain-English description
            if let Some(kb) = kb_info {
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(kb.description)
                            .size(12.0)
                            .color(palette.text_secondary),
                    )
                    .wrap(),
                );
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            // Key telemetry metrics
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("CPU {:.1}%", app.total_cpu_pct))
                        .monospace()
                        .size(12.0)
                        .color(palette.accent_primary),
                );
                ui.separator();
                ui.label(
                    RichText::new(format!("RAM {}", format_bytes(app.total_memory_bytes)))
                        .monospace()
                        .size(12.0)
                        .color(palette.text_primary),
                );
                ui.separator();
                ui.label(
                    RichText::new(format!("Disk {}", format_bps(app.total_disk_bps)))
                        .monospace()
                        .size(12.0)
                        .color(palette.text_secondary),
                );
            });

            ui.add_space(4.0);

            // PIDs list
            let pid_preview: Vec<String> =
                app.pids.iter().take(6).map(ToString::to_string).collect();
            let extra = app.pids.len().saturating_sub(6);
            let pid_line = if extra > 0 {
                format!("PIDs: {} (+{extra} more)", pid_preview.join(", "))
            } else {
                format!("PIDs: {}", pid_preview.join(", "))
            };
            ui.label(
                RichText::new(pid_line)
                    .monospace()
                    .size(11.0)
                    .color(palette.text_muted),
            );

            // Executable Path + Open File Location / Copy Path
            let exe_path = app
                .processes
                .iter()
                .find_map(|p| p.exe_path.as_deref())
                .filter(|p| !p.trim().is_empty());

            if let Some(path) = exe_path {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Executable Path")
                        .size(11.0)
                        .strong()
                        .color(palette.text_secondary),
                );
                ui.add(
                    egui::Label::new(
                        RichText::new(path)
                            .monospace()
                            .size(10.5)
                            .color(palette.text_muted),
                    )
                    .wrap(),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Open File Location")
                                    .size(11.0)
                                    .color(palette.text_primary),
                            )
                            .fill(palette.bg_elevated)
                            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        match open_file_location(path) {
                            Ok(()) => {
                                state.last_action_status =
                                    Some(("Opened folder in File Explorer.".to_string(), true));
                            }
                            Err(err) => {
                                state.last_action_status = Some((err.to_string(), false));
                            }
                        }
                    }

                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Copy Path")
                                    .size(11.0)
                                    .color(palette.text_secondary),
                            )
                            .fill(palette.bg_elevated)
                            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                            .corner_radius(CornerRadius::same(6)),
                        )
                        .clicked()
                    {
                        ui.ctx().copy_text(path.to_string());
                        state.last_action_status =
                            Some(("Copied executable path to clipboard.".to_string(), true));
                    }
                });
            }

            ui.add_space(8.0);

            // 30s CPU sparkline
            ui.label(
                RichText::new("30s CPU Activity")
                    .size(11.0)
                    .color(palette.text_muted),
            );
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 44.0), Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, CornerRadius::same(6), palette.bg_elevated);
            let samples: Vec<f32> = history.app_cpu.get(&app.id).map_or_default(|buf| {
                let all: Vec<f32> = buf.iter().copied().collect();
                let start = all.len().saturating_sub(30);
                all[start..].to_vec()
            });
            draw_sparkline(
                &painter,
                rect.shrink(4.0),
                &samples,
                100.0,
                palette.accent_primary,
            );

            ui.add_space(10.0);

            // Two-step safe End Task button
            let blocked_by_guard = app.is_protected && !allow_protected_override;
            if blocked_by_guard {
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled(
                        false,
                        egui::Button::new(
                            RichText::new("🛡 End Task (Protected)")
                                .size(12.0)
                                .color(palette.text_muted),
                        )
                        .fill(palette.bg_elevated)
                        .corner_radius(CornerRadius::same(6)),
                    );
                    ui.label(
                        RichText::new("Protected OS process")
                            .size(11.0)
                            .color(palette.healthy),
                    );
                });
            } else if state.pending_terminate_app.as_deref() == Some(app.id.as_str()) {
                ui.horizontal_wrapped(|ui| {
                    let confirm_btn = egui::Button::new(
                        RichText::new(format!(
                            "Confirm End {} ({} PIDs)",
                            friendly_name,
                            app.pids.len()
                        ))
                        .size(12.0)
                        .strong()
                        .color(egui::Color32::WHITE),
                    )
                    .fill(palette.critical)
                    .corner_radius(CornerRadius::same(6));
                    if ui.add(confirm_btn).clicked() {
                        out.terminate_app = Some(app.id.clone());
                        state.pending_terminate_app = None;
                    }

                    if ui.button("Cancel").clicked() {
                        state.pending_terminate_app = None;
                    }
                });
            } else {
                let end_btn =
                    egui::Button::new(RichText::new("End Task").size(12.0).color(palette.critical))
                        .fill(palette.critical.gamma_multiply(0.15))
                        .stroke(Stroke::new(1.0_f32, palette.critical))
                        .corner_radius(CornerRadius::same(6));
                if ui.add(end_btn).clicked() {
                    state.pending_terminate_app = Some(app.id.clone());
                }
            }

            if let Some((msg, is_ok)) = &state.last_action_status {
                ui.add_space(6.0);
                let col = if *is_ok {
                    palette.healthy
                } else {
                    palette.critical
                };
                ui.add(egui::Label::new(RichText::new(msg).size(11.0).color(col)).wrap());
            }
        });

    out
}
