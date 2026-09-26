//! Interactive Pie / Donut Breakdown visualization with 60fps lerping, drill-down, and side legend.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};

use egui::epaint::{Mesh, WHITE_UV};
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke,
    Ui,
};

use pulsar::config::ResourceLens;
use pulsar::diagnostics::{lookup_process_info, SystemStatus};
use pulsar::telemetry::{AppCategory, AppGroup, SystemSnapshot};

use super::theme::{
    category_color, format_bps, format_bytes, status_color, ThemePalette, OTHER_SLICE_COLOR,
    SLICE_PALETTE,
};

/// Grouping mode for the Pie Breakdown ring.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OrbitalGrouping {
    /// Group slices by normalized application (`AppGroup`).
    #[default]
    Apps,
    /// Group slices by semantic [`AppCategory`].
    Categories,
}

/// Persistent animation and interaction state for the Pie Breakdown ring.
#[derive(Debug, Clone, Default)]
pub struct OrbitalCoreState {
    /// Current grouping mode (`Apps` vs `Categories`).
    pub grouping: OrbitalGrouping,
    /// Optional app ID currently drilled into to inspect child processes.
    pub drill_down_app: Option<String>,
    /// Smoothed normalized share (`0.0..=1.0`) per slice key for 60fps lerping.
    animated_shares: HashMap<String, f32>,
    /// Smoothed total occupied fraction (`0.0..=1.0`).
    animated_occupied: f32,
    /// Smoothed health score (`0.0..=100.0`).
    animated_health: f32,
    /// Continuous pulse phase in radians.
    pulse_phase: f32,
}

/// A single computed arc slice in the Pie Breakdown ring.
#[derive(Debug, Clone)]
pub struct OrbitalSlice {
    /// Stable key used for selection and animation interpolation.
    pub key: String,
    /// Human-readable label (friendly name when available).
    pub label: String,
    /// Normalized share of total capacity (`0.0..=1.0`).
    pub share: f32,
    /// Slice fill color.
    pub color: Color32,
    /// CPU percentage for readout.
    pub cpu_pct: f32,
    /// Memory bytes for readout.
    pub memory_bytes: u64,
    /// Disk I/O bytes/sec for readout.
    pub disk_bps: u64,
    /// Number of child processes (or 1 if drilled down).
    pub process_count: usize,
    /// Child process fractions within this slice (for subtle outer indicators).
    pub child_weights: Vec<(u32, String, f32)>,
    /// Whether this slice represents an aggregate (`"Other"`, category, or PID).
    pub is_aggregate: bool,
}

/// Output events from drawing the Pie Breakdown ring.
#[derive(Debug, Default, Clone)]
pub struct OrbitalCoreOutput {
    /// App ID selected via single-click.
    pub selected_app: Option<String>,
}

/// Builds capacity-true slices from a [`SystemSnapshot`] according to the active lens and mode.
///
/// Long-tail slices below `2.5%` (`0.025`) are folded into `"Other"`.
/// Returns `(slices, occupied_fraction, occupied_readout)`.
#[must_use]
pub fn build_orbital_slices(
    snapshot: &SystemSnapshot,
    lens: ResourceLens,
    grouping: OrbitalGrouping,
    drill_down_app: Option<&str>,
) -> (Vec<OrbitalSlice>, f32, String) {
    if let Some(app_id) = drill_down_app {
        if let Some(group) = snapshot.groups.iter().find(|g| g.id == app_id) {
            return build_drilldown_slices(group, snapshot.total_memory_bytes, lens);
        }
    }

    match grouping {
        OrbitalGrouping::Apps => build_app_slices(snapshot, lens),
        OrbitalGrouping::Categories => build_category_slices(snapshot, lens),
    }
}

