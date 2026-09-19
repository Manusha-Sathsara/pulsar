//! Searchable, filterable grouped Process Roster with expandable child PIDs.

use std::collections::HashSet;

use egui::{CornerRadius, RichText, ScrollArea, Sense, Stroke, Ui};

use pulsar::actions::Watchlist;
use pulsar::gamification::BossHog;
use pulsar::telemetry::{AppCategory, AppGroup, SystemSnapshot};

use super::theme::{category_color, format_bytes, ThemePalette};

/// Filter tabs for the grouped Process Roster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProcessFilter {
    /// Show all application groups.
    #[default]
    All,
    /// Show Boss Hogs or high-impact consumers.
    Hogs,
    /// Show applications pinned to the Watchlist.
    Pinned,
    /// Show background services and helpers.
    Background,
}

impl ProcessFilter {
    /// Returns all filter variants in display order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[Self::All, Self::Hogs, Self::Pinned, Self::Background]
    }

    /// Returns a human-readable label for the filter.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Hogs => "Hogs",
            Self::Pinned => "Pinned",
            Self::Background => "Background",
        }
    }
}

/// Persistent UI state for the Process Roster.
#[derive(Debug, Default, Clone)]
pub struct ProcessListState {
    /// Active filter tab.
    pub filter: ProcessFilter,
    /// Set of expanded `AppGroup::id`s showing child PIDs.
    pub expanded: HashSet<String>,
}

/// Output actions emitted by the Process Roster.
#[derive(Debug, Default, Clone)]
pub struct ProcessListOutput {
    /// Newly selected `AppGroup::id`, if clicked.
    pub selected_app: Option<String>,
    /// App ID whose Watchlist pin state should be toggled.
    pub toggle_pin: Option<String>,
}

/// Draws the searchable, filterable grouped Process Roster.
#[allow(clippy::too_many_arguments)]
pub fn draw_process_list(
    ui: &mut Ui,
    palette: &ThemePalette,
    state: &mut ProcessListState,
    snapshot: Option<&SystemSnapshot>,
    watchlist: &Watchlist,
    boss_hogs: &[BossHog],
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
                egui::Button::new(RichText::new(filter.label()).size(11.0).color(if active {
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

    ui.add_space(4.0);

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

    let filtered: Vec<&AppGroup> = snap
        .groups
        .iter()
        .filter(|g| matches_filter(g, state.filter, watchlist, boss_hogs))
        .filter(|g| matches_query(g, &query))
        .collect();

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
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            // Expand chevron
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

                            // Category dot + App Name
                            let cat_col = category_color(group.category);
                            let name_resp = ui.add(
                                egui::Button::new(
                                    RichText::new(&group.display_name)
                                        .size(12.5)
                                        .strong()
                                        .color(palette.text_primary),
                                )
                                .frame(false),
                            );
                            if name_resp.clicked() {
                                out.selected_app = Some(group.id.clone());
                            }

                            if group.is_protected {
                                ui.label(RichText::new("🛡").size(11.0).color(palette.zen))
                                    .on_hover_text("Protected OS/System process");
                            }

                            ui.label(
                                RichText::new(format!("({})", group.pids.len()))
                                    .size(10.5)
                                    .monospace()
                                    .color(cat_col),
                            );

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    // Quick Pin button
                                    let pin_icon = if is_pinned { "★" } else { "☆" };
                                    let pin_col = if is_pinned {
                                        palette.charged
                                    } else {
                                        palette.text_muted
                                    };
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new(pin_icon).size(12.0).color(pin_col),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Pin/Unpin in Watchlist")
                                        .clicked()
                                    {
                                        out.toggle_pin = Some(group.id.clone());
                                    }

                                    // Impact %
                                    ui.label(
                                        RichText::new(format!("{:.0}%", group.combined_impact_pct))
                                            .monospace()
                                            .size(11.0)
                                            .color(palette.text_muted),
                                    );

                                    // RAM MB + %
                                    ui.label(
                                        RichText::new(format!(
                                            "{} ({:.1}%)",
                                            format_bytes(group.total_memory_bytes),
                                            mem_pct
                                        ))
                                        .monospace()
                                        .size(11.0)
                                        .color(palette.text_secondary),
                                    );

                                    // Inline CPU micro-bar + %
                                    ui.label(
                                        RichText::new(format!("{:.1}%", group.total_cpu_pct))
                                            .monospace()
                                            .size(11.0)
                                            .color(palette.text_primary),
                                    );
                                    let (bar_rect, _) = ui
                                        .allocate_exact_size(egui::vec2(38.0, 6.0), Sense::hover());
                                    let p = ui.painter_at(bar_rect);
                                    p.rect_filled(
                                        bar_rect,
                                        CornerRadius::same(3),
                                        palette.bg_elevated,
                                    );
                                    let frac = (group.total_cpu_pct / 100.0).clamp(0.0, 1.0);
                                    if frac > 0.01 {
                                        let mut fill_rect = bar_rect;
                                        fill_rect.set_width(bar_rect.width() * frac);
                                        let bar_col = if group.total_cpu_pct >= 50.0 {
                                            palette.critical
                                        } else if group.total_cpu_pct >= 25.0 {
                                            palette.charged
                                        } else {
                                            palette.accent_primary
                                        };
                                        p.rect_filled(fill_rect, CornerRadius::same(3), bar_col);
                                    }
                                },
                            );
                        });

                        // Expanded child PIDs
                        if is_expanded {
                            ui.add_space(4.0);
                            for proc_item in &group.processes {
                                ui.horizontal(|ui| {
                                    ui.add_space(20.0);
                                    ui.label(
                                        RichText::new(format!("PID {}", proc_item.pid))
                                            .monospace()
                                            .size(10.5)
                                            .color(palette.text_muted),
                                    );
                                    ui.label(
                                        RichText::new(&proc_item.name)
                                            .size(11.0)
                                            .color(palette.text_secondary),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{:.1}% CPU · {}",
                                                    proc_item.cpu_pct,
                                                    format_bytes(proc_item.memory_bytes)
                                                ))
                                                .monospace()
                                                .size(10.5)
                                                .color(palette.text_secondary),
                                            );
                                        },
                                    );
                                });
                            }
                        }
                    });
            }
        });

    out
}

fn matches_filter(
    group: &AppGroup,
    filter: ProcessFilter,
    watchlist: &Watchlist,
    boss_hogs: &[BossHog],
) -> bool {
    match filter {
        ProcessFilter::All => true,
        ProcessFilter::Hogs => {
            group.combined_impact_pct >= 15.0
                || boss_hogs.iter().any(|b| b.app_name == group.display_name)
        }
        ProcessFilter::Pinned => watchlist.contains(&group.id),
        ProcessFilter::Background => group.category == AppCategory::Background,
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
    group
        .processes
        .iter()
        .any(|p| p.name.to_ascii_lowercase().contains(query) || p.pid.to_string().contains(query))
}
