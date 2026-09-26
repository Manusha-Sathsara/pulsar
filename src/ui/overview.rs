//! IObit-inspired Home Overview dashboard for PULSAR.

use std::f32::consts::{FRAC_PI_2, TAU};

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, RichText, Sense, Stroke, Ui};

use pulsar::config::ResourceLens;
use pulsar::diagnostics::{lookup_process_info, DiagnosticsEngine, OptimizationMode};
use pulsar::telemetry::{AppGroup, SystemSnapshot};

use super::core_chart::{build_orbital_slices, paint_annular_arc, OrbitalGrouping};
use super::theme::{format_bps, format_bytes, status_color, ThemePalette};

/// Output events emitted by the Overview dashboard.
#[derive(Debug, Default, Clone)]
pub struct OverviewOutput {
    /// Navigate to the Optimizer view when "Optimize Now" is clicked.
    pub go_to_optimizer: bool,
    /// Cycle or set the active optimization mode.
    pub new_mode: Option<OptimizationMode>,
    /// App ID selected for inspection (from donut legend or top consumers).
    pub inspect_app: Option<String>,
    /// App ID requested for quick termination from Top Resource Consumers.
    pub end_app: Option<String>,
    /// Switch overview breakdown lens (RAM vs CPU).
    pub new_breakdown_lens: Option<ResourceLens>,
}

/// Draws the Home Overview dashboard.
pub fn draw_overview(
    ui: &mut Ui,
    palette: &ThemePalette,
    snapshot: Option<&SystemSnapshot>,
    diagnostics: &DiagnosticsEngine,
    breakdown_lens: ResourceLens,
) -> OverviewOutput {
    let mut out = OverviewOutput::default();

    egui::ScrollArea::vertical()
        .id_salt("pulsar_overview_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 14.0;

            // 1. Hero Status Card
            draw_hero_card(ui, palette, snapshot, diagnostics, &mut out);

            // 2. 4 Stat Cards Row
            draw_stat_cards_row(ui, palette, snapshot);

            // 3. Lower Split (50% / 50%)
            let avail_w = ui.available_width();
            let gap = 14.0;
            let col_w = ((avail_w - gap) * 0.5).max(260.0);

            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                // Left 50%: Resource Breakdown Donut + Inline Color Legend
                ui.allocate_ui_with_layout(
                    egui::vec2(col_w, 310.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        draw_breakdown_card(ui, palette, snapshot, breakdown_lens, &mut out);
                    },
                );

                // Right 50%: Top Resource Consumers
                ui.allocate_ui_with_layout(
                    egui::vec2(col_w, 310.0),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        draw_top_consumers_card(ui, palette, snapshot, &mut out);
                    },
                );
            });
        });

    out
}

