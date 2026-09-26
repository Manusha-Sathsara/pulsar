//! Territory Map (Squarified Treemap) and Pulse Trends (60-sample live sparklines).

use std::collections::HashMap;

use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui};

use pulsar::config::ResourceLens;
use pulsar::telemetry::{AppGroup, RingBuffer, SystemSnapshot};

use super::theme::{format_bytes, ThemePalette, OTHER_SLICE_COLOR, SLICE_PALETTE};

/// History buffer storing 60-sample live telemetry streams for Pulse Trends & Inspector.
#[derive(Debug, Clone)]
pub struct TelemetryHistory {
    /// Total system CPU percentage over the last 60 samples.
    pub total_cpu: RingBuffer<f32>,
    /// Total system RAM percentage over the last 60 samples.
    pub total_ram: RingBuffer<f32>,
    /// Per-app 60-sample CPU history keyed by normalized `AppGroup::id`.
    pub app_cpu: HashMap<String, RingBuffer<f32>>,
    /// Per-app 60-sample RAM (MB) history keyed by normalized `AppGroup::id`.
    pub app_ram_mb: HashMap<String, RingBuffer<f32>>,
}

impl Default for TelemetryHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryHistory {
    /// Creates a new 60-sample [`TelemetryHistory`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            total_cpu: RingBuffer::new(60),
            total_ram: RingBuffer::new(60),
            app_cpu: HashMap::new(),
            app_ram_mb: HashMap::new(),
        }
    }

    /// Records a [`SystemSnapshot`] into the rolling 60-sample buffers.
    pub fn record(&mut self, snapshot: &SystemSnapshot) {
        self.total_cpu
            .push(snapshot.total_cpu_pct.clamp(0.0, 100.0));
        let ram_pct = if snapshot.total_memory_bytes > 0 {
            (snapshot.used_memory_bytes as f32 / snapshot.total_memory_bytes as f32) * 100.0
        } else {
            0.0
        };
        self.total_ram.push(ram_pct.clamp(0.0, 100.0));

        for g in &snapshot.groups {
            self.app_cpu
                .entry(g.id.clone())
                .or_insert_with(|| RingBuffer::new(60))
                .push(g.total_cpu_pct.clamp(0.0, 100.0));
            let mb = g.total_memory_bytes as f32 / (1024.0 * 1024.0);
            self.app_ram_mb
                .entry(g.id.clone())
                .or_insert_with(|| RingBuffer::new(60))
                .push(mb.max(0.0));
        }
    }
}

/// A single laid-out rectangle in the Territory Map.
#[derive(Debug, Clone)]
pub struct TreemapTile {
    /// App group ID (or `"__free__"` / `"__other__"`).
    pub key: String,
    /// Display label.
    pub label: String,
    /// Laid-out screen rectangle.
    pub rect: Rect,
    /// Tile color.
    pub color: Color32,
    /// Normalized share (`0.0..=1.0`).
    pub share: f32,
    /// CPU percentage.
    pub cpu_pct: f32,
    /// Memory bytes.
    pub memory_bytes: u64,
    /// Whether this tile represents free headroom or aggregate `"Other"`.
    pub is_meta: bool,
}

#[derive(Debug, Clone)]
struct TreemapItem {
    key: String,
    label: String,
    weight: f32,
    color: Color32,
    cpu_pct: f32,
    memory_bytes: u64,
    is_meta: bool,
}

