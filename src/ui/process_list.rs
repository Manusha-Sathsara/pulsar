//! Searchable, sortable, grouped Process List with plain-English descriptions and zero-overlap columns.

use std::collections::HashSet;

use egui::{Align, CornerRadius, Layout, RichText, ScrollArea, Stroke, Ui};

use pulsar::actions::Watchlist;
use pulsar::diagnostics::{lookup_process_info, SafetyAdvice};
use pulsar::telemetry::{AppCategory, AppGroup, SystemSnapshot};

use super::theme::{category_color, format_bps, format_bytes, ThemePalette};

/// Filter tabs for the Process List.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProcessFilter {
    /// Show all application groups.
    #[default]
    All,
    /// Show high-impact resource consumers (>= 15% combined impact or >= 500 MB RAM).
    HighImpact,
    /// Show applications pinned to the Watchlist.
    Pinned,
    /// Show background services and helpers.
    Background,
}

impl ProcessFilter {
    /// Returns all filter variants in display order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[Self::All, Self::HighImpact, Self::Pinned, Self::Background]
    }

    /// Returns a human-readable label for the filter.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::HighImpact => "High Impact",
            Self::Pinned => "Pinned",
            Self::Background => "Background",
        }
    }
}

/// Column by which the Process List is sorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProcessSortColumn {
    /// Sort by friendly/display name.
    Name,
    /// Sort by CPU usage percentage.
    Cpu,
    /// Sort by physical memory (RAM) usage (default).
    #[default]
    Ram,
    /// Sort by disk I/O throughput.
    Disk,
}

/// Persistent UI state for the Process List.
#[derive(Debug, Clone)]
pub struct ProcessListState {
    /// Active filter tab.
    pub filter: ProcessFilter,
    /// Active sort column.
    pub sort_by: ProcessSortColumn,
    /// Whether sorting is descending (`true` by default for resource columns).
    pub sort_desc: bool,
    /// Set of expanded `AppGroup::id`s showing child PIDs.
    pub expanded: HashSet<String>,
}

impl Default for ProcessListState {
    fn default() -> Self {
        Self {
            filter: ProcessFilter::All,
            sort_by: ProcessSortColumn::Ram,
            sort_desc: true,
            expanded: HashSet::new(),
        }
    }
}

/// Output actions emitted by the Process List.
#[derive(Debug, Default, Clone)]
pub struct ProcessListOutput {
    /// Newly selected `AppGroup::id`, if clicked.
    pub selected_app: Option<String>,
    /// App ID whose Watchlist pin state should be toggled.
    pub toggle_pin: Option<String>,
}