fn draw_hero_card(
    ui: &mut Ui,
    palette: &ThemePalette,
    snapshot: Option<&SystemSnapshot>,
    diagnostics: &DiagnosticsEngine,
    out: &mut OverviewOutput,
) {
    let status = diagnostics.current_status();
    let s_color = status_color(status, palette);
    let score = diagnostics.health_score;

    let cpu_pct = snapshot.map_or(0.0, |s| s.total_cpu_pct.clamp(0.0, 100.0));
    let ram_pct = snapshot.map_or(0.0, |s| {
        if s.total_memory_bytes > 0 {
            (s.used_memory_bytes as f32 / s.total_memory_bytes as f32 * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        }
    });

    let candidate_count = diagnostics.candidates.len();
    let candidate_bytes: u64 = diagnostics.candidates.iter().map(|c| c.memory_bytes).sum();

    egui::Frame::NONE
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 18.0;

                // Left: Crisp Circular System Health & Load Ring
                let ring_size = 112.0;
                let (ring_rect, _) =
                    ui.allocate_exact_size(egui::vec2(ring_size, ring_size), Sense::hover());
                let painter = ui.painter_at(ring_rect);
                let center = ring_rect.center();
                let r_in = 39.0;
                let r_out = 51.0;

                paint_annular_arc(
                    &painter,
                    center,
                    r_in,
                    r_out,
                    -FRAC_PI_2,
                    TAU,
                    palette.bg_elevated,
                    Stroke::NONE,
                );
                let sweep = (f32::from(score) / 100.0).clamp(0.02, 1.0) * TAU;
                paint_annular_arc(
                    &painter,
                    center,
                    r_in,
                    r_out,
                    -FRAC_PI_2,
                    sweep,
                    s_color,
                    Stroke::NONE,
                );

                painter.text(
                    Pos2::new(center.x, center.y - 10.0),
                    Align2::CENTER_CENTER,
                    format!("{score}"),
                    FontId::monospace(26.0),
                    palette.text_primary,
                );
                painter.text(
                    Pos2::new(center.x, center.y + 12.0),
                    Align2::CENTER_CENTER,
                    status.label(),
                    FontId::proportional(11.0),
                    s_color,
                );
                painter.text(
                    Pos2::new(center.x, center.y + 26.0),
                    Align2::CENTER_CENTER,
                    format!("{cpu_pct:.0}% / {ram_pct:.0}%"),
                    FontId::monospace(9.5),
                    palette.text_muted,
                );

                // Center: Plain-English summary + optimization candidate count
                let center_w = (ui.available_width() - 210.0).max(160.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(center_w, ring_size),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("System Health:")
                                    .size(15.0)
                                    .strong()
                                    .color(palette.text_primary),
                            );
                            ui.label(
                                RichText::new(status.label())
                                    .size(15.0)
                                    .strong()
                                    .color(s_color),
                            );
                        });
                        ui.add_space(4.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&diagnostics.status_summary)
                                    .size(13.0)
                                    .color(palette.text_secondary),
                            )
                            .wrap(),
                        );
                        ui.add_space(8.0);
                        let opt_text = if candidate_count > 0 {
                            format!(
                                "{candidate_count} background item(s) can be optimized ({} reclaimable)",
                                format_bytes(candidate_bytes)
                            )
                        } else {
                            "No unnecessary background clutter detected.".to_string()
                        };
                        let opt_color = if candidate_count > 0 {
                            palette.accent_primary
                        } else {
                            palette.healthy
                        };
                        ui.label(RichText::new(opt_text).size(12.0).color(opt_color));
                    },
                );

                // Right: Prominent "Optimize Now" button + Mode Pill
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        let opt_btn = egui::Button::new(
                            RichText::new("Optimize Now")
                                .size(14.0)
                                .strong()
                                .color(Color32::from_rgb(0x06, 0x10, 0x18)),
                        )
                        .fill(palette.healthy)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(255))
                        .min_size(egui::vec2(168.0, 40.0));
                        if ui.add(opt_btn).clicked() {
                            out.go_to_optimizer = true;
                        }

                        // Mode Pill (click to cycle)
                        let mode_btn = egui::Button::new(
                            RichText::new(format!("Mode: {}", diagnostics.active_mode.label()))
                                .size(11.5)
                                .color(palette.accent_primary),
                        )
                        .fill(palette.accent_primary.gamma_multiply(0.14))
                        .stroke(Stroke::new(
                            1.0_f32,
                            palette.accent_primary.gamma_multiply(0.55),
                        ))
                        .corner_radius(CornerRadius::same(255))
                        .min_size(egui::vec2(168.0, 26.0));
                        if ui
                            .add(mode_btn)
                            .on_hover_text("Click to switch Optimization Mode")
                            .clicked()
                        {
                            let next = match diagnostics.active_mode {
                                OptimizationMode::Balanced => OptimizationMode::WorkFocus,
                                OptimizationMode::WorkFocus => OptimizationMode::GameBoost,
                                OptimizationMode::GameBoost => OptimizationMode::Balanced,
                            };
                            out.new_mode = Some(next);
                        }
                    });
                });
            });
        });
}