/// Computes a squarified treemap layout inside `bounds` for the given [`SystemSnapshot`].
#[must_use]
pub fn layout_treemap(
    bounds: Rect,
    snapshot: &SystemSnapshot,
    lens: ResourceLens,
) -> Vec<TreemapTile> {
    if bounds.width() <= 2.0 || bounds.height() <= 2.0 {
        return Vec::new();
    }

    let total_mem = snapshot.total_memory_bytes.max(1) as f32;
    let mut items: Vec<TreemapItem> = snapshot
        .groups
        .iter()
        .enumerate()
        .filter_map(|(idx, g)| {
            let w = group_weight(g, snapshot, total_mem, lens);
            if !w.is_finite() || w <= 0.001 {
                return None;
            }
            Some(TreemapItem {
                key: g.id.clone(),
                label: g.display_name.clone(),
                weight: w,
                color: SLICE_PALETTE[idx % SLICE_PALETTE.len()],
                cpu_pct: g.total_cpu_pct,
                memory_bytes: g.total_memory_bytes,
                is_meta: false,
            })
        })
        .collect();

    items.sort_by(|a, b| b.weight.total_cmp(&a.weight));

    // Fold tail beyond top 12 into "Other" for clean visual hierarchy
    if items.len() > 12 {
        let tail = items.split_off(12);
        let tail_w: f32 = tail.iter().map(|i| i.weight).sum();
        let tail_cpu: f32 = tail.iter().map(|i| i.cpu_pct).sum();
        let tail_mem: u64 = tail.iter().map(|i| i.memory_bytes).sum();
        if tail_w > 0.001 {
            items.push(TreemapItem {
                key: "__other__".to_string(),
                label: "Other".to_string(),
                weight: tail_w,
                color: OTHER_SLICE_COLOR,
                cpu_pct: tail_cpu,
                memory_bytes: tail_mem,
                is_meta: true,
            });
        }
    }

    let used_weight: f32 = items.iter().map(|i| i.weight).sum();
    let free_weight = (100.0 - used_weight).max(0.0);
    let free_mem = snapshot
        .total_memory_bytes
        .saturating_sub(snapshot.used_memory_bytes);
    if free_weight > 1.0 || items.is_empty() {
        items.push(TreemapItem {
            key: "__free__".to_string(),
            label: "Free Headroom".to_string(),
            weight: free_weight.max(1.0),
            color: Color32::from_rgb(0x1E, 0x29, 0x3B),
            cpu_pct: (100.0 - snapshot.total_cpu_pct).max(0.0),
            memory_bytes: free_mem,
            is_meta: true,
        });
    }

    let total_weight: f32 = items.iter().map(|i| i.weight).sum::<f32>().max(0.001);
    squarify(&items, bounds, total_weight)
}

fn group_weight(g: &AppGroup, snap: &SystemSnapshot, total_mem: f32, lens: ResourceLens) -> f32 {
    match lens {
        ResourceLens::Combined | ResourceLens::Network => g.combined_impact_pct,
        ResourceLens::Cpu => g.total_cpu_pct,
        ResourceLens::Memory => (g.total_memory_bytes as f32 / total_mem) * 100.0,
        ResourceLens::Disk => {
            let total_bps = snap
                .groups
                .iter()
                .map(|x| x.total_disk_bps)
                .sum::<u64>()
                .max(10 * 1024 * 1024) as f32;
            (g.total_disk_bps as f32 / total_bps) * 100.0
        }
    }
}

fn squarify(items: &[TreemapItem], bounds: Rect, total_weight: f32) -> Vec<TreemapTile> {
    let mut tiles = Vec::with_capacity(items.len());
    let mut remaining_rect = bounds;
    let mut idx = 0;

    while idx < items.len() {
        let rem_area = (remaining_rect.width() * remaining_rect.height()).max(1.0);
        let rem_weight: f32 = items[idx..]
            .iter()
            .map(|i| i.weight)
            .sum::<f32>()
            .max(0.001);
        let short_side = remaining_rect.width().min(remaining_rect.height()).max(1.0);

        let mut row_end = idx + 1;
        let mut best_worst = worst_aspect(&items[idx..row_end], short_side, rem_area, rem_weight);

        while row_end < items.len() {
            let candidate_worst =
                worst_aspect(&items[idx..=row_end], short_side, rem_area, rem_weight);
            if candidate_worst <= best_worst {
                best_worst = candidate_worst;
                row_end += 1;
            } else {
                break;
            }
        }

        let row = &items[idx..row_end];
        let row_weight: f32 = row.iter().map(|i| i.weight).sum::<f32>().max(0.001);
        let row_frac = (row_weight / rem_weight).clamp(0.0, 1.0);
        let horizontal_split = remaining_rect.width() >= remaining_rect.height();

        if horizontal_split {
            let row_w = remaining_rect.width() * row_frac;
            let mut y = remaining_rect.top();
            for item in row {
                let h = remaining_rect.height() * (item.weight / row_weight);
                let rect =
                    Rect::from_min_size(Pos2::new(remaining_rect.left(), y), egui::vec2(row_w, h));
                tiles.push(TreemapTile {
                    key: item.key.clone(),
                    label: item.label.clone(),
                    rect,
                    color: item.color,
                    share: item.weight / total_weight,
                    cpu_pct: item.cpu_pct,
                    memory_bytes: item.memory_bytes,
                    is_meta: item.is_meta,
                });
                y += h;
            }
            remaining_rect.min.x += row_w;
        } else {
            let row_h = remaining_rect.height() * row_frac;
            let mut x = remaining_rect.left();
            for item in row {
                let w = remaining_rect.width() * (item.weight / row_weight);
                let rect =
                    Rect::from_min_size(Pos2::new(x, remaining_rect.top()), egui::vec2(w, row_h));
                tiles.push(TreemapTile {
                    key: item.key.clone(),
                    label: item.label.clone(),
                    rect,
                    color: item.color,
                    share: item.weight / total_weight,
                    cpu_pct: item.cpu_pct,
                    memory_bytes: item.memory_bytes,
                    is_meta: item.is_meta,
                });
                x += w;
            }
            remaining_rect.min.y += row_h;
        }

        idx = row_end;
    }

    tiles
}

