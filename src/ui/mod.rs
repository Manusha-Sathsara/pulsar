//! PULSAR `eframe` + `egui` desktop UI layer.

pub mod core_chart;
pub mod header;
pub mod inspector;
pub mod process_list;
pub mod quests_bar;
pub mod settings_modal;
pub mod territory_map;
pub mod theme;

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use eframe::egui;
use tracing::{info, warn};

use pulsar::actions::{ProcessController, SysinfoProcessController, Watchlist};
use pulsar::config::{ConfigManager, ResourceLens, ThemeId, UserSettings, VisualizationMode};
use pulsar::gamification::GamificationEngine;
use pulsar::telemetry::{SysinfoProvider, SystemSnapshot, TelemetryProvider};

use core_chart::{draw_orbital_core, OrbitalCoreState};
use header::draw_header;
use inspector::{draw_inspector, InspectorState};
use process_list::{draw_process_list, ProcessListState};
use quests_bar::{draw_boss_cards, draw_quests_strip};
use settings_modal::draw_settings_modal;
use territory_map::{draw_pulse_trends, draw_territory_map, TelemetryHistory};
use theme::{apply_theme, ThemePalette};

/// Commands sent from the UI thread to the background telemetry worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerCommand {
    /// Update the telemetry polling interval in milliseconds.
    SetTickRate(u64),
    /// Pause or resume telemetry sampling.
    SetFrozen(bool),
    /// Gracefully shut down the worker thread.
    Shutdown,
}

/// Primary `eframe::App` state for PULSAR.
pub struct PulsarApp {
    config_mgr: ConfigManager,
    settings: UserSettings,
    palette: ThemePalette,
    active_lens: ResourceLens,
    viz_mode: VisualizationMode,
    gamification: GamificationEngine,
    watchlist: Watchlist,
    process_controller: SysinfoProcessController,
    latest_snapshot: Option<SystemSnapshot>,
    history: TelemetryHistory,
    selected_app: Option<String>,
    search_query: String,
    is_frozen: bool,
    settings_open: bool,
    quests_expanded: bool,
    orbital_state: OrbitalCoreState,
    process_list_state: ProcessListState,
    inspector_state: InspectorState,
    snapshot_rx: Receiver<SystemSnapshot>,
    cmd_tx: Sender<WorkerCommand>,
    worker_handle: Option<JoinHandle<()>>,
}

impl PulsarApp {
    /// Initializes [`PulsarApp`], applies the active theme, and spawns the telemetry worker.
    #[must_use]
    pub fn new(cc: &eframe::CreationContext<'_>, config_mgr: ConfigManager) -> Self {
        let settings = config_mgr.load();
        let palette = ThemePalette::from_id(settings.theme);
        apply_theme(&cc.egui_ctx, &palette);

        let state_path = config_mgr.state_path();
        let gamification = GamificationEngine::new(Some(state_path));

        let (snap_tx, snapshot_rx) = mpsc::channel::<SystemSnapshot>();
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let initial_tick_ms = settings.tick_rate_ms;

        let worker_handle = thread::Builder::new()
            .name("pulsar-telemetry".to_string())
            .spawn(move || telemetry_worker_loop(&snap_tx, &cmd_rx, initial_tick_ms))
            .ok();

        let active_lens = settings.default_lens;

        Self {
            config_mgr,
            settings,
            palette,
            active_lens,
            viz_mode: VisualizationMode::OrbitalCore,
            gamification,
            watchlist: Watchlist::new(),
            process_controller: SysinfoProcessController::new(),
            latest_snapshot: None,
            history: TelemetryHistory::new(),
            selected_app: None,
            search_query: String::new(),
            is_frozen: false,
            settings_open: false,
            quests_expanded: true,
            orbital_state: OrbitalCoreState::default(),
            process_list_state: ProcessListState::default(),
            inspector_state: InspectorState::default(),
            snapshot_rx,
            cmd_tx,
            worker_handle,
        }
    }

    fn drain_snapshots(&mut self) {
        let mut newest = None;
        while let Ok(snap) = self.snapshot_rx.try_recv() {
            newest = Some(snap);
        }
        if let Some(snap) = newest {
            self.history.record(&snap);
            self.gamification
                .update(&snap, &self.settings, self.watchlist.len());
            self.latest_snapshot = Some(snap);
        }
    }

    fn save_settings(&self) {
        if let Err(err) = self.config_mgr.save(&self.settings) {
            warn!(error = %err, "failed to persist config.toml");
        }
    }

