//! PULSAR — Gamified, orbital-telemetry desktop task manager and visual resource monitor.

#![warn(missing_docs)]

mod ui;

use std::process::ExitCode;

use eframe::egui;
use tracing::warn;
use tracing_subscriber::EnvFilter;

use pulsar::config::ConfigManager;
use ui::PulsarApp;

fn main() -> ExitCode {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();

    let config_mgr = match ConfigManager::new() {
        Ok(mgr) => mgr,
        Err(err) => {
            warn!(error = %err, "OS config directory unavailable; using temp directory");
            ConfigManager::with_dir(std::env::temp_dir().join("pulsar"))
        }
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("PULSAR — Orbital System Telemetry")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([960.0, 620.0]),
        ..Default::default()
    };

    match eframe::run_native(
        "PULSAR",
        native_options,
        Box::new(move |cc| Ok(Box::new(PulsarApp::new(cc, config_mgr)))),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!(error = %err, "eframe exited with error");
            ExitCode::FAILURE
        }
    }
}
