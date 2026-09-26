//! Optimizer view: Optimization Modes, Background Bloat Scanner, and Quick System Tools.

use std::collections::HashMap;

use egui::{Color32, CornerRadius, RichText, ScrollArea, Stroke, Ui};

use pulsar::actions::{restart_explorer, Watchlist};
use pulsar::diagnostics::{lookup_process_info, BloatCandidate, OptimizationMode};
use pulsar::telemetry::SystemSnapshot;

use super::theme::{format_bytes, ThemePalette};

/// Persistent UI state for the Optimizer view.
#[derive(Debug, Default, Clone)]
pub struct OptimizerViewState {
    /// Tracks user checkbox overrides per `group_id` across snapshot refreshes.
    pub selection_overrides: HashMap<String, bool>,
    /// Status feedback banner (`(message, is_ok)`).
    pub status_message: Option<(String, bool)>,
}

/// Output actions emitted by the Optimizer view.
#[derive(Debug, Default, Clone)]
pub struct OptimizerOutput {
    /// Newly selected [`OptimizationMode`], if changed.
    pub new_mode: Option<OptimizationMode>,
    /// Group IDs confirmed for batch termination (`Close Selected`).
    pub close_selected_groups: Vec<String>,
    /// App ID to inspect when clicked from Watchlist or scanner.
    pub inspect_app: Option<String>,
    /// App ID to unpin from Watchlist.
    pub unpin_app: Option<String>,
}

/// Draws the Optimizer view.
#[allow(clippy::too_many_arguments)]
pub fn draw_optimizer_view(
    ui: &mut Ui,
    palette: &ThemePalette,
    state: &mut OptimizerViewState,
    active_mode: OptimizationMode,
    candidates: &[BloatCandidate],
    snapshot: Option<&SystemSnapshot>,
    watchlist: &Watchlist,
    reclaimed_ram_bytes: u64,
    closed_process_count: u64,
) -> OptimizerOutput {
    let mut out = OptimizerOutput::default();

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 12.0;

        // 1. Optimization Mode Switcher Card
        egui::Frame::NONE
            .fill(palette.bg_surface)
            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Optimization Mode")
                            .size(14.0)
                            .strong()
                            .color(palette.text_primary),
                    );
                    if reclaimed_ram_bytes > 0 {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "Session Freed: {} ({closed_process_count} processes)",
                                    format_bytes(reclaimed_ram_bytes)
                                ))
                                .monospace()
                                .size(11.5)
                                .color(palette.healthy),
                            );
                        });
                    }
                });
                ui.add_space(8.0);

                let gap = 10.0;
                let card_w = ((ui.available_width() - gap * 2.0) / 3.0).max(160.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for &mode in OptimizationMode::all() {
                        let active = mode == active_mode;
                        let fill = if active {
                            palette.accent_primary.gamma_multiply(0.16)
                        } else {
                            palette.bg_elevated
                        };
                        let stroke_col = if active {
                            palette.accent_primary
                        } else {
                            palette.border_subtle
                        };

                        let resp = egui::Frame::NONE
                            .fill(fill)
                            .stroke(Stroke::new(1.0_f32, stroke_col))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(10))
                            .show(ui, |ui| {
                                ui.set_width(card_w - 22.0);
                                ui.set_min_height(56.0);
                                ui.label(RichText::new(mode.label()).size(13.0).strong().color(
                                    if active {
                                        palette.accent_primary
                                    } else {
                                        palette.text_primary
                                    },
                                ));
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(mode.description())
                                            .size(11.0)
                                            .color(palette.text_secondary),
                                    )
                                    .wrap(),
                                );
                            })
                            .response;

                        if resp.interact(egui::Sense::click()).clicked() && !active {
                            out.new_mode = Some(mode);
                            state.selection_overrides.clear();
                        }
                    }
                });
            });

        // 2. Lower Split: Background Bloat Scanner (left 65%) + Quick System Tools & Watchlist (right 35%)
        let avail_w = ui.available_width();
        let gap = 12.0;
        let left_w = ((avail_w - gap) * 0.65).max(320.0);
        let right_w = (avail_w - gap - left_w).max(200.0);

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            // Left: Background Bloat Scanner
            ui.allocate_ui_with_layout(
                egui::vec2(left_w, ui.available_height().max(260.0)),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    draw_scanner_card(ui, palette, state, candidates, &mut out);
                },
            );

            // Right: Quick System Tools + Pinned Watchlist
            ui.allocate_ui_with_layout(
                egui::vec2(right_w, ui.available_height().max(260.0)),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    draw_tools_and_watchlist(ui, palette, state, snapshot, watchlist, &mut out);
                },
            );
        });
    });

    out
}