    fn handle_terminate_app(&mut self, app_id: &str) {
        let Some(snap) = &self.latest_snapshot else {
            return;
        };
        let Some(group) = snap.groups.iter().find(|g| g.id == app_id).cloned() else {
            self.inspector_state.last_action_status = Some((
                "Selected application is no longer running.".to_string(),
                false,
            ));
            return;
        };

        match self
            .process_controller
            .terminate_group(&group, self.settings.allow_protected_override)
        {
            Ok(count) => {
                self.gamification
                    .record_process_reclaimed(group.total_memory_bytes, group.total_cpu_pct);
                self.inspector_state.last_action_status = Some((
                    format!("Terminated {count} process(es) in {}", group.display_name),
                    true,
                ));
            }
            Err(err) => {
                self.inspector_state.last_action_status = Some((err.to_string(), false));
            }
        }
    }
}

impl Drop for PulsarApp {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(WorkerCommand::Shutdown);
        if let Some(handle) = self.worker_handle.take() {
            let _ = handle.join();
        }
        self.gamification.persist_profile();
    }
}

impl eframe::App for PulsarApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_snapshots();

        // Top Command Bar (52px)
        egui::TopBottomPanel::top("pulsar_top_command_bar")
            .exact_height(52.0)
            .frame(
                egui::Frame::NONE
                    .fill(self.palette.bg_surface)
                    .stroke(egui::Stroke::new(1.0_f32, self.palette.border_subtle))
                    .inner_margin(egui::Margin::symmetric(12, 4)),
            )
            .show(ctx, |ui| {
                let header_out = draw_header(
                    ui,
                    &self.palette,
                    self.latest_snapshot.as_ref(),
                    self.active_lens,
                    self.settings.theme,
                    &self.gamification.profile,
                    &mut self.search_query,
                    self.settings.tick_rate_ms,
                    self.is_frozen,
                );

                if let Some(lens) = header_out.new_lens {
                    self.active_lens = lens;
                    self.settings.default_lens = lens;
                    self.save_settings();
                }
                if let Some(ms) = header_out.new_tick_rate_ms {
                    self.settings.tick_rate_ms = ms;
                    let _ = self.cmd_tx.send(WorkerCommand::SetTickRate(ms));
                    self.save_settings();
                }
                if header_out.toggle_freeze {
                    self.is_frozen = !self.is_frozen;
                    let _ = self.cmd_tx.send(WorkerCommand::SetFrozen(self.is_frozen));
                }
                if header_out.cycle_theme {
                    self.settings.theme = match self.settings.theme {
                        ThemeId::ObsidianCockpit => ThemeId::PaperTelemetry,
                        ThemeId::PaperTelemetry => ThemeId::HighContrast,
                        ThemeId::HighContrast => ThemeId::ObsidianCockpit,
                    };
                    self.palette = ThemePalette::from_id(self.settings.theme);
                    apply_theme(ctx, &self.palette);
                    self.save_settings();
                }
                if header_out.open_settings {
                    self.settings_open = true;
                }
            });

        // Bottom Quests & Achievements Strip
        if self.settings.show_quests {
            egui::TopBottomPanel::bottom("pulsar_quests_bottom_bar")
                .frame(
                    egui::Frame::NONE
                        .fill(self.palette.bg_canvas)
                        .inner_margin(egui::Margin::symmetric(12, 6)),
                )
                .show(ctx, |ui| {
                    draw_quests_strip(
                        ui,
                        &self.palette,
                        &self.gamification.quest_tracker,
                        &self.gamification.profile,
                        &mut self.quests_expanded,
                    );
                });
        }

        // Right Side Panel: Selected App Inspector + Grouped Process Roster
        egui::SidePanel::right("pulsar_right_telemetry_panel")
            .default_width(430.0)
            .min_width(340.0)
            .frame(
                egui::Frame::NONE
                    .fill(self.palette.bg_canvas)
                    .stroke(egui::Stroke::new(1.0_f32, self.palette.border_subtle))
                    .inner_margin(egui::Margin::same(10)),
            )
            .show(ctx, |ui| {
                let selected_group = self.selected_app.as_deref().and_then(|id| {
                    self.latest_snapshot
                        .as_ref()
                        .and_then(|s| s.groups.iter().find(|g| g.id == id))
                });

                let insp_out = draw_inspector(
                    ui,
                    &self.palette,
                    &mut self.inspector_state,
                    selected_group,
                    &self.history,
                    &self.watchlist,
                    self.settings.allow_protected_override,
                );
                if let Some(app_id) = insp_out.toggle_pin {
                    self.watchlist.toggle(&app_id);
                }
                if let Some(app_id) = insp_out.terminate_app {
                    self.handle_terminate_app(&app_id);
                }

                ui.add_space(8.0);

                let roster_out = draw_process_list(
                    ui,
                    &self.palette,
                    &mut self.process_list_state,
                    self.latest_snapshot.as_ref(),
                    &self.watchlist,
                    &self.gamification.boss_hogs,
                    &self.search_query,
                    self.selected_app.as_deref(),
                );
                if let Some(app_id) = roster_out.selected_app {
                    self.selected_app = Some(app_id);
                }
                if let Some(app_id) = roster_out.toggle_pin {
                    self.watchlist.toggle(&app_id);
                }
            });

        // Central Panel: Visualization Switcher + Boss Cards + Active Visualization
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(self.palette.bg_canvas)
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ctx, |ui| {
                // View mode switcher
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for &mode in VisualizationMode::all() {
                        let active = self.viz_mode == mode;
                        let btn =
                            egui::Button::new(egui::RichText::new(mode.label()).size(12.5).color(
                                if active {
                                    self.palette.text_primary
                                } else {
                                    self.palette.text_secondary
                                },
                            ))
                            .fill(if active {
                                self.palette.accent_primary.gamma_multiply(0.22)
                            } else {
                                self.palette.bg_surface
                            })
                            .stroke(egui::Stroke::new(
                                1.0_f32,
                                if active {
                                    self.palette.accent_primary
                                } else {
                                    self.palette.border_subtle
                                },
                            ))
                            .corner_radius(egui::CornerRadius::same(6));
                        if ui.add(btn).clicked() {
                            self.viz_mode = mode;
                        }
                    }
                });

                // Top 3 Boss Cards strip
                if !self.gamification.boss_hogs.is_empty() {
                    ui.add_space(6.0);
                    let groups = self
                        .latest_snapshot
                        .as_ref()
                        .map_or(&[][..], |s| s.groups.as_slice());
                    if let Some(app_id) = draw_boss_cards(
                        ui,
                        &self.palette,
                        &self.gamification.boss_hogs,
                        groups,
                        &self.history,
                    ) {
                        self.selected_app = Some(app_id);
                    }
                }

                ui.add_space(8.0);

                match self.viz_mode {
                    VisualizationMode::OrbitalCore => {
                        let out = draw_orbital_core(
                            ui,
                            &self.palette,
                            &mut self.orbital_state,
                            self.latest_snapshot.as_ref(),
                            self.active_lens,
                            self.gamification.health_score,
                            self.gamification.current_tier(),
                            &self.gamification.boss_hogs,
                            self.selected_app.as_deref(),
                            self.settings.show_satellites,
                        );
                        if let Some(app_id) = out.selected_app {
                            self.selected_app = Some(app_id);
                        }
                    }
                    VisualizationMode::TerritoryMap => {
                        if let Some(app_id) = draw_territory_map(
                            ui,
                            &self.palette,
                            self.latest_snapshot.as_ref(),
                            self.active_lens,
                            self.selected_app.as_deref(),
                        ) {
                            self.selected_app = Some(app_id);
                        }
                    }
                    VisualizationMode::PulseTrends => {
                        draw_pulse_trends(
                            ui,
                            &self.palette,
                            &self.history,
                            self.latest_snapshot.as_ref(),
                        );
                    }
                }
            });

        // Settings Modal
        let modal_out = draw_settings_modal(
            ctx,
            &self.palette,
            &mut self.settings,
            &mut self.settings_open,
        );
        if modal_out.theme_changed {
            self.palette = ThemePalette::from_id(self.settings.theme);
            apply_theme(ctx, &self.palette);
        }
        if modal_out.tick_rate_changed {
            let _ = self
                .cmd_tx
                .send(WorkerCommand::SetTickRate(self.settings.tick_rate_ms));
        }
        if modal_out.changed {
            self.save_settings();
        }
    }
}