/// Draws the searchable, sortable grouped Process List with fixed non-overlapping columns.
#[allow(clippy::too_many_arguments)]
pub fn draw_process_list(
    ui: &mut Ui,
    palette: &ThemePalette,
    state: &mut ProcessListState,
    snapshot: Option<&SystemSnapshot>,
    watchlist: &Watchlist,
    search_query: &str,
    selected_app: Option<&str>,
) -> ProcessListOutput {
    let mut out = ProcessListOutput::default();

    // Filter tabs
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for &filter in ProcessFilter::all() {
            let active = state.filter == filter;
            let btn =
                egui::Button::new(RichText::new(filter.label()).size(11.5).color(if active {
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
                state.filter = filter;
            }
        }
    });

    ui.add_space(6.0);

    let Some(snap) = snapshot else {
        ui.label(
            RichText::new("Waiting for process telemetry...")
                .size(12.0)
                .color(palette.text_muted),
        );
        return out;
    };

    let query = search_query.trim().to_ascii_lowercase();
    let total_mem = snap.total_memory_bytes.max(1) as f32;

    let mut filtered: Vec<&AppGroup> = snap
        .groups
        .iter()
        .filter(|g| matches_filter(g, state.filter, watchlist))
        .filter(|g| matches_query(g, &query))
        .collect();

    sort_groups(&mut filtered, state.sort_by, state.sort_desc);

    // Fixed column widths so nothing ever overlaps.
    let avail_w = ui.available_width();
    let col_cpu_w = 70.0;
    let col_ram_w = 112.0;
    let col_disk_w = 88.0;
    let col_act_w = 34.0;
    let fixed_right_w = col_cpu_w + col_ram_w + col_disk_w + col_act_w + 24.0;
    let col_name_w = (avail_w - fixed_right_w).max(160.0);

    // Clickable Sortable Column Headers
    egui::Frame::NONE
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                draw_sort_header(
                    ui,
                    palette,
                    state,
                    ProcessSortColumn::Name,
                    "Application / Description",
                    col_name_w,
                    Align::LEFT,
                );
                draw_sort_header(
                    ui,
                    palette,
                    state,
                    ProcessSortColumn::Cpu,
                    "CPU",
                    col_cpu_w,
                    Align::RIGHT,
                );
                draw_sort_header(
                    ui,
                    palette,
                    state,
                    ProcessSortColumn::Ram,
                    "Memory",
                    col_ram_w,
                    Align::RIGHT,
                );
                draw_sort_header(
                    ui,
                    palette,
                    state,
                    ProcessSortColumn::Disk,
                    "Disk I/O",
                    col_disk_w,
                    Align::RIGHT,
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(col_act_w, 18.0),
                    Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        ui.label(RichText::new("Pin").size(11.0).color(palette.text_muted));
                    },
                );
            });
        });

    ui.add_space(4.0);

    ScrollArea::vertical()
        .id_salt("pulsar_process_roster_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for group in filtered {
                let is_selected = selected_app == Some(group.id.as_str());
                let is_expanded = state.expanded.contains(&group.id);
                let is_pinned = watchlist.contains(&group.id);
                let mem_pct = (group.total_memory_bytes as f32 / total_mem) * 100.0;
                let kb_info = lookup_process_info(&group.id);

                let row_fill = if is_selected {
                    palette.accent_primary.gamma_multiply(0.16)
                } else {
                    palette.bg_surface
                };
                let row_stroke = if is_selected {
                    palette.accent_primary
                } else {
                    palette.border_subtle
                };

                egui::Frame::NONE
                    .fill(row_fill)
                    .stroke(Stroke::new(1.0_f32, row_stroke))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            // Column 1: Fixed-width Name + Description + Safety Badge
                            ui.allocate_ui_with_layout(
                                egui::vec2(col_name_w, 34.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        let chev = if is_expanded { "▾" } else { "▸" };
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(chev)
                                                        .size(11.0)
                                                        .color(palette.text_secondary),
                                                )
                                                .frame(false),
                                            )
                                            .clicked()
                                        {
                                            if is_expanded {
                                                state.expanded.remove(&group.id);
                                            } else {
                                                state.expanded.insert(group.id.clone());
                                            }
                                        }

                                        let display = kb_info
                                            .map_or(group.display_name.as_str(), |kb| {
                                                kb.friendly_name
                                            });

                                        let name_btn = egui::Button::new(
                                            RichText::new(display)
                                                .size(12.5)
                                                .strong()
                                                .color(palette.text_primary),
                                        )
                                        .frame(false);
                                        if ui.add(name_btn).clicked() {
                                            out.selected_app = Some(group.id.clone());
                                        }

                                        let cat_col = category_color(group.category);
                                        ui.label(
                                            RichText::new(format!("({})", group.pids.len()))
                                                .size(10.5)
                                                .monospace()
                                                .color(cat_col),
                                        );

                                        if let Some(kb) = kb_info {
                                            let (badge_col, badge_txt) = match kb.safety {
                                                SafetyAdvice::SafeToClose => {
                                                    (palette.healthy, "Safe")
                                                }
                                                SafetyAdvice::CautionClose => {
                                                    (palette.elevated, "Caution")
                                                }
                                                SafetyAdvice::SystemCritical => {
                                                    (palette.critical, "System")
                                                }
                                            };
                                            egui::Frame::NONE
                                                .fill(badge_col.gamma_multiply(0.16))
                                                .stroke(Stroke::new(
                                                    1.0_f32,
                                                    badge_col.gamma_multiply(0.55),
                                                ))
                                                .corner_radius(CornerRadius::same(255))
                                                .inner_margin(egui::Margin::symmetric(6, 1))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(badge_txt)
                                                            .size(9.5)
                                                            .color(badge_col),
                                                    );
                                                });
                                        } else if group.is_protected {
                                            ui.label(
                                                RichText::new("🛡")
                                                    .size(11.0)
                                                    .color(palette.healthy),
                                            )
                                            .on_hover_text("Protected OS/System process");
                                        }
                                    });

                                    // Plain-English description line, truncated cleanly
                                    let desc = kb_info.map_or_else(
                                        || format!("{} application", group.category.label()),
                                        |kb| kb.description.to_string(),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(desc)
                                                .size(11.0)
                                                .color(palette.text_muted),
                                        )
                                        .truncate(),
                                    );
                                },
                            );

                            // Column 2: CPU %
                            ui.allocate_ui_with_layout(
                                egui::vec2(col_cpu_w, 34.0),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    let cpu_col = if group.total_cpu_pct >= 30.0 {
                                        palette.critical
                                    } else if group.total_cpu_pct >= 12.0 {
                                        palette.elevated
                                    } else {
                                        palette.text_primary
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("{:.1}%", group.total_cpu_pct))
                                                .monospace()
                                                .size(11.5)
                                                .color(cpu_col),
                                        )
                                        .truncate(),
                                    );
                                },
                            );

                            // Column 3: RAM + %
                            ui.allocate_ui_with_layout(
                                egui::vec2(col_ram_w, 34.0),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!(
                                                "{} ({:.0}%)",
                                                format_bytes(group.total_memory_bytes),
                                                mem_pct
                                            ))
                                            .monospace()
                                            .size(11.5)
                                            .color(palette.text_secondary),
                                        )
                                        .truncate(),
                                    );
                                },
                            );

                            // Column 4: Disk I/O
                            ui.allocate_ui_with_layout(
                                egui::vec2(col_disk_w, 34.0),
                                Layout::right_to_left(Align::Center),
                                |ui| {
                                    let disk_txt = if group.total_disk_bps > 0 {
                                        format_bps(group.total_disk_bps)
                                    } else {
                                        "—".to_string()
                                    };
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(disk_txt)
                                                .monospace()
                                                .size(11.0)
                                                .color(palette.text_muted),
                                        )
                                        .truncate(),
                                    );
                                },
                            );

                            // Column 5: Pin button
                            ui.allocate_ui_with_layout(
                                egui::vec2(col_act_w, 34.0),
                                Layout::centered_and_justified(egui::Direction::LeftToRight),
                                |ui| {
                                    let pin_icon = if is_pinned { "★" } else { "☆" };
                                    let pin_col = if is_pinned {
                                        palette.elevated
                                    } else {
                                        palette.text_muted
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(pin_icon).size(13.0).color(pin_col),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Pin/Unpin in Watchlist")
                                        .clicked()
                                    {
                                        out.toggle_pin = Some(group.id.clone());
                                    }
                                },
                            );
                        });

                        // Expanded child PIDs
                        if is_expanded && !group.processes.is_empty() {
                            ui.add_space(4.0);
                            ui.separator();
                            ui.indent(format!("indent_{}", group.id), |ui| {
                                for proc in group.processes.iter().take(10) {
                                    ui.horizontal(|ui| {
                                        let name_w = (col_name_w - 24.0).max(100.0);
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(name_w, 18.0),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.add(
                                                    egui::Label::new(
                                                        RichText::new(format!(
                                                            "{} (PID {})",
                                                            proc.name, proc.pid
                                                        ))
                                                        .monospace()
                                                        .size(10.5)
                                                        .color(palette.text_secondary),
                                                    )
                                                    .truncate(),
                                                );
                                            },
                                        );
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(col_cpu_w, 18.0),
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!("{:.1}%", proc.cpu_pct))
                                                        .monospace()
                                                        .size(10.5)
                                                        .color(palette.text_muted),
                                                );
                                            },
                                        );
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(col_ram_w, 18.0),
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format_bytes(proc.memory_bytes))
                                                        .monospace()
                                                        .size(10.5)
                                                        .color(palette.text_muted),
                                                );
                                            },
                                        );
                                    });
                                }
                                if group.processes.len() > 10 {
                                    ui.label(
                                        RichText::new(format!(
                                            "... +{} more processes",
                                            group.processes.len() - 10
                                        ))
                                        .size(10.0)
                                        .color(palette.text_muted),
                                    );
                                }
                            });
                        }
                    });
            }
        });

    out
}

