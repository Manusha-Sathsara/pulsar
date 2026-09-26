//! PULSAR `eframe` + `egui` desktop UI layer.

pub mod core_chart;
pub mod header;
pub mod inspector;
pub mod optimizer_view;
pub mod overview;
pub mod performance;
pub mod process_list;
pub mod settings_view;
pub mod sidebar;
pub mod territory_map;
pub mod theme;

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use eframe::egui;
use tracing::{info, warn};

use pulsar::actions::{ProcessController, SysinfoProcessController, Watchlist};
use pulsar::config::{ConfigManager, ResourceLens, ThemeId, UserSettings, VisualizationMode};
use pulsar::diagnostics::DiagnosticsEngine;
use pulsar::telemetry::{SysinfoProvider, SystemSnapshot, TelemetryProvider};

use core_chart::{build_orbital_slices, draw_orbital_core, draw_slices_legend, OrbitalCoreState};
use header::draw_header;
use inspector::{draw_inspector, InspectorState};
use optimizer_view::{draw_optimizer_view, OptimizerViewState};
use overview::draw_overview;
use performance::draw_performance;
use process_list::{draw_process_list, ProcessListState};
use settings_view::draw_settings_view;
use sidebar::{draw_sidebar, NavSection, SIDEBAR_WIDTH};
use territory_map::{draw_pulse_trends, draw_territory_map, TelemetryHistory};
use theme::{apply_theme, format_bytes, ThemePalette};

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
    active_section: NavSection,
    active_lens: ResourceLens,
    overview_breakdown_lens: ResourceLens,
    viz_mode: VisualizationMode,
    diagnostics: DiagnosticsEngine,
    watchlist: Watchlist,
    process_controller: SysinfoProcessController,
    latest_snapshot: Option<SystemSnapshot>,
    history: TelemetryHistory,
    selected_app: Option<String>,
    search_query: String,
    is_frozen: bool,
    orbital_state: OrbitalCoreState,
    process_list_state: ProcessListState,
    inspector_state: InspectorState,
    optimizer_state: OptimizerViewState,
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

        let diagnostics = DiagnosticsEngine::new(
            settings.default_mode,
            settings.cpu_alert_threshold_pct,
            settings.mem_alert_threshold_pct,
        );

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
            active_section: NavSection::Overview,
            active_lens,
            overview_breakdown_lens: ResourceLens::Memory,
            viz_mode: VisualizationMode::OrbitalCore,
            diagnostics,
            watchlist: Watchlist::new(),
            process_controller: SysinfoProcessController::new(),
            latest_snapshot: None,
            history: TelemetryHistory::new(),
            selected_app: None,
            search_query: String::new(),
            is_frozen: false,
            orbital_state: OrbitalCoreState::default(),
            process_list_state: ProcessListState::default(),
            inspector_state: InspectorState::default(),
            optimizer_state: OptimizerViewState::default(),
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
            self.diagnostics.update(&snap);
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
                self.diagnostics
                    .record_reclaimed(group.total_memory_bytes, count as u64);
                self.inspector_state.last_action_status = Some((
                    format!(
                        "Ended {count} process(es) in {} (freed {})",
                        group.display_name,
                        format_bytes(group.total_memory_bytes)
                    ),
                    true,
                ));
            }
            Err(err) => {
                self.inspector_state.last_action_status = Some((err.to_string(), false));
            }
        }
    }

    fn handle_batch_close(&mut self, group_ids: &[String]) {
        let Some(snap) = self.latest_snapshot.clone() else {
            return;
        };

        let mut total_procs = 0_u64;
        let mut total_bytes = 0_u64;
        let mut errors = Vec::new();

        for id in group_ids {
            if let Some(group) = snap.groups.iter().find(|g| g.id == *id) {
                match self
                    .process_controller
                    .terminate_group(group, self.settings.allow_protected_override)
                {
                    Ok(count) => {
                        total_procs = total_procs.saturating_add(count as u64);
                        total_bytes = total_bytes.saturating_add(group.total_memory_bytes);
                        self.optimizer_state.selection_overrides.remove(id);
                    }
                    Err(err) => errors.push(format!("{}: {err}", group.display_name)),
                }
            }
        }

        if total_procs > 0 {
            self.diagnostics.record_reclaimed(total_bytes, total_procs);
        }

        if errors.is_empty() && total_procs > 0 {
            self.optimizer_state.status_message = Some((
                format!(
                    "Closed {total_procs} process(es) and freed {}.",
                    format_bytes(total_bytes)
                ),
                true,
            ));
        } else if !errors.is_empty() {
            self.optimizer_state.status_message = Some((errors.join("; "), false));
        }
    }

    fn draw_resource_map(&mut self, ui: &mut egui::Ui) {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 10.0;

            // Top controls: Resource Lens + Visualization Mode
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;

                for &lens in ResourceLens::all() {
                    let active = self.active_lens == lens;
                    let btn =
                        egui::Button::new(egui::RichText::new(lens.label()).size(12.0).color(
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
                    if ui.add(btn).clicked() && !active {
                        self.active_lens = lens;
                        self.settings.default_lens = lens;
                        self.save_settings();
                    }
                }

                ui.separator();

                for &mode in VisualizationMode::all() {
                    let active = self.viz_mode == mode;
                    let label = match mode {
                        VisualizationMode::OrbitalCore => "Pie Breakdown",
                        VisualizationMode::TerritoryMap => "Territory Map",
                        VisualizationMode::PulseTrends => "Pulse Trends",
                    };
                    let btn =
                        egui::Button::new(egui::RichText::new(label).size(12.0).color(if active {
                            self.palette.text_primary
                        } else {
                            self.palette.text_secondary
                        }))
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

            match self.viz_mode {
                VisualizationMode::OrbitalCore | VisualizationMode::TerritoryMap => {
                    let avail_w = ui.available_width();
                    let gap = 12.0;
                    let legend_w = (avail_w * 0.34).clamp(220.0, 320.0);
                    let chart_w = (avail_w - gap - legend_w).max(240.0);
                    let content_h = ui.available_height().max(280.0);

                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = gap;

                        ui.allocate_ui_with_layout(
                            egui::vec2(chart_w, content_h),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                if self.viz_mode == VisualizationMode::OrbitalCore {
                                    let out = draw_orbital_core(
                                        ui,
                                        &self.palette,
                                        &mut self.orbital_state,
                                        self.latest_snapshot.as_ref(),
                                        self.active_lens,
                                        self.diagnostics.health_score,
                                        self.diagnostics.current_status(),
                                        self.selected_app.as_deref(),
                                        self.settings.show_satellites,
                                    );
                                    if let Some(app_id) = out.selected_app {
                                        self.selected_app = Some(app_id);
                                    }
                                } else if let Some(app_id) = draw_territory_map(
                                    ui,
                                    &self.palette,
                                    self.latest_snapshot.as_ref(),
                                    self.active_lens,
                                    self.selected_app.as_deref(),
                                ) {
                                    self.selected_app = Some(app_id);
                                }
                            },
                        );

                        // Clean Side Legend Panel
                        ui.allocate_ui_with_layout(
                            egui::vec2(legend_w, content_h),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                if let Some(snap) = &self.latest_snapshot {
                                    let (slices, occupied, _) = build_orbital_slices(
                                        snap,
                                        self.active_lens,
                                        self.orbital_state.grouping,
                                        self.orbital_state.drill_down_app.as_deref(),
                                    );
                                    if let Some(app_id) = draw_slices_legend(
                                        ui,
                                        &self.palette,
                                        &slices,
                                        occupied,
                                        self.selected_app.as_deref(),
                                    ) {
                                        self.selected_app = Some(app_id);
                                    }
                                }
                            },
                        );
                    });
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
    }
}