fn lens_group_share(group: &AppGroup, snapshot: &SystemSnapshot, lens: ResourceLens) -> f32 {
    let total_mem = snapshot.total_memory_bytes.max(1) as f32;
    match lens {
        ResourceLens::Combined | ResourceLens::Network => {
            (group.combined_impact_pct / 100.0).clamp(0.0, 1.0)
        }
        ResourceLens::Cpu => (group.total_cpu_pct / 100.0).clamp(0.0, 1.0),
        ResourceLens::Memory => (group.total_memory_bytes as f32 / total_mem).clamp(0.0, 1.0),
        ResourceLens::Disk => {
            let max_bps = snapshot
                .groups
                .iter()
                .map(|g| g.total_disk_bps)
                .sum::<u64>()
                .max(10 * 1024 * 1024) as f32;
            (group.total_disk_bps as f32 / max_bps).clamp(0.0, 1.0)
        }
    }
}

fn system_occupied_and_readout(snapshot: &SystemSnapshot, lens: ResourceLens) -> (f32, String) {
    let mem_pct = if snapshot.total_memory_bytes > 0 {
        (snapshot.used_memory_bytes as f32 / snapshot.total_memory_bytes as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cpu_frac = (snapshot.total_cpu_pct / 100.0).clamp(0.0, 1.0);

    match lens {
        ResourceLens::Combined => {
            let occ = (0.55 * cpu_frac + 0.45 * mem_pct).clamp(0.0, 1.0);
            (occ, format!("{:.0}% LOAD", occ * 100.0))
        }
        ResourceLens::Cpu => (cpu_frac, format!("{:.1}% CPU", snapshot.total_cpu_pct)),
        ResourceLens::Memory => (
            mem_pct,
            format!(
                "{} / {}",
                format_bytes(snapshot.used_memory_bytes),
                format_bytes(snapshot.total_memory_bytes)
            ),
        ),
        ResourceLens::Disk => {
            let total_bps: u64 = snapshot.groups.iter().map(|g| g.total_disk_bps).sum();
            let occ = (total_bps as f32 / (100.0 * 1024.0 * 1024.0)).clamp(0.0, 1.0);
            (occ, format_bps(total_bps))
        }
        ResourceLens::Network => (cpu_frac, "NET ACTIVITY".to_string()),
    }
}

fn friendly_group_name(group: &AppGroup) -> String {
    lookup_process_info(&group.id).map_or_else(
        || group.display_name.clone(),
        |kb| kb.friendly_name.to_string(),
    )
}

fn build_app_slices(
    snapshot: &SystemSnapshot,
    lens: ResourceLens,
) -> (Vec<OrbitalSlice>, f32, String) {
    const MIN_SLICE_SHARE: f32 = 0.025;

    let (occupied, readout) = system_occupied_and_readout(snapshot, lens);
    let mut raw: Vec<(&AppGroup, f32)> = snapshot
        .groups
        .iter()
        .map(|g| (g, lens_group_share(g, snapshot, lens)))
        .filter(|(_, s)| s.is_finite() && *s > 0.0001)
        .collect();

    raw.sort_by(|a, b| b.1.total_cmp(&a.1));

    let raw_sum: f32 = raw.iter().map(|(_, s)| *s).sum();
    let scale = if raw_sum > occupied && raw_sum > f32::EPSILON {
        occupied / raw_sum
    } else {
        1.0
    };

    let mut slices = Vec::new();
    let mut other_share = 0.0_f32;
    let mut other_cpu = 0.0_f32;
    let mut other_mem = 0_u64;
    let mut other_disk = 0_u64;
    let mut other_procs = 0_usize;

    for (idx, (group, raw_s)) in raw.into_iter().enumerate() {
        let share = raw_s * scale;
        if share < MIN_SLICE_SHARE || slices.len() >= SLICE_PALETTE.len() {
            other_share += share;
            other_cpu += group.total_cpu_pct;
            other_mem = other_mem.saturating_add(group.total_memory_bytes);
            other_disk = other_disk.saturating_add(group.total_disk_bps);
            other_procs += group.pids.len();
            continue;
        }

        let child_sum: f32 = group
            .processes
            .iter()
            .map(|p| p.cpu_pct + (p.memory_bytes as f32 / 1e8))
            .sum::<f32>()
            .max(1.0);
        let mut child_weights: Vec<(u32, String, f32)> = group
            .processes
            .iter()
            .take(5)
            .map(|p| {
                let w = ((p.cpu_pct + (p.memory_bytes as f32 / 1e8)) / child_sum).clamp(0.05, 1.0);
                (p.pid, p.name.clone(), w)
            })
            .collect();
        child_weights.sort_by(|a, b| b.2.total_cmp(&a.2));

        slices.push(OrbitalSlice {
            key: group.id.clone(),
            label: friendly_group_name(group),
            share,
            color: SLICE_PALETTE[idx % SLICE_PALETTE.len()],
            cpu_pct: group.total_cpu_pct,
            memory_bytes: group.total_memory_bytes,
            disk_bps: group.total_disk_bps,
            process_count: group.pids.len(),
            child_weights,
            is_aggregate: false,
        });
    }

    if other_share > 0.001 {
        slices.push(OrbitalSlice {
            key: "__other__".to_string(),
            label: "Other".to_string(),
            share: other_share,
            color: OTHER_SLICE_COLOR,
            cpu_pct: other_cpu,
            memory_bytes: other_mem,
            disk_bps: other_disk,
            process_count: other_procs,
            child_weights: Vec::new(),
            is_aggregate: true,
        });
    }

    (slices, occupied, readout)
}

fn build_category_slices(
    snapshot: &SystemSnapshot,
    lens: ResourceLens,
) -> (Vec<OrbitalSlice>, f32, String) {
    let (occupied, readout) = system_occupied_and_readout(snapshot, lens);
    let mut by_cat: HashMap<AppCategory, (f32, f32, u64, u64, usize)> = HashMap::new();

    for g in &snapshot.groups {
        let s = lens_group_share(g, snapshot, lens);
        if !s.is_finite() || s <= 0.0001 {
            continue;
        }
        let entry = by_cat.entry(g.category).or_insert((0.0, 0.0, 0, 0, 0));
        entry.0 += s;
        entry.1 += g.total_cpu_pct;
        entry.2 = entry.2.saturating_add(g.total_memory_bytes);
        entry.3 = entry.3.saturating_add(g.total_disk_bps);
        entry.4 += g.pids.len();
    }

    let raw_sum: f32 = by_cat.values().map(|v| v.0).sum();
    let scale = if raw_sum > occupied && raw_sum > f32::EPSILON {
        occupied / raw_sum
    } else {
        1.0
    };

    let mut slices: Vec<OrbitalSlice> = by_cat
        .into_iter()
        .map(|(cat, (s, cpu, mem, disk, procs))| OrbitalSlice {
            key: format!("cat:{cat:?}"),
            label: cat.label().to_string(),
            share: s * scale,
            color: category_color(cat),
            cpu_pct: cpu,
            memory_bytes: mem,
            disk_bps: disk,
            process_count: procs,
            child_weights: Vec::new(),
            is_aggregate: true,
        })
        .collect();

    slices.sort_by(|a, b| b.share.total_cmp(&a.share));
    (slices, occupied, readout)
}

fn build_drilldown_slices(
    group: &AppGroup,
    total_mem_bytes: u64,
    lens: ResourceLens,
) -> (Vec<OrbitalSlice>, f32, String) {
    let total_mem = total_mem_bytes.max(1) as f32;
    let mut procs = group.processes.clone();
    procs.sort_by(|a, b| {
        let wa = a.cpu_pct + (a.memory_bytes as f32 / total_mem) * 100.0;
        let wb = b.cpu_pct + (b.memory_bytes as f32 / total_mem) * 100.0;
        wb.total_cmp(&wa)
    });

    let total_weight: f32 = procs
        .iter()
        .map(|p| match lens {
            ResourceLens::Cpu => p.cpu_pct.max(0.1),
            ResourceLens::Memory => (p.memory_bytes as f32).max(1.0),
            ResourceLens::Disk => (p.disk_read_bps + p.disk_write_bps).max(1) as f32,
            _ => (p.cpu_pct + (p.memory_bytes as f32 / total_mem) * 100.0).max(0.1),
        })
        .sum::<f32>()
        .max(1.0);

    let slices: Vec<OrbitalSlice> = procs
        .into_iter()
        .take(10)
        .enumerate()
        .map(|(idx, p)| {
            let w = match lens {
                ResourceLens::Cpu => p.cpu_pct.max(0.1),
                ResourceLens::Memory => (p.memory_bytes as f32).max(1.0),
                ResourceLens::Disk => (p.disk_read_bps + p.disk_write_bps).max(1) as f32,
                _ => (p.cpu_pct + (p.memory_bytes as f32 / total_mem) * 100.0).max(0.1),
            };
            OrbitalSlice {
                key: format!("pid:{}", p.pid),
                label: format!("{} ({})", p.name, p.pid),
                share: (w / total_weight).clamp(0.01, 1.0),
                color: SLICE_PALETTE[idx % SLICE_PALETTE.len()],
                cpu_pct: p.cpu_pct,
                memory_bytes: p.memory_bytes,
                disk_bps: p.disk_read_bps.saturating_add(p.disk_write_bps),
                process_count: 1,
                child_weights: Vec::new(),
                is_aggregate: true,
            }
        })
        .collect();

    let readout = format!("{} · {} PIDs", group.display_name, group.pids.len());
    (slices, 1.0, readout)
}

/// Draws the Pie Breakdown visualization and returns interaction results.
#[allow(clippy::too_many_arguments)]
pub fn draw_orbital_core(
    ui: &mut Ui,
    palette: &ThemePalette,
    state: &mut OrbitalCoreState,
    snapshot: Option<&SystemSnapshot>,
    lens: ResourceLens,
    health_score: u8,
    status: SystemStatus,
    selected_app: Option<&str>,
    show_satellites: bool,
) -> OrbitalCoreOutput {
    let mut output = OrbitalCoreOutput::default();

    // Top bar inside Pie Breakdown canvas: Breadcrumb + Apps|Categories toggle
    ui.horizontal(|ui| {
        if state.drill_down_app.is_some() {
            if ui
                .button(
                    RichText::new("← Back to System")
                        .size(12.0)
                        .color(palette.accent_primary),
                )
                .clicked()
            {
                state.drill_down_app = None;
            }
            ui.separator();
        }

        for (mode, label) in [
            (OrbitalGrouping::Apps, "Apps"),
            (OrbitalGrouping::Categories, "Categories"),
        ] {
            let active = state.grouping == mode && state.drill_down_app.is_none();
            let btn = egui::Button::new(RichText::new(label).size(12.0).color(if active {
                palette.text_primary
            } else {
                palette.text_secondary
            }))
            .fill(if active {
                palette.accent_primary.gamma_multiply(0.22)
            } else {
                palette.bg_surface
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
            if ui.add(btn).clicked() {
                state.grouping = mode;
                state.drill_down_app = None;
            }
        }
    });

    let avail = ui.available_size();
    let side = avail.x.min(avail.y).max(160.0);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(avail.x, side), Sense::click_and_drag());
    let center = rect.center();
    let max_radius = (side * 0.45).max(60.0);

    // Advance 60fps animation state
    let dt = ui.input(|i| i.stable_dt).clamp(0.001, 0.1);
    let lerp_t = (1.0 - (-dt * 10.0).exp()).clamp(0.01, 1.0);
    let cadence = match status {
        SystemStatus::Optimal => 0.8,
        SystemStatus::Moderate => 1.4,
        SystemStatus::Elevated => 2.2,
        SystemStatus::HighLoad => 3.4,
        SystemStatus::Critical => 4.8,
    };
    state.pulse_phase = (state.pulse_phase + dt * cadence) % TAU;
    state.animated_health += (f32::from(health_score) - state.animated_health) * lerp_t;

    let Some(snap) = snapshot else {
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            "Sampling telemetry...",
            FontId::proportional(14.0),
            palette.text_secondary,
        );
        ui.ctx().request_repaint();
        return output;
    };

    let (slices, target_occupied, readout) =
        build_orbital_slices(snap, lens, state.grouping, state.drill_down_app.as_deref());
    state.animated_occupied += (target_occupied - state.animated_occupied) * lerp_t;

    let mut lerped_slices: Vec<(OrbitalSlice, f32)> = slices
        .into_iter()
        .map(|s| {
            let entry = state
                .animated_shares
                .entry(s.key.clone())
                .or_insert(s.share);
            *entry += (s.share - *entry) * lerp_t;
            let val = (*entry).clamp(0.0, 1.0);
            (s, val)
        })
        .collect();

    let lerped_sum: f32 = lerped_slices.iter().map(|(_, s)| *s).sum();
    if lerped_sum > 1.0 {
        for (_, s) in &mut lerped_slices {
            *s /= lerped_sum;
        }
    }

    let painter = ui.painter_at(rect);
    let s_color = status_color(status, palette);

    let r_core = max_radius * 0.38;
    let r_ring_inner = max_radius * 0.41;
    let r_ring_outer = max_radius * 0.78;
    let r_halo = max_radius * 0.88;

    // Free Headroom track behind main ring
    paint_annular_arc(
        &painter,
        center,
        r_ring_inner,
        r_ring_outer,
        -FRAC_PI_2,
        TAU,
        palette.bg_elevated,
        Stroke::new(1.0_f32, palette.border_subtle),
    );

    let hover_pos = response.hover_pos();
    let pointer_polar = hover_pos.and_then(|pos| {
        let dx = pos.x - center.x;
        let dy = pos.y - center.y;
        let dist = (dx * dx + dy * dy).sqrt();
        if dist >= r_ring_inner && dist <= r_ring_outer + 10.0 {
            let mut angle = dy.atan2(dx) + FRAC_PI_2;
            if angle < 0.0 {
                angle += TAU;
            }
            Some(angle)
        } else {
            None
        }
    });

    let mut cursor_angle = 0.0_f32;
    let mut hovered_idx: Option<usize> = None;
    let mut arc_spans: Vec<(f32, f32)> = Vec::with_capacity(lerped_slices.len());

    for (idx, (_, share)) in lerped_slices.iter().enumerate() {
        let sweep = (*share * TAU).clamp(0.0, TAU);
        let start = cursor_angle;
        let end = (cursor_angle + sweep).min(TAU);
        if let Some(pa) = pointer_polar {
            if pa >= start && pa <= end && sweep > 0.001 {
                hovered_idx = Some(idx);
            }
        }
        arc_spans.push((start, end));
        cursor_angle = end;
    }

    // Main Pie Breakdown slices
    for (idx, ((slice, _), &(start, end))) in lerped_slices.iter().zip(&arc_spans).enumerate() {
        let sweep = end - start;
        if sweep <= 0.002 {
            continue;
        }
        let is_hovered = hovered_idx == Some(idx);
        let is_selected = selected_app == Some(slice.key.as_str());

        let fill = if hovered_idx.is_some() && !is_hovered {
            slice.color.gamma_multiply(0.38)
        } else {
            slice.color
        };
        let outer_r = if is_hovered {
            r_ring_outer + 6.0
        } else if is_selected {
            r_ring_outer + 3.0
        } else {
            r_ring_outer
        };
        let stroke = if is_hovered || is_selected {
            Stroke::new(1.5_f32, palette.text_primary)
        } else {
            Stroke::new(1.0_f32, palette.bg_canvas)
        };

        paint_annular_arc(
            &painter,
            center,
            r_ring_inner,
            outer_r,
            start - FRAC_PI_2,
            sweep,
            fill,
            stroke,
        );

        // Subtle outer process dots when enabled
        if show_satellites && !slice.is_aggregate {
            let mid_angle = f32::midpoint(start, end) - FRAC_PI_2;
            let count = slice.child_weights.len();
            for (c_idx, (_, _, weight)) in slice.child_weights.iter().enumerate() {
                let offset = if count > 1 {
                    (c_idx as f32 - (count - 1) as f32 * 0.5) * (sweep / (count as f32 + 1.0))
                } else {
                    0.0
                };
                let orb_angle = mid_angle + offset;
                let orb_r = r_halo - 2.0;
                let orb_pos = Pos2::new(
                    center.x + orb_angle.cos() * orb_r,
                    center.y + orb_angle.sin() * orb_r,
                );
                let dot_r = (2.0 + weight * 3.5).clamp(2.0, 5.0);
                painter.circle_filled(orb_pos, dot_r, slice.color.gamma_multiply(0.85));
            }
        }
    }

    // Label FREE headroom on the empty arc if significant
    let free_frac = (1.0 - lerped_sum).max(0.0);
    if free_frac > 0.08 {
        let free_mid = (lerped_sum + free_frac * 0.5) * TAU - FRAC_PI_2;
        let label_r = f32::midpoint(r_ring_inner, r_ring_outer);
        let pos = Pos2::new(
            center.x + free_mid.cos() * label_r,
            center.y + free_mid.sin() * label_r,
        );
        painter.text(
            pos,
            Align2::CENTER_CENTER,
            format!("FREE {:.0}%", free_frac * 100.0),
            FontId::monospace(10.0),
            palette.text_muted,
        );
    }

    // Center Core
    painter.circle_filled(center, r_core, palette.bg_surface);
    painter.circle_stroke(
        center,
        r_core - 3.0,
        Stroke::new(2.5_f32, s_color.gamma_multiply(0.75)),
    );

    // Health Score
    painter.text(
        Pos2::new(center.x, center.y - 16.0),
        Align2::CENTER_CENTER,
        format!("{:.0}", state.animated_health),
        FontId::monospace(32.0),
        palette.text_primary,
    );

    // Status pill
    let tier_rect =
        Rect::from_center_size(Pos2::new(center.x, center.y + 12.0), egui::vec2(82.0, 18.0));
    painter.rect_filled(
        tier_rect,
        CornerRadius::same(255),
        s_color.gamma_multiply(0.22),
    );
    painter.rect_stroke(
        tier_rect,
        CornerRadius::same(255),
        Stroke::new(1.0_f32, s_color),
        egui::StrokeKind::Inside,
    );
    painter.text(
        tier_rect.center(),
        Align2::CENTER_CENTER,
        status.label().to_ascii_uppercase(),
        FontId::proportional(9.5),
        s_color,
    );

    // Total occupied readout
    painter.text(
        Pos2::new(center.x, center.y + 32.0),
        Align2::CENTER_CENTER,
        readout,
        FontId::monospace(11.0),
        palette.text_secondary,
    );

    // Hover tooltip & click/double-click interactions
    if let Some(idx) = hovered_idx {
        if let Some((slice, share)) = lerped_slices.get(idx) {
            if hover_pos.is_some() {
                let tooltip_id = ui.make_persistent_id("orbital_slice_tooltip");
                egui::show_tooltip_at_pointer(ui.ctx(), ui.layer_id(), tooltip_id, |ui| {
                    ui.label(RichText::new(&slice.label).strong().color(slice.color));
                    ui.label(
                        RichText::new(format!(
                            "Share: {:.1}%  |  CPU: {:.1}%  |  RAM: {}",
                            share * 100.0,
                            slice.cpu_pct,
                            format_bytes(slice.memory_bytes)
                        ))
                        .monospace()
                        .size(11.0),
                    );
                    if slice.disk_bps > 0 {
                        ui.label(
                            RichText::new(format!("Disk I/O: {}", format_bps(slice.disk_bps)))
                                .monospace()
                                .size(11.0),
                        );
                    }
                    if !slice.is_aggregate {
                        ui.label(
                            RichText::new(format!(
                                "{} PIDs (double-click to drill down)",
                                slice.process_count
                            ))
                            .size(10.0)
                            .color(palette.text_muted),
                        );
                    }
                });
            }

            if response.clicked() && !slice.is_aggregate {
                output.selected_app = Some(slice.key.clone());
            }
            if response.double_clicked() && !slice.is_aggregate {
                state.drill_down_app = Some(slice.key.clone());
                output.selected_app = Some(slice.key.clone());
            }
        }
    }

    ui.ctx().request_repaint();
    output
}

/// Draws a clean side Legend panel for the Resource Map view so every slice is readable without hovering.
pub fn draw_slices_legend(
    ui: &mut Ui,
    palette: &ThemePalette,
    slices: &[OrbitalSlice],
    occupied: f32,
    selected_app: Option<&str>,
) -> Option<String> {
    let mut clicked_app = None;

    egui::Frame::NONE
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_height(ui.available_height());
            ui.label(
                RichText::new("Resource Legend")
                    .size(13.5)
                    .strong()
                    .color(palette.text_primary),
            );
            ui.label(
                RichText::new("Click any app to inspect or manage")
                    .size(11.0)
                    .color(palette.text_muted),
            );
            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            ScrollArea::vertical()
                .id_salt("resource_map_legend_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for slice in slices {
                        let is_selected = selected_app == Some(slice.key.as_str());
                        let row_fill = if is_selected {
                            palette.accent_primary.gamma_multiply(0.16)
                        } else {
                            palette.bg_elevated.gamma_multiply(0.55)
                        };
                        let row_stroke = if is_selected {
                            palette.accent_primary
                        } else {
                            Color32::TRANSPARENT
                        };

                        let resp = egui::Frame::NONE
                            .fill(row_fill)
                            .stroke(Stroke::new(1.0_f32, row_stroke))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(8, 6))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let (dot_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(10.0, 10.0),
                                        Sense::hover(),
                                    );
                                    ui.painter()
                                        .circle_filled(dot_rect.center(), 4.5, slice.color);

                                    let name_w = (ui.available_width() - 108.0).max(60.0);
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(name_w, 18.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    RichText::new(&slice.label)
                                                        .size(12.0)
                                                        .color(palette.text_primary),
                                                )
                                                .truncate(),
                                            );
                                        },
                                    );

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format_bytes(slice.memory_bytes))
                                                    .monospace()
                                                    .size(11.0)
                                                    .color(palette.text_secondary),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "{:.1}%",
                                                    slice.share * 100.0
                                                ))
                                                .monospace()
                                                .size(11.0)
                                                .strong()
                                                .color(palette.text_primary),
                                            );
                                        },
                                    );
                                });
                            })
                            .response;

                        if !slice.is_aggregate && resp.interact(Sense::click()).clicked() {
                            clicked_app = Some(slice.key.clone());
                        }
                    }

                    let free_pct = ((1.0 - occupied).max(0.0)) * 100.0;
                    if free_pct > 0.5 {
                        ui.add_space(4.0);
                        egui::Frame::NONE
                            .fill(palette.bg_canvas)
                            .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                            .corner_radius(CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(8, 6))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    let (dot_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(10.0, 10.0),
                                        Sense::hover(),
                                    );
                                    ui.painter().circle_stroke(
                                        dot_rect.center(),
                                        4.0,
                                        Stroke::new(1.5_f32, palette.text_muted),
                                    );
                                    ui.label(
                                        RichText::new("Free Headroom")
                                            .size(12.0)
                                            .color(palette.text_muted),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!("{free_pct:.1}%"))
                                                    .monospace()
                                                    .size(11.0)
                                                    .color(palette.text_muted),
                                            );
                                        },
                                    );
                                });
                            });
                    }
                });
        });

    clicked_app
}