fn worst_aspect(row: &[TreemapItem], short_side: f32, rem_area: f32, rem_weight: f32) -> f32 {
    let row_weight: f32 = row.iter().map(|i| i.weight).sum::<f32>().max(0.0001);
    let row_area = rem_area * (row_weight / rem_weight);
    let thickness = (row_area / short_side).max(0.001);

    row.iter()
        .map(|item| {
            let item_area = rem_area * (item.weight / rem_weight);
            let len = (item_area / thickness).max(0.001);
            (len / thickness).max(thickness / len)
        })
        .fold(0.0_f32, f32::max)
}

/// Draws the interactive Territory Map (Squarified Treemap) and returns a clicked app ID.
pub fn draw_territory_map(
    ui: &mut Ui,
    palette: &ThemePalette,
    snapshot: Option<&SystemSnapshot>,
    lens: ResourceLens,
    selected_app: Option<&str>,
) -> Option<String> {
    let mut clicked_app = None;
    let avail = ui.available_size();
    let (bounds, response) =
        ui.allocate_exact_size(egui::vec2(avail.x, avail.y.max(220.0)), Sense::click());
    let painter = ui.painter_at(bounds);

    let Some(snap) = snapshot else {
        painter.text(
            bounds.center(),
            Align2::CENTER_CENTER,
            "Waiting for telemetry...",
            FontId::proportional(14.0),
            palette.text_secondary,
        );
        return None;
    };

    let tiles = layout_treemap(bounds.shrink(4.0), snap, lens);
    let hover_pos = response.hover_pos();

    for tile in &tiles {
        let inner = tile.rect.shrink(2.0);
        if inner.width() <= 2.0 || inner.height() <= 2.0 {
            continue;
        }
        let is_hovered = hover_pos.is_some_and(|p| inner.contains(p));
        let is_selected = selected_app == Some(tile.key.as_str());

        let fill = if tile.key == "__free__" {
            palette.bg_elevated
        } else if is_hovered {
            tile.color.gamma_multiply(0.95)
        } else {
            tile.color.gamma_multiply(0.75)
        };

        let stroke = if is_selected || is_hovered {
            Stroke::new(1.5_f32, palette.text_primary)
        } else {
            Stroke::new(1.0_f32, palette.bg_canvas)
        };

        painter.rect_filled(inner, CornerRadius::same(6), fill);
        painter.rect_stroke(
            inner,
            CornerRadius::same(6),
            stroke,
            egui::StrokeKind::Inside,
        );

        if inner.width() > 64.0 && inner.height() > 36.0 {
            let text_col = if tile.key == "__free__" {
                palette.text_muted
            } else {
                Color32::WHITE
            };
            painter.text(
                inner.left_top() + egui::vec2(8.0, 8.0),
                Align2::LEFT_TOP,
                &tile.label,
                FontId::proportional(12.0),
                text_col,
            );
            painter.text(
                inner.left_top() + egui::vec2(8.0, 24.0),
                Align2::LEFT_TOP,
                format!(
                    "{:.1}% · {}",
                    tile.share * 100.0,
                    format_bytes(tile.memory_bytes)
                ),
                FontId::monospace(10.0),
                text_col.gamma_multiply(0.85),
            );
        }

        if is_hovered {
            let tip_id = ui.make_persistent_id("territory_tile_tip");
            egui::show_tooltip_at_pointer(ui.ctx(), ui.layer_id(), tip_id, |ui| {
                ui.label(RichText::new(&tile.label).strong().color(tile.color));
                ui.label(
                    RichText::new(format!(
                        "Share: {:.1}% | CPU: {:.1}% | RAM: {}",
                        tile.share * 100.0,
                        tile.cpu_pct,
                        format_bytes(tile.memory_bytes)
                    ))
                    .monospace()
                    .size(11.0),
                );
            });
            if response.clicked() && !tile.is_meta {
                clicked_app = Some(tile.key.clone());
            }
        }
    }

    clicked_app
}

