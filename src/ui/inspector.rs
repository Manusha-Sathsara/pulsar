//! Selected App/Process Inspector with 30s sparkline and two-step safe End Task.

use egui::{CornerRadius, RichText, Sense, Stroke, Ui};

use pulsar::actions::Watchlist;
use pulsar::telemetry::AppGroup;

use super::territory_map::{draw_sparkline, TelemetryHistory};
use super::theme::{category_color, format_bps, format_bytes, ThemePalette};

/// State for the two-step safe termination confirmation in the Inspector.
#[derive(Debug, Default, Clone)]
pub struct InspectorState {
    /// App ID awaiting second-click confirmation to terminate.
    pub pending_terminate_app: Option<String>,
    /// Optional status feedback message from the last termination attempt.
    pub last_action_status: Option<(String, bool)>,
}

/// Actions emitted by the Inspector panel.
#[derive(Debug, Default, Clone)]
pub struct InspectorOutput {
    /// App ID whose Watchlist pin state should be toggled.
    pub toggle_pin: Option<String>,
    /// Confirmed App ID to terminate.
    pub terminate_app: Option<String>,
}

/// Draws the Selected App/Process Inspector panel.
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
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            let Some(app) = group else {
                ui.label(
                    RichText::new("Inspector")
                        .size(14.0)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.label(
                    RichText::new("Select an app from the Orbital Core, Treemap, or Roster.")
                        .size(12.0)
                        .color(palette.text_muted),
                );
                return;
            };

            // Clear stale confirmation if selection changed
            if state.pending_terminate_app.as_deref() != Some(app.id.as_str()) {
                state.pending_terminate_app = None;
            }

            // Header: Name + Category badge + Pin toggle
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&app.display_name)
                        .size(15.0)
                        .strong()
                        .color(palette.text_primary),
                );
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

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let is_pinned = watchlist.contains(&app.id);
                    let pin_label = if is_pinned { "★ Pinned" } else { "☆ Pin" };
                    let btn = egui::Button::new(RichText::new(pin_label).size(11.0).color(
                        if is_pinned {
                            palette.charged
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

            ui.add_space(6.0);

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
                    RichText::new(format!("Disk I/O {}", format_bps(app.total_disk_bps)))
                        .monospace()
                        .size(12.0)
                        .color(palette.text_secondary),
                );
            });

            // PIDs list (truncated nicely)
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

            ui.add_space(6.0);

            // 30s CPU sparkline (last 30 samples)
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

            ui.add_space(8.0);

            // Two-step safe End Task button
            let blocked_by_guard = app.is_protected && !allow_protected_override;
            if blocked_by_guard {
                ui.horizontal(|ui| {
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
                        RichText::new("Protected by ProcessGuard")
                            .size(11.0)
                            .color(palette.zen),
                    );
                });
            } else if state.pending_terminate_app.as_deref() == Some(app.id.as_str()) {
                ui.horizontal(|ui| {
                    let confirm_btn = egui::Button::new(
                        RichText::new(format!(
                            "Confirm End {} ({} PIDs)",
                            app.display_name,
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
                ui.add_space(4.0);
                let col = if *is_ok {
                    palette.zen
                } else {
                    palette.critical
                };
                ui.label(RichText::new(msg).size(11.0).color(col));
            }
        });

    out
}