impl Drop for PulsarApp {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(WorkerCommand::Shutdown);
        if let Some(handle) = self.worker_handle.take() {
            let _ = handle.join();
        }
    }
}

impl eframe::App for PulsarApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_snapshots();

        // 1. Fixed 196px Left Navigation Sidebar
        egui::SidePanel::left("pulsar_left_sidebar")
            .exact_width(SIDEBAR_WIDTH)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(self.palette.bg_sidebar)
                    .stroke(egui::Stroke::new(1.0_f32, self.palette.border_subtle))
                    .inner_margin(egui::Margin::same(12)),
            )
            .show(ctx, |ui| {
                if let Some(next) = draw_sidebar(
                    ui,
                    &self.palette,
                    self.active_section,
                    self.diagnostics.current_status(),
                    self.diagnostics.health_score,
                    self.diagnostics.reclaimed_ram_bytes,
                    self.diagnostics.candidates.len(),
                ) {
                    self.active_section = next;
                }
            });

        // 2. Clean 48px Top Header Bar
        egui::TopBottomPanel::top("pulsar_top_header")
            .exact_height(48.0)
            .frame(
                egui::Frame::NONE
                    .fill(self.palette.bg_surface)
                    .stroke(egui::Stroke::new(1.0_f32, self.palette.border_subtle))
                    .inner_margin(egui::Margin::symmetric(14, 4)),
            )
            .show(ctx, |ui| {
                let header_out = draw_header(
                    ui,
                    &self.palette,
                    self.active_section,
                    self.latest_snapshot.as_ref(),
                    self.settings.theme,
                    &mut self.search_query,
                    self.settings.tick_rate_ms,
                    self.is_frozen,
                );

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
            });

        // 3. Right Inspector Drawer (only shown when an app is selected)
        if self.selected_app.is_some() {
            egui::SidePanel::right("pulsar_inspector_drawer")
                .default_width(340.0)
                .min_width(290.0)
                .max_width(420.0)
                .frame(
                    egui::Frame::NONE
                        .fill(self.palette.bg_canvas)
                        .stroke(egui::Stroke::new(1.0_f32, self.palette.border_subtle))
                        .inner_margin(egui::Margin::same(12)),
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

                    if insp_out.close_drawer {
                        self.selected_app = None;
                    }
                    if let Some(app_id) = insp_out.toggle_pin {
                        self.watchlist.toggle(&app_id);
                    }
                    if let Some(app_id) = insp_out.terminate_app {
                        self.handle_terminate_app(&app_id);
                    }
                });
        }

        // 4. Central Content Area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(self.palette.bg_canvas)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| match self.active_section {
                NavSection::Overview => {
                    let out = draw_overview(
                        ui,
                        &self.palette,
                        self.latest_snapshot.as_ref(),
                        &self.diagnostics,
                        self.overview_breakdown_lens,
                    );
                    if out.go_to_optimizer {
                        self.active_section = NavSection::Optimizer;
                    }
                    if let Some(mode) = out.new_mode {
                        self.diagnostics.active_mode = mode;
                        self.settings.default_mode = mode;
                        if let Some(snap) = &self.latest_snapshot {
                            self.diagnostics.update(snap);
                        }
                        self.save_settings();
                    }
                    if let Some(app_id) = out.inspect_app {
                        self.selected_app = Some(app_id);
                    }
                    if let Some(app_id) = out.end_app {
                        self.selected_app = Some(app_id.clone());
                        self.inspector_state.pending_terminate_app = Some(app_id);
                    }
                    if let Some(lens) = out.new_breakdown_lens {
                        self.overview_breakdown_lens = lens;
                    }
                }
                NavSection::ResourceMap => {
                    self.draw_resource_map(ui);
                }
                NavSection::Processes => {
                    let roster_out = draw_process_list(
                        ui,
                        &self.palette,
                        &mut self.process_list_state,
                        self.latest_snapshot.as_ref(),
                        &self.watchlist,
                        &self.search_query,
                        self.selected_app.as_deref(),
                    );
                    if let Some(app_id) = roster_out.selected_app {
                        self.selected_app = Some(app_id);
                    }
                    if let Some(app_id) = roster_out.toggle_pin {
                        self.watchlist.toggle(&app_id);
                    }
                }
                NavSection::Performance => {
                    draw_performance(
                        ui,
                        &self.palette,
                        &self.history,
                        self.latest_snapshot.as_ref(),
                        &mut self.diagnostics.spike_log,
                    );
                }
                NavSection::Optimizer => {
                    let opt_out = draw_optimizer_view(
                        ui,
                        &self.palette,
                        &mut self.optimizer_state,
                        self.diagnostics.active_mode,
                        &self.diagnostics.candidates,
                        self.latest_snapshot.as_ref(),
                        &self.watchlist,
                        self.diagnostics.reclaimed_ram_bytes,
                        self.diagnostics.closed_process_count,
                    );
                    if let Some(mode) = opt_out.new_mode {
                        self.diagnostics.active_mode = mode;
                        self.settings.default_mode = mode;
                        if let Some(snap) = &self.latest_snapshot {
                            self.diagnostics.update(snap);
                        }
                        self.save_settings();
                    }
                    if !opt_out.close_selected_groups.is_empty() {
                        self.handle_batch_close(&opt_out.close_selected_groups);
                    }
                    if let Some(app_id) = opt_out.inspect_app {
                        self.selected_app = Some(app_id);
                    }
                    if let Some(app_id) = opt_out.unpin_app {
                        self.watchlist.toggle(&app_id);
                    }
                }
                NavSection::Settings => {
                    let prev_theme = self.settings.theme;
                    let prev_tick = self.settings.tick_rate_ms;
                    let prev_cpu_thr = self.settings.cpu_alert_threshold_pct;
                    let prev_mem_thr = self.settings.mem_alert_threshold_pct;

                    if draw_settings_view(ui, &self.palette, &mut self.settings) {
                        if self.settings.theme != prev_theme {
                            self.palette = ThemePalette::from_id(self.settings.theme);
                            apply_theme(ctx, &self.palette);
                        }
                        if self.settings.tick_rate_ms != prev_tick {
                            let _ = self
                                .cmd_tx
                                .send(WorkerCommand::SetTickRate(self.settings.tick_rate_ms));
                        }
                        if (self.settings.cpu_alert_threshold_pct - prev_cpu_thr).abs()
                            > f32::EPSILON
                            || (self.settings.mem_alert_threshold_pct - prev_mem_thr).abs()
                                > f32::EPSILON
                        {
                            self.diagnostics.spike_log.set_thresholds(
                                self.settings.cpu_alert_threshold_pct,
                                self.settings.mem_alert_threshold_pct,
                            );
                        }
                        self.save_settings();
                    }
                }
            });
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