/// Draws the 60-sample Pulse Trends view (system CPU/RAM + top 5 hogs).
pub fn draw_pulse_trends(
    ui: &mut Ui,
    palette: &ThemePalette,
    history: &TelemetryHistory,
    snapshot: Option<&SystemSnapshot>,
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 10.0;

        // System CPU + RAM dual sparkline card
        egui::Frame::NONE
            .fill(palette.bg_surface)
            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("System Pulse (60 samples)")
                            .size(14.0)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let ram_now = history.total_ram.latest().copied().unwrap_or(0.0);
                        let cpu_now = history.total_cpu.latest().copied().unwrap_or(0.0);
                        ui.label(
                            RichText::new(format!("RAM {ram_now:.1}%"))
                                .monospace()
                                .size(12.0)
                                .color(palette.healthy),
                        );
                        ui.label(
                            RichText::new(format!("CPU {cpu_now:.1}%"))
                                .monospace()
                                .size(12.0)
                                .color(palette.accent_primary),
                        );
                    });
                });

                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(ui.available_width(), 90.0), Sense::hover());
                let painter = ui.painter_at(rect);
                painter.rect_filled(rect, CornerRadius::same(6), palette.bg_elevated);
                let cpu_pts: Vec<f32> = history.total_cpu.iter().copied().collect();
                let ram_pts: Vec<f32> = history.total_ram.iter().copied().collect();
                draw_sparkline(
                    &painter,
                    rect.shrink(6.0),
                    &cpu_pts,
                    100.0,
                    palette.accent_primary,
                );
                draw_sparkline(&painter, rect.shrink(6.0), &ram_pts, 100.0, palette.healthy);
            });

        // Top 5 hogs sparklines
        ui.label(
            RichText::new("Top 5 Resource Consumers (CPU %)")
                .size(13.0)
                .strong()
                .color(palette.text_secondary),
        );

        if let Some(snap) = snapshot {
            for (idx, group) in snap.groups.iter().take(5).enumerate() {
                let color = SLICE_PALETTE[idx % SLICE_PALETTE.len()];
                egui::Frame::NONE
                    .fill(palette.bg_surface)
                    .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&group.display_name).size(12.0).color(color));
                            ui.label(
                                RichText::new(format!(
                                    "{:.1}% CPU · {}",
                                    group.total_cpu_pct,
                                    format_bytes(group.total_memory_bytes)
                                ))
                                .monospace()
                                .size(11.0)
                                .color(palette.text_secondary),
                            );
                            let avail_w = ui.available_width().max(60.0);
                            let (rect, _) =
                                ui.allocate_exact_size(egui::vec2(avail_w, 28.0), Sense::hover());
                            let painter = ui.painter_at(rect);
                            let pts: Vec<f32> = history
                                .app_cpu
                                .get(&group.id)
                                .map_or_default(|b| b.iter().copied().collect());
                            draw_sparkline(&painter, rect.shrink(2.0), &pts, 100.0, color);
                        });
                    });
            }
        }
    });
}

/// Reusable sparkline renderer inside `rect` with `max_val` Y-axis scaling.
pub fn draw_sparkline(
    painter: &egui::Painter,
    rect: Rect,
    samples: &[f32],
    max_val: f32,
    color: Color32,
) {
    if samples.len() < 2 || rect.width() <= 2.0 || rect.height() <= 2.0 {
        return;
    }
    let max_y = max_val.max(1.0);
    let n = samples.len();
    let points: Vec<Pos2> = samples
        .iter()
        .enumerate()
        .map(|(i, &val)| {
            let x = rect.left() + (i as f32 / (n - 1) as f32) * rect.width();
            let norm = (val / max_y).clamp(0.0, 1.0);
            let y = rect.bottom() - norm * rect.height();
            Pos2::new(x, y)
        })
        .collect();

    painter.add(Shape::line(points, Stroke::new(1.75_f32, color)));
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use pulsar::telemetry::AppCategory;

    use super::*;

    #[test]
    fn treemap_handles_empty_and_populated_snapshots() {
        let bounds = Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 300.0));
        let snap = SystemSnapshot {
            timestamp: Utc::now(),
            total_cpu_pct: 40.0,
            total_memory_bytes: 16 * 1024 * 1024 * 1024,
            used_memory_bytes: 8 * 1024 * 1024 * 1024,
            total_swap_bytes: 0,
            used_swap_bytes: 0,
            cpu_cores: 8,
            host_name: "host".to_string(),
            os_version: "Windows".to_string(),
            groups: vec![AppGroup {
                id: "rust".to_string(),
                display_name: "Rust".to_string(),
                category: AppCategory::DevTools,
                total_cpu_pct: 40.0,
                total_memory_bytes: 4 * 1024 * 1024 * 1024,
                total_disk_bps: 0,
                combined_impact_pct: 40.0,
                pids: vec![123],
                processes: Vec::new(),
                is_protected: false,
            }],
            processes: Vec::new(),
        };

        let tiles = layout_treemap(bounds, &snap, ResourceLens::Combined);
        assert!(tiles.iter().any(|t| t.key == "rust"));
        assert!(tiles.iter().any(|t| t.key == "__free__"));
        for tile in &tiles {
            assert!(tile.rect.width().is_finite());
            assert!(tile.rect.height().is_finite());
        }
    }
}