fn telemetry_worker_loop(
    snap_tx: &Sender<SystemSnapshot>,
    cmd_rx: &Receiver<WorkerCommand>,
    initial_tick_ms: u64,
) {
    let mut provider = SysinfoProvider::new();
    let mut tick_ms = initial_tick_ms.clamp(250, 10_000);
    let mut frozen = false;

    info!(tick_ms, "telemetry worker started");

    loop {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                WorkerCommand::SetTickRate(ms) => tick_ms = ms.clamp(250, 10_000),
                WorkerCommand::SetFrozen(f) => frozen = f,
                WorkerCommand::Shutdown => {
                    info!("telemetry worker shutting down");
                    return;
                }
            }
        }

        if !frozen {
            match provider.sample() {
                Ok(snapshot) => {
                    if snap_tx.send(snapshot).is_err() {
                        return;
                    }
                }
                Err(err) => {
                    warn!(error = %err, "telemetry sampling failed");
                }
            }
        }

        match cmd_rx.recv_timeout(Duration::from_millis(tick_ms)) {
            Ok(WorkerCommand::SetTickRate(ms)) => tick_ms = ms.clamp(250, 10_000),
            Ok(WorkerCommand::SetFrozen(f)) => frozen = f,
            Ok(WorkerCommand::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}