fn draw_stat_cards_row(ui: &mut Ui, palette: &ThemePalette, snapshot: Option<&SystemSnapshot>) {
    let gap = 12.0;
    let card_w = ((ui.available_width() - gap * 3.0) / 4.0).max(120.0);

    let cpu_pct = snapshot.map_or(0.0, |s| s.total_cpu_pct.clamp(0.0, 100.0));
    let cores = snapshot.map_or(0, |s| s.cpu_cores);

    let (used_mem, total_mem, ram_pct) = snapshot.map_or((0, 0, 0.0), |s| {
        let pct = if s.total_memory_bytes > 0 {
            (s.used_memory_bytes as f32 / s.total_memory_bytes as f32 * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        (s.used_memory_bytes, s.total_memory_bytes, pct)
    });

    let disk_bps: u64 = snapshot.map_or(0, |s| s.groups.iter().map(|g| g.total_disk_bps).sum());
    let disk_frac = (disk_bps as f32 / (100.0 * 1024.0 * 1024.0)).clamp(0.0, 1.0);

    let app_count = snapshot.map_or(0, |s| s.groups.len());
    let proc_count = snapshot.map_or(0, |s| s.processes.len());
    let apps_frac = (app_count as f32 / 80.0).clamp(0.0, 1.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;

        draw_stat_card(
            ui,
            palette,
            card_w,
            "CPU Usage",
            &format!("{cpu_pct:.1}%"),
            cpu_pct / 100.0,
            if cpu_pct >= 80.0 {
                palette.critical
            } else if cpu_pct >= 55.0 {
                palette.elevated
            } else {
                palette.accent_primary
            },
            &format!("{cores} logical cores active"),
        );

        draw_stat_card(
            ui,
            palette,
            card_w,
            "Memory (RAM)",
            &format!("{ram_pct:.1}%"),
            ram_pct / 100.0,
            if ram_pct >= 85.0 {
                palette.critical
            } else if ram_pct >= 70.0 {
                palette.elevated
            } else {
                palette.healthy
            },
            &format!(
                "{} of {} used",
                format_bytes(used_mem),
                format_bytes(total_mem)
            ),
        );

        draw_stat_card(
            ui,
            palette,
            card_w,
            "Disk I/O",
            &format_bps(disk_bps),
            disk_frac,
            palette.moderate,
            "Combined read & write speed",
        );

        draw_stat_card(
            ui,
            palette,
            card_w,
            "Running Apps",
            &format!("{app_count}"),
            apps_frac,
            palette.accent_primary,
            &format!("{proc_count} background processes"),
        );
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_stat_card(
    ui: &mut Ui,
    palette: &ThemePalette,
    width: f32,
    title: &str,
    value: &str,
    progress: f32,
    bar_color: Color32,
    subtitle: &str,
) {
    egui::Frame::NONE
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(width - 24.0);
            ui.label(
                RichText::new(title)
                    .size(12.0)
                    .color(palette.text_secondary),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(value)
                    .size(22.0)
                    .monospace()
                    .strong()
                    .color(palette.text_primary),
            );
            ui.add_space(6.0);

            // Progress bar
            let (bar_rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 5.0), Sense::hover());
            let painter = ui.painter_at(bar_rect);
            painter.rect_filled(bar_rect, CornerRadius::same(3), palette.bg_elevated);
            let fill_w = (bar_rect.width() * progress.clamp(0.0, 1.0)).max(2.0);
            let fill_rect =
                egui::Rect::from_min_size(bar_rect.min, egui::vec2(fill_w, bar_rect.height()));
            painter.rect_filled(fill_rect, CornerRadius::same(3), bar_color);

            ui.add_space(6.0);
            ui.add(
                egui::Label::new(RichText::new(subtitle).size(11.0).color(palette.text_muted))
                    .truncate(),
            );
        });
}

fn draw_breakdown_card(
    ui: &mut Ui,
    palette: &ThemePalette,
    snapshot: Option<&SystemSnapshot>,
    breakdown_lens: ResourceLens,
    out: &mut OverviewOutput,
) {
    let active_lens = match breakdown_lens {
        ResourceLens::Cpu => ResourceLens::Cpu,
        _ => ResourceLens::Memory,
    };

    egui::Frame::NONE
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(280.0);

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("Resource Breakdown")
                        .size(14.0)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    for (lens, lbl) in [(ResourceLens::Cpu, "CPU"), (ResourceLens::Memory, "RAM")] {
                        let active = active_lens == lens;
                        let btn =
                            egui::Button::new(RichText::new(lbl).size(11.0).color(if active {
                                palette.text_primary
                            } else {
                                palette.text_secondary
                            }))
                            .fill(if active {
                                palette.accent_primary.gamma_multiply(0.22)
                            } else {
                                palette.bg_elevated
                            })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active {
                                    palette.accent_primary
                                } else {
                                    palette.border_subtle
                                },
                            ))
                            .corner_radius(CornerRadius::same(6));
                        if ui.add(btn).clicked() && !active {
                            out.new_breakdown_lens = Some(lens);
                        }
                    }
                });
            });

            ui.add_space(10.0);

            let Some(snap) = snapshot else {
                ui.label(
                    RichText::new("Waiting for telemetry...")
                        .size(12.0)
                        .color(palette.text_muted),
                );
                return;
            };

            let (slices, occupied, _) =
                build_orbital_slices(snap, active_lens, OrbitalGrouping::Apps, None);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;

                // Compact Donut on the left
                let donut_side = 156.0;
                let (donut_rect, _) =
                    ui.allocate_exact_size(egui::vec2(donut_side, donut_side), Sense::hover());
                let painter = ui.painter_at(donut_rect);
                let center = donut_rect.center();
                let r_in = 42.0;
                let r_out = 72.0;

                paint_annular_arc(
                    &painter,
                    center,
                    r_in,
                    r_out,
                    -FRAC_PI_2,
                    TAU,
                    palette.bg_elevated,
                    Stroke::NONE,
                );

                let mut cursor = 0.0_f32;
                for slice in &slices {
                    let sweep = (slice.share * TAU).clamp(0.0, TAU);
                    if sweep > 0.002 {
                        paint_annular_arc(
                            &painter,
                            center,
                            r_in,
                            r_out,
                            cursor - FRAC_PI_2,
                            sweep,
                            slice.color,
                            Stroke::new(1.0_f32, palette.bg_surface),
                        );
                        cursor += sweep;
                    }
                }

                painter.text(
                    Pos2::new(center.x, center.y - 6.0),
                    Align2::CENTER_CENTER,
                    format!("{:.0}%", occupied * 100.0),
                    FontId::monospace(20.0),
                    palette.text_primary,
                );
                painter.text(
                    Pos2::new(center.x, center.y + 12.0),
                    Align2::CENTER_CENTER,
                    active_lens.label(),
                    FontId::proportional(11.0),
                    palette.text_muted,
                );

                // Clean Inline Color Legend on the right (top 6 + Other + Free)
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    let mut shown = 0usize;
                    for slice in &slices {
                        if slice.key == "__other__" {
                            continue;
                        }
                        if shown >= 6 {
                            break;
                        }
                        shown += 1;
                        if draw_legend_row(
                            ui,
                            palette,
                            slice.color,
                            &slice.label,
                            slice.share * 100.0,
                            Some(slice.memory_bytes),
                            !slice.is_aggregate,
                        ) {
                            out.inspect_app = Some(slice.key.clone());
                        }
                    }

                    if let Some(other) = slices.iter().find(|s| s.key == "__other__") {
                        let _ = draw_legend_row(
                            ui,
                            palette,
                            other.color,
                            "Other",
                            other.share * 100.0,
                            Some(other.memory_bytes),
                            false,
                        );
                    }

                    let free_pct = ((1.0 - occupied).max(0.0)) * 100.0;
                    if free_pct > 0.5 {
                        let _ = draw_legend_row(
                            ui,
                            palette,
                            palette.text_muted,
                            "Free",
                            free_pct,
                            None,
                            false,
                        );
                    }
                });
            });
        });
}