fn draw_scanner_card(
    ui: &mut Ui,
    palette: &ThemePalette,
    state: &mut OptimizerViewState,
    candidates: &[BloatCandidate],
    out: &mut OptimizerOutput,
) {
    let mut selected_ids: Vec<String> = Vec::new();
    let mut selected_bytes: u64 = 0;

    for c in candidates {
        let is_checked = state
            .selection_overrides
            .get(&c.group_id)
            .copied()
            .unwrap_or(c.selected);
        if is_checked {
            selected_ids.push(c.group_id.clone());
            selected_bytes = selected_bytes.saturating_add(c.memory_bytes);
        }
    }

    egui::Frame::NONE
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Background Bloat Scanner")
                        .size(14.0)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_close = !selected_ids.is_empty();
                    let btn_label = if can_close {
                        format!("Close Selected (Free {})", format_bytes(selected_bytes))
                    } else {
                        "Close Selected".to_string()
                    };
                    let btn =
                        egui::Button::new(RichText::new(btn_label).size(12.0).strong().color(
                            if can_close {
                                Color32::from_rgb(0x06, 0x10, 0x18)
                            } else {
                                palette.text_muted
                            },
                        ))
                        .fill(if can_close {
                            palette.healthy
                        } else {
                            palette.bg_elevated
                        })
                        .corner_radius(CornerRadius::same(255));

                    if ui.add_enabled(can_close, btn).clicked() {
                        out.close_selected_groups.clone_from(&selected_ids);
                    }
                });
            });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            if candidates.is_empty() {
                ui.label(
                    RichText::new(
                        "All clear! No idle or unnecessary background apps found for this mode.",
                    )
                    .size(12.5)
                    .color(palette.healthy),
                );
                return;
            }

            ScrollArea::vertical()
                .id_salt("pulsar_optimizer_candidates_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    for c in candidates {
                        let mut checked = state
                            .selection_overrides
                            .get(&c.group_id)
                            .copied()
                            .unwrap_or(c.selected);
                        let friendly = lookup_process_info(&c.group_id)
                            .map_or(c.display_name.as_str(), |kb| kb.friendly_name);

                        egui::Frame::NONE
                            .fill(palette.bg_elevated.gamma_multiply(0.55))
                            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut checked, "").changed() {
                                        state
                                            .selection_overrides
                                            .insert(c.group_id.clone(), checked);
                                    }

                                    let info_w = (ui.available_width() - 120.0).max(120.0);
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(info_w, 34.0),
                                        egui::Layout::top_down(egui::Align::LEFT),
                                        |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(friendly)
                                                        .size(12.5)
                                                        .strong()
                                                        .color(palette.text_primary),
                                                )
                                                .truncate(),
                                            );
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&c.reason)
                                                        .size(11.0)
                                                        .color(palette.text_muted),
                                                )
                                                .truncate(),
                                            );
                                        },
                                    );

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format_bytes(c.memory_bytes))
                                                    .monospace()
                                                    .size(12.0)
                                                    .strong()
                                                    .color(palette.accent_primary),
                                            );
                                        },
                                    );
                                });
                            });
                    }
                });
        });
}

fn draw_tools_and_watchlist(
    ui: &mut Ui,
    palette: &ThemePalette,
    state: &mut OptimizerViewState,
    snapshot: Option<&SystemSnapshot>,
    watchlist: &Watchlist,
    out: &mut OptimizerOutput,
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 12.0;

        // Quick System Tools card
        egui::Frame::NONE
            .fill(palette.bg_surface)
            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Quick System Tools")
                        .size(14.0)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(
                            "Recover a frozen taskbar, Start menu, or desktop shell without rebooting.",
                        )
                        .size(11.5)
                        .color(palette.text_secondary),
                    )
                    .wrap(),
                );
                ui.add_space(8.0);

                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Restart Windows Explorer")
                                .size(12.0)
                                .color(palette.text_primary),
                        )
                        .fill(palette.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, palette.accent_primary.gamma_multiply(0.6)))
                        .corner_radius(CornerRadius::same(6)),
                    )
                    .clicked()
                {
                    match restart_explorer() {
                        Ok(()) => {
                            state.status_message = Some((
                                "Windows Explorer restarted successfully.".to_string(),
                                true,
                            ));
                        }
                        Err(err) => {
                            state.status_message = Some((err.to_string(), false));
                        }
                    }
                }

                if let Some((msg, is_ok)) = &state.status_message {
                    ui.add_space(6.0);
                    let col = if *is_ok {
                        palette.healthy
                    } else {
                        palette.critical
                    };
                    ui.add(egui::Label::new(RichText::new(msg).size(11.0).color(col)).wrap());
                }
            });

        // Pinned Watchlist quick view
        egui::Frame::NONE
            .fill(palette.bg_surface)
            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Pinned Watchlist")
                        .size(14.0)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(6.0);

                if watchlist.is_empty() {
                    ui.add(
                        egui::Label::new(
                            RichText::new(
                                "No pinned apps yet. Click ☆ in Processes or Inspector to pin.",
                            )
                            .size(11.5)
                            .color(palette.text_muted),
                        )
                        .wrap(),
                    );
                    return;
                }

                for app_id in watchlist.items() {
                    let group = snapshot.and_then(|s| s.groups.iter().find(|g| g.id == app_id));
                    let name = group.map_or_else(
                        || app_id.clone(),
                        |g| {
                            lookup_process_info(&g.id).map_or_else(
                                || g.display_name.clone(),
                                |kb| kb.friendly_name.to_string(),
                            )
                        },
                    );
                    let metric = group.map_or_else(
                        || "Not running".to_string(),
                        |g| format!("{} · {:.1}%", format_bytes(g.total_memory_bytes), g.total_cpu_pct),
                    );

                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(&name)
                                        .size(12.0)
                                        .color(palette.text_primary),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            out.inspect_app = Some(app_id.clone());
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("×").size(11.0).color(palette.text_muted),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Unpin")
                                .clicked()
                            {
                                out.unpin_app = Some(app_id.clone());
                            }
                            ui.label(
                                RichText::new(metric)
                                    .monospace()
                                    .size(10.5)
                                    .color(palette.text_secondary),
                            );
                        });
                    });
                }
            });
    });
}