fn draw_sort_header(
    ui: &mut Ui,
    palette: &ThemePalette,
    state: &mut ProcessListState,
    col: ProcessSortColumn,
    label: &str,
    width: f32,
    align: Align,
) {
    let active = state.sort_by == col;
    let arrow = if active {
        if state.sort_desc {
            " ▼"
        } else {
            " ▲"
        }
    } else {
        ""
    };
    let text = format!("{label}{arrow}");
    let text_col = if active {
        palette.accent_primary
    } else {
        palette.text_secondary
    };

    let layout = match align {
        Align::RIGHT => Layout::right_to_left(Align::Center),
        _ => Layout::left_to_right(Align::Center),
    };

    ui.allocate_ui_with_layout(egui::vec2(width, 18.0), layout, |ui| {
        let resp = ui.add(
            egui::Button::new(RichText::new(text).size(11.0).strong().color(text_col)).frame(false),
        );
        if resp.clicked() {
            if active {
                state.sort_desc = !state.sort_desc;
            } else {
                state.sort_by = col;
                state.sort_desc = !matches!(col, ProcessSortColumn::Name);
            }
        }
    });
}

fn sort_groups(groups: &mut [&AppGroup], col: ProcessSortColumn, desc: bool) {
    groups.sort_by(|a, b| {
        let ord = match col {
            ProcessSortColumn::Name => a
                .display_name
                .to_ascii_lowercase()
                .cmp(&b.display_name.to_ascii_lowercase()),
            ProcessSortColumn::Cpu => a.total_cpu_pct.total_cmp(&b.total_cpu_pct),
            ProcessSortColumn::Ram => a
                .total_memory_bytes
                .cmp(&b.total_memory_bytes)
                .then_with(|| a.combined_impact_pct.total_cmp(&b.combined_impact_pct)),
            ProcessSortColumn::Disk => a.total_disk_bps.cmp(&b.total_disk_bps),
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });
}

fn matches_filter(group: &AppGroup, filter: ProcessFilter, watchlist: &Watchlist) -> bool {
    match filter {
        ProcessFilter::All => true,
        ProcessFilter::HighImpact => {
            group.combined_impact_pct >= 15.0 || group.total_memory_bytes >= 500 * 1024 * 1024
        }
        ProcessFilter::Pinned => watchlist.contains(&group.id),
        ProcessFilter::Background => {
            matches!(
                group.category,
                AppCategory::Background | AppCategory::System
            )
        }
    }
}

fn matches_query(group: &AppGroup, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    if group.display_name.to_ascii_lowercase().contains(query)
        || group.id.to_ascii_lowercase().contains(query)
    {
        return true;
    }
    if let Some(kb) = lookup_process_info(&group.id) {
        if kb.friendly_name.to_ascii_lowercase().contains(query)
            || kb.description.to_ascii_lowercase().contains(query)
        {
            return true;
        }
    }
    group
        .processes
        .iter()
        .any(|p| p.name.to_ascii_lowercase().contains(query) || p.pid.to_string() == query)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn make_group(id: &str, name: &str, cpu: f32, mem_mb: u64, disk: u64) -> AppGroup {
        AppGroup {
            id: id.to_string(),
            display_name: name.to_string(),
            category: AppCategory::Other,
            total_cpu_pct: cpu,
            total_memory_bytes: mem_mb * 1024 * 1024,
            total_disk_bps: disk,
            combined_impact_pct: cpu,
            pids: vec![1],
            processes: Vec::new(),
            is_protected: false,
        }
    }

    #[test]
    fn default_sort_is_ram_descending() {
        let state = ProcessListState::default();
        assert_eq!(state.sort_by, ProcessSortColumn::Ram);
        assert!(state.sort_desc);

        let a = make_group("a", "Alpha", 10.0, 200, 0);
        let b = make_group("b", "Beta", 5.0, 800, 0);
        let mut refs = vec![&a, &b];
        sort_groups(&mut refs, state.sort_by, state.sort_desc);
        assert_eq!(refs[0].id, "b");
        assert_eq!(refs[1].id, "a");
        let _ = Utc::now();
    }
}
