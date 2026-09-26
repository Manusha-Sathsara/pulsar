//! Fixed 196px left navigation sidebar for PULSAR.

use egui::{Align, CornerRadius, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui};

use pulsar::diagnostics::SystemStatus;

use super::theme::{format_bytes, status_color, ThemePalette};

/// Fixed width of the left navigation sidebar in logical pixels.
pub const SIDEBAR_WIDTH: f32 = 196.0;

/// Primary navigation sections in the PULSAR sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NavSection {
    /// Home dashboard with Health Ring, 4 stat cards, breakdown donut, and top consumers.
    #[default]
    Overview,
    /// Interactive Pie Breakdown, Territory Treemap, and side Legend.
    ResourceMap,
    /// Full searchable, sortable process table with plain-English descriptions.
    Processes,
    /// Live 60-second CPU & RAM charts and Spike & Bottleneck Event Log.
    Performance,
    /// Optimization modes, background bloat scanner, and quick system tools.
    Optimizer,
    /// Application preferences, alert thresholds, and process guardrails.
    Settings,
}

impl NavSection {
    /// Returns all navigation sections in display order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::Overview,
            Self::ResourceMap,
            Self::Processes,
            Self::Performance,
            Self::Optimizer,
            Self::Settings,
        ]
    }

    /// Returns the human-readable title for the section.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::ResourceMap => "Resource Map",
            Self::Processes => "Processes",
            Self::Performance => "Performance",
            Self::Optimizer => "Optimizer",
            Self::Settings => "Settings",
        }
    }

    /// Returns a crisp Unicode icon for the section.
    #[must_use]
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Overview => "◈",
            Self::ResourceMap => "◔",
            Self::Processes => "☰",
            Self::Performance => "∿",
            Self::Optimizer => "✦",
            Self::Settings => "⚙",
        }
    }
}

/// Draws the `196px` vertical navigation sidebar and returns a newly selected [`NavSection`], if any.
pub fn draw_sidebar(
    ui: &mut Ui,
    palette: &ThemePalette,
    active_section: NavSection,
    status: SystemStatus,
    health_score: u8,
    reclaimed_ram_bytes: u64,
    candidate_count: usize,
) -> Option<NavSection> {
    let mut next_section = None;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;

        // Brand Header: Concentric ring icon + PULSAR + "System Monitor"
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), Sense::hover());
            let painter = ui.painter_at(icon_rect);
            let c = icon_rect.center();
            painter.circle_stroke(c, 13.0, Stroke::new(2.0_f32, palette.accent_primary));
            painter.circle_stroke(
                c,
                8.0,
                Stroke::new(1.5_f32, palette.accent_primary.gamma_multiply(0.65)),
            );
            painter.circle_filled(c, 3.2, palette.healthy);

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(
                    RichText::new("PULSAR")
                        .size(16.0)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.label(
                    RichText::new("System Monitor")
                        .size(11.0)
                        .color(palette.text_muted),
                );
            });
        });

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);

        // 6 Navigation Pill Buttons
        for &section in NavSection::all() {
            let is_active = section == active_section;
            let row_width = ui.available_width();
            let row_height = 36.0;
            let (rect, response) =
                ui.allocate_exact_size(egui::vec2(row_width, row_height), Sense::click());

            let fill = if is_active {
                palette.accent_primary.gamma_multiply(0.16)
            } else if response.hovered() {
                palette.bg_elevated
            } else {
                egui::Color32::TRANSPARENT
            };

            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, CornerRadius::same(8), fill);

            if is_active {
                // Left cyan accent bar
                let bar_rect = Rect::from_min_size(
                    Pos2::new(rect.left(), rect.top() + 6.0),
                    egui::vec2(3.0, rect.height() - 12.0),
                );
                painter.rect_filled(bar_rect, CornerRadius::same(2), palette.accent_primary);
            }

            let icon_color = if is_active {
                palette.accent_primary
            } else {
                palette.text_secondary
            };
            let label_color = if is_active {
                palette.text_primary
            } else {
                palette.text_secondary
            };

            painter.text(
                Pos2::new(rect.left() + 14.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                section.icon(),
                egui::FontId::proportional(14.0),
                icon_color,
            );
            painter.text(
                Pos2::new(rect.left() + 36.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                section.label(),
                egui::FontId::proportional(13.0),
                label_color,
            );

            // Optional candidate badge on Optimizer nav item
            if section == NavSection::Optimizer && candidate_count > 0 {
                let badge_text = candidate_count.to_string();
                let badge_center = Pos2::new(rect.right() - 18.0, rect.center().y);
                let badge_rect = Rect::from_center_size(badge_center, egui::vec2(22.0, 16.0));
                painter.rect_filled(
                    badge_rect,
                    CornerRadius::same(255),
                    palette.accent_primary.gamma_multiply(0.22),
                );
                painter.text(
                    badge_center,
                    egui::Align2::CENTER_CENTER,
                    badge_text,
                    egui::FontId::monospace(10.0),
                    palette.accent_primary,
                );
            }

            if response.clicked() {
                next_section = Some(section);
            }
        }

        // Bottom Status Card pinned to the bottom of the sidebar
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            ui.add_space(4.0);
            let s_color = status_color(status, palette);

            egui::Frame::NONE
                .fill(palette.bg_surface)
                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        egui::Frame::NONE
                            .fill(s_color.gamma_multiply(0.20))
                            .stroke(Stroke::new(1.0_f32, s_color))
                            .corner_radius(CornerRadius::same(255))
                            .inner_margin(egui::Margin::symmetric(8, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(status.label())
                                        .size(10.5)
                                        .strong()
                                        .color(s_color),
                                );
                            });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{health_score}/100"))
                                    .size(12.0)
                                    .monospace()
                                    .strong()
                                    .color(palette.text_primary),
                            );
                        });
                    });

                    if reclaimed_ram_bytes > 0 {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!("Freed: {}", format_bytes(reclaimed_ram_bytes)))
                                .size(11.0)
                                .monospace()
                                .color(palette.healthy),
                        );
                    }
                });
        });
    });

    next_section
}
