//! Top 3 Boss Cards strip and collapsible Quests & Achievements strip.

use egui::{CornerRadius, RichText, Sense, Stroke, Ui};

use pulsar::gamification::{BossHog, PlayerProfile, QuestStatus, QuestTracker};
use pulsar::telemetry::AppGroup;

use super::territory_map::{draw_sparkline, TelemetryHistory};
use super::theme::{category_color, format_bytes, ThemePalette};

/// Draws the Top 3 Boss Cards strip and returns the `AppGroup::id` if `Inspect` was clicked.
pub fn draw_boss_cards(
    ui: &mut Ui,
    palette: &ThemePalette,
    boss_hogs: &[BossHog],
    groups: &[AppGroup],
    history: &TelemetryHistory,
) -> Option<String> {
    if boss_hogs.is_empty() {
        return None;
    }

    let mut inspect_app_id = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for hog in boss_hogs.iter().take(3) {
            let matched_group = groups.iter().find(|g| g.display_name == hog.app_name);
            let cat_col = category_color(hog.category);

            egui::Frame::NONE
                .fill(palette.bg_surface)
                .stroke(Stroke::new(1.0_f32, palette.critical.gamma_multiply(0.55)))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        // App color dot
                        let (dot_rect, _) =
                            ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
                        ui.painter().circle_filled(dot_rect.center(), 4.0, cat_col);

                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&hog.app_name)
                                        .size(12.0)
                                        .strong()
                                        .color(palette.text_primary),
                                );
                                ui.label(
                                    RichText::new(format!("{:.0}%", hog.impact_pct))
                                        .monospace()
                                        .size(11.0)
                                        .color(palette.critical),
                                );
                            });
                            ui.label(
                                RichText::new(&hog.title)
                                    .size(10.5)
                                    .color(palette.text_secondary),
                            );
                        });

                        // Micro-sparkline
                        let (spark_rect, _) =
                            ui.allocate_exact_size(egui::vec2(48.0, 22.0), Sense::hover());
                        let painter = ui.painter_at(spark_rect);
                        if let Some(group) = matched_group {
                            let pts: Vec<f32> = history
                                .app_cpu
                                .get(&group.id)
                                .map_or_default(|b| b.iter().copied().collect());
                            draw_sparkline(&painter, spark_rect, &pts, 100.0, palette.critical);
                        }

                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Inspect")
                                        .size(11.0)
                                        .color(palette.accent_primary),
                                )
                                .fill(palette.bg_elevated)
                                .stroke(Stroke::new(1.0_f32, palette.border_subtle))
                                .corner_radius(CornerRadius::same(6)),
                            )
                            .on_hover_text(&hog.reason)
                            .clicked()
                        {
                            if let Some(group) = matched_group {
                                inspect_app_id = Some(group.id.clone());
                            }
                        }
                    });
                });
        }
    });

    inspect_app_id
}

/// Draws the collapsible Quests & Achievements strip.
pub fn draw_quests_strip(
    ui: &mut Ui,
    palette: &ThemePalette,
    tracker: &QuestTracker,
    profile: &PlayerProfile,
    expanded: &mut bool,
) {
    egui::Frame::NONE
        .fill(palette.bg_surface)
        .stroke(Stroke::new(1.0_f32, palette.border_subtle))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let arrow = if *expanded { "▾" } else { "▸" };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{arrow} Quests & Achievements"))
                                .size(12.0)
                                .strong()
                                .color(palette.text_primary),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    *expanded = !*expanded;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "Reclaimed: {} · Total XP: {} (LVL {})",
                            format_bytes(tracker.reclaimed_ram_bytes),
                            profile.xp,
                            profile.level
                        ))
                        .monospace()
                        .size(11.0)
                        .color(palette.zen),
                    );
                });
            });

            if !*expanded {
                return;
            }

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(10.0, 6.0);
                for quest in &tracker.quests {
                    let done = quest.status == QuestStatus::Completed;
                    let border = if done {
                        palette.zen
                    } else {
                        palette.border_subtle
                    };
                    egui::Frame::NONE
                        .fill(palette.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, border))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_min_width(210.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&quest.title).size(11.5).strong().color(
                                    if done {
                                        palette.zen
                                    } else {
                                        palette.text_primary
                                    },
                                ));
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.label(
                                            RichText::new(format!("+{} XP", quest.xp_reward))
                                                .monospace()
                                                .size(10.5)
                                                .color(palette.accent_primary),
                                        );
                                    },
                                );
                            });
                            ui.label(
                                RichText::new(&quest.description)
                                    .size(10.5)
                                    .color(palette.text_secondary),
                            );
                            let (bar_rect, _) =
                                ui.allocate_exact_size(egui::vec2(190.0, 5.0), Sense::hover());
                            let p = ui.painter_at(bar_rect);
                            p.rect_filled(bar_rect, CornerRadius::same(3), palette.bg_surface);
                            if quest.progress > 0.0 {
                                let mut fill = bar_rect;
                                fill.set_width(bar_rect.width() * quest.progress.clamp(0.0, 1.0));
                                p.rect_filled(
                                    fill,
                                    CornerRadius::same(3),
                                    if done {
                                        palette.zen
                                    } else {
                                        palette.accent_primary
                                    },
                                );
                            }
                        });
                }

                for ach in &tracker.achievements {
                    let col = if ach.unlocked {
                        palette.charged
                    } else {
                        palette.text_muted
                    };
                    egui::Frame::NONE
                        .fill(palette.bg_elevated)
                        .stroke(Stroke::new(1.0_f32, col.gamma_multiply(0.5)))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            let icon = if ach.unlocked { "🏆" } else { "🔒" };
                            ui.label(
                                RichText::new(format!("{icon} {}", ach.title))
                                    .size(11.0)
                                    .color(col),
                            );
                            ui.label(
                                RichText::new(&ach.description)
                                    .size(10.0)
                                    .color(palette.text_secondary),
                            );
                        });
                }
            });
        });
}