/// Paints an annular arc segment using a triangle-strip `Mesh` for crisp rendering at any angle.
#[allow(clippy::too_many_arguments)]
pub fn paint_annular_arc(
    painter: &egui::Painter,
    center: Pos2,
    inner_r: f32,
    outer_r: f32,
    start_angle: f32,
    sweep_angle: f32,
    fill: Color32,
    stroke: Stroke,
) {
    if !sweep_angle.is_finite() || sweep_angle <= 0.001 || outer_r <= inner_r {
        return;
    }

    let steps = ((sweep_angle / TAU) * 72.0).ceil().clamp(4.0, 96.0) as usize;
    let mut mesh = Mesh::default();
    let mut outer_pts = Vec::with_capacity(steps + 1);

    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let a = start_angle + sweep_angle * t;
        let (sin_a, cos_a) = a.sin_cos();
        let p_in = Pos2::new(center.x + cos_a * inner_r, center.y + sin_a * inner_r);
        let p_out = Pos2::new(center.x + cos_a * outer_r, center.y + sin_a * outer_r);
        outer_pts.push(p_out);

        mesh.vertices.push(egui::epaint::Vertex {
            pos: p_in,
            uv: WHITE_UV,
            color: fill,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: p_out,
            uv: WHITE_UV,
            color: fill,
        });
    }

    for i in 0..steps {
        let base = (i * 2) as u32;
        mesh.indices
            .extend_from_slice(&[base, base + 1, base + 2, base + 1, base + 3, base + 2]);
    }

    painter.add(Shape::mesh(mesh));
    if stroke.width > 0.0 {
        painter.add(Shape::line(outer_pts, stroke));
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use pulsar::telemetry::AppCategory;

    use super::*;

    fn snap_with_groups(groups: Vec<AppGroup>) -> SystemSnapshot {
        SystemSnapshot {
            timestamp: Utc::now(),
            total_cpu_pct: 50.0,
            total_memory_bytes: 16 * 1024 * 1024 * 1024,
            used_memory_bytes: 8 * 1024 * 1024 * 1024,
            total_swap_bytes: 0,
            used_swap_bytes: 0,
            cpu_cores: 8,
            host_name: "host".to_string(),
            os_version: "Windows".to_string(),
            groups,
            processes: Vec::new(),
        }
    }

    #[test]
    fn handles_zero_total_and_single_slice() {
        let empty = snap_with_groups(Vec::new());
        let (slices, occ, _) =
            build_orbital_slices(&empty, ResourceLens::Combined, OrbitalGrouping::Apps, None);
        assert!(slices.is_empty());
        assert!(occ.is_finite());

        let single = snap_with_groups(vec![AppGroup {
            id: "chrome".to_string(),
            display_name: "Chrome".to_string(),
            category: AppCategory::Browser,
            total_cpu_pct: 40.0,
            total_memory_bytes: 4 * 1024 * 1024 * 1024,
            total_disk_bps: 0,
            combined_impact_pct: 40.0,
            pids: vec![101],
            processes: Vec::new(),
            is_protected: false,
        }]);
        let (slices_one, _, _) =
            build_orbital_slices(&single, ResourceLens::Combined, OrbitalGrouping::Apps, None);
        assert_eq!(slices_one.len(), 1);
        assert_eq!(slices_one[0].key, "chrome");
    }

    #[test]
    fn folds_small_slices_into_other() {
        let groups = vec![
            AppGroup {
                id: "big".to_string(),
                display_name: "Big".to_string(),
                category: AppCategory::DevTools,
                total_cpu_pct: 30.0,
                total_memory_bytes: 2 * 1024 * 1024 * 1024,
                total_disk_bps: 0,
                combined_impact_pct: 30.0,
                pids: vec![1],
                processes: Vec::new(),
                is_protected: false,
            },
            AppGroup {
                id: "tiny".to_string(),
                display_name: "Tiny".to_string(),
                category: AppCategory::Background,
                total_cpu_pct: 0.5,
                total_memory_bytes: 20 * 1024 * 1024,
                total_disk_bps: 0,
                combined_impact_pct: 0.5,
                pids: vec![2],
                processes: Vec::new(),
                is_protected: false,
            },
        ];
        let snap = snap_with_groups(groups);
        let (slices, _, _) =
            build_orbital_slices(&snap, ResourceLens::Combined, OrbitalGrouping::Apps, None);
        assert!(slices.iter().any(|s| s.key == "__other__"));
    }
}
