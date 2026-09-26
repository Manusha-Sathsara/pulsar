//! Live 60-second Performance charts and Spike & Bottleneck Event Log.

use chrono::Local;
use egui::{CornerRadius, Pos2, RichText, ScrollArea, Sense, Shape, Stroke, Ui};

use pulsar::diagnostics::SpikeLog;
use pulsar::telemetry::SystemSnapshot;

use super::territory_map::{draw_sparkline, TelemetryHistory};
use super::theme::{format_bytes, ThemePalette};

/// Draws the Performance view with 60s CPU & RAM charts and the Spike & Bottleneck Event Log.
pub fn draw_performance(
    ui: &mut Ui,
    palette: &ThemePalette,
    history: &TelemetryHistory,
    snapshot: Option<&SystemSnapshot>,
    spike_log: &mut SpikeLog,
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 12.0;

        // Top row: 60s CPU & RAM charts side-by-side
        let gap = 12.0;
        let card_w = ((ui.available_width() - gap) * 0.5).max(220.0);
        let cpu_now = history.total_cpu.latest().copied().unwrap_or(0.0);
        let ram_now = history.total_ram.latest().copied().unwrap_or(0.0);
        let ram_detail = snapshot.map_or_else(
            || format!("{ram_now:.1}%"),
            |s| {
                format!(
                    "{ram_now:.1}% ({} / {})",
                    format_bytes(s.used_memory_bytes),
                    format_bytes(s.total_memory_bytes)
                )
            },
        );

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;

            let cpu_pts: Vec<f32> = history.total_cpu.iter().copied().collect();
            draw_metric_chart_card(
                ui,
                palette,
                card_w,
                "CPU Utilization (60s)",
                &format!("{cpu_now:.1}%"),
                &cpu_pts,
                palette.accent_primary,
            );

            let ram_pts: Vec<f32> = history.total_ram.iter().copied().collect();
            draw_metric_chart_card(
                ui,
                palette,
                card_w,
                "Memory Usage (60s)",
                &ram_detail,
                &ram_pts,
                palette.healthy,
            );
        });

        // Bottom: Spike & Bottleneck Event Log
        egui::Frame::NONE
            .fill(palette.bg_surface)
            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("Spike & Bottleneck Event Log")
                            .size(14.0)
                            .strong()
                            .color(palette.text_primary),
                    );
                    ui.label(
                        RichText::new(format!("({} events)", spike_log.len()))
                            .size(11.5)
                            .monospace()
                            .color(palette.text_muted),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if !spike_log.is_empty()
                            && ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Clear Log")
                                            .size(11.0)
                                            .color(palette.text_secondary),
                                    )
                                    .fill(palette.bg_elevated)
                                    .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                                    .corner_radius(CornerRadius::same(6)),
                                )
                                .clicked()
                        {
                            spike_log.clear();
                        }
                    });
                });

                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);

                if spike_log.is_empty() {
                    ui.label(
                        RichText::new(
                            "No CPU or RAM spikes recorded yet. Thresholds can be adjusted in Settings.",
                        )
                        .size(12.0)
                        .color(palette.text_muted),
                    );
                    return;
                }

                ScrollArea::vertical()
                    .id_salt("pulsar_spike_log_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 5.0;
                        for event in spike_log.events().iter().rev() {
                            let local_ts = event
                                .timestamp
                                .with_timezone(&Local)
                                .format("%H:%M:%S")
                                .to_string();
                            let metric_col = if event.metric == "CPU" {
                                palette.elevated
                            } else {
                                palette.critical
                            };

                            egui::Frame::NONE
                                .fill(palette.bg_elevated.gamma_multiply(0.55))
                                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                                .corner_radius(CornerRadius::same(6))
                                .inner_margin(egui::Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(local_ts)
                                                .monospace()
                                                .size(11.0)
                                                .color(palette.text_muted),
                                        );

                                        egui::Frame::NONE
                                            .fill(metric_col.gamma_multiply(0.18))
                                            .stroke(Stroke::new(1.0_f32, metric_col))
                                            .corner_radius(CornerRadius::same(255))
                                            .inner_margin(egui::Margin::symmetric(7, 1))
                                            .show(ui, |ui| {
                                                ui.label(
                                                    RichText::new(&event.metric)
                                                        .size(10.0)
                                                        .strong()
                                                        .color(metric_col),
                                                );
                                            });

                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&event.detail)
                                                    .size(12.0)
                                                    .color(palette.text_primary),
                                            )
                                            .wrap(),
                                        );
                                    });
                                });
                        }
                    });
            });
    });
}

fn draw_metric_chart_card(
    ui: &mut Ui,
    palette: &ThemePalette,
    width: f32,
    title: &str,
    readout: &str,
    samples: &[f32],
    color: egui::Color32,
) {
    egui::Frame::NONE
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(width - 28.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(title)
                        .size(13.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(readout)
                            .monospace()
                            .size(12.0)
                            .strong()
                            .color(color),
                    );
                });
            });
            ui.add_space(8.0);

            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 120.0), Sense::hover());
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, CornerRadius::same(6), palette.bg_elevated);

            // Subtle 25% / 50% / 75% horizontal grid lines
            for frac in [0.25_f32, 0.50, 0.75] {
                let y = rect.bottom() - rect.height() * frac;
                painter.line_segment(
                    [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                    Stroke::new(1.0_f32, palette.border_subtle.gamma_multiply(0.45)),
                );
            }

            // Soft area fill beneath the sparkline
            let inner = rect.shrink(6.0);
            if samples.len() >= 2 && inner.width() > 2.0 && inner.height() > 2.0 {
                let n = samples.len();
                let mut mesh = egui::epaint::Mesh::default();
                let fill_col = color.gamma_multiply(0.18);
                for (i, &val) in samples.iter().enumerate() {
                    let x = inner.left() + (i as f32 / (n - 1) as f32) * inner.width();
                    let norm = (val / 100.0).clamp(0.0, 1.0);
                    let y = inner.bottom() - norm * inner.height();
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: Pos2::new(x, y),
                        uv: egui::epaint::WHITE_UV,
                        color: fill_col,
                    });
                    mesh.vertices.push(egui::epaint::Vertex {
                        pos: Pos2::new(x, inner.bottom()),
                        uv: egui::epaint::WHITE_UV,
                        color: egui::Color32::TRANSPARENT,
                    });
                }
                for i in 0..(n - 1) {
                    let base = (i * 2) as u32;
                    mesh.indices.extend_from_slice(&[
                        base,
                        base + 1,
                        base + 2,
                        base + 1,
                        base + 3,
                        base + 2,
                    ]);
                }
                painter.add(Shape::mesh(mesh));
            }

            draw_sparkline(&painter, inner, samples, 100.0, color);
        });
}