fn draw_legend_row(
    ui: &mut Ui,
    palette: &ThemePalette,
    color: Color32,
    label: &str,
    pct: f32,
    bytes: Option<u64>,
    clickable: bool,
) -> bool {
    let mut clicked = false;
    let row_w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(row_w, 20.0),
        if clickable {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let painter = ui.painter_at(rect);
    if clickable && resp.hovered() {
        painter.rect_filled(rect, CornerRadius::same(4), palette.bg_elevated);
    }

    painter.circle_filled(Pos2::new(rect.left() + 6.0, rect.center().y), 4.0, color);
    let metric = match bytes {
        Some(b) => format!("{pct:.0}% · {}", format_bytes(b)),
        None => format!("{pct:.0}%"),
    };
    painter.text(
        Pos2::new(rect.right() - 4.0, rect.center().y),
        Align2::RIGHT_CENTER,
        &metric,
        FontId::monospace(10.5),
        palette.text_secondary,
    );

    // Clip app name so it never collides with metric text
    let name_rect = egui::Rect::from_min_max(
        Pos2::new(rect.left() + 16.0, rect.top()),
        Pos2::new(
            (rect.right() - 102.0).max(rect.left() + 30.0),
            rect.bottom(),
        ),
    );
    ui.painter_at(name_rect).text(
        Pos2::new(name_rect.left(), name_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        palette.text_primary,
    );

    if clickable && resp.clicked() {
        clicked = true;
    }
    clicked
}

fn draw_top_consumers_card(
    ui: &mut Ui,
    palette: &ThemePalette,
    snapshot: Option<&SystemSnapshot>,
    out: &mut OverviewOutput,
) {
    egui::Frame::NONE
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height(280.0);

            ui.label(
                RichText::new("Top Resource Consumers")
                    .size(14.0)
                    .strong()
                    .color(palette.text_primary),
            );
            ui.add_space(8.0);

            let Some(snap) = snapshot else {
                ui.label(
                    RichText::new("Waiting for telemetry...")
                        .size(12.0)
                        .color(palette.text_muted),
                );
                return;
            };

            let mut sorted: Vec<&AppGroup> = snap.groups.iter().collect();
            sorted.sort_by(|a, b| {
                b.total_memory_bytes
                    .cmp(&a.total_memory_bytes)
                    .then_with(|| b.total_cpu_pct.total_cmp(&a.total_cpu_pct))
            });

            let total_mem = snap.total_memory_bytes.max(1) as f32;
            ui.spacing_mut().item_spacing.y = 6.0;

            for group in sorted.into_iter().take(5) {
                let friendly = lookup_process_info(&group.id)
                    .map_or(group.display_name.as_str(), |kb| kb.friendly_name);
                let ram_frac = (group.total_memory_bytes as f32 / total_mem).clamp(0.0, 1.0);

                egui::Frame::NONE
                    .fill(palette.bg_elevated.gamma_multiply(0.55))
                    .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            // Left: Friendly Name (truncated cleanly)
                            let name_w = (ui.available_width() - 220.0).max(80.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(name_w, 22.0),
                                egui::Layout::left_to_right(egui::Align::Center),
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
                                },
                            );

                            // Right: Inspect / End + CPU & RAM metrics
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if !group.is_protected
                                        && ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new("End")
                                                        .size(11.0)
                                                        .color(palette.critical),
                                                )
                                                .fill(palette.critical.gamma_multiply(0.14))
                                                .stroke(Stroke::new(
                                                    1.0_f32,
                                                    palette.critical.gamma_multiply(0.5),
                                                ))
                                                .corner_radius(CornerRadius::same(4)),
                                            )
                                            .clicked()
                                    {
                                        out.end_app = Some(group.id.clone());
                                    }

                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Inspect")
                                                    .size(11.0)
                                                    .color(palette.accent_primary),
                                            )
                                            .fill(palette.accent_primary.gamma_multiply(0.14))
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                palette.accent_primary.gamma_multiply(0.5),
                                            ))
                                            .corner_radius(CornerRadius::same(4)),
                                        )
                                        .clicked()
                                    {
                                        out.inspect_app = Some(group.id.clone());
                                    }

                                    ui.label(
                                        RichText::new(format!(
                                            "{} · {:.1}%",
                                            format_bytes(group.total_memory_bytes),
                                            group.total_cpu_pct
                                        ))
                                        .monospace()
                                        .size(11.0)
                                        .color(palette.text_secondary),
                                    );
                                },
                            );
                        });

                        // Subtle inline RAM bar
                        let (bar_rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 3.0),
                            Sense::hover(),
                        );
                        let painter = ui.painter_at(bar_rect);
                        painter.rect_filled(bar_rect, CornerRadius::same(2), palette.bg_canvas);
                        let fw = (bar_rect.width() * ram_frac).max(2.0);
                        painter.rect_filled(
                            egui::Rect::from_min_size(bar_rect.min, egui::vec2(fw, 3.0)),
                            CornerRadius::same(2),
                            palette.accent_primary,
                        );
                    });
            }
        });
}
