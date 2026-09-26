//! End-to-end integration tests for the PULSAR GUI-free domain core.

use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Duration, Utc};
use pulsar::actions::process_guard::is_protected_process;
use pulsar::actions::watchlist::Watchlist;
use pulsar::config::schema::{ResourceLens, ThemeId, UserSettings};
use pulsar::config::ConfigManager;
use pulsar::diagnostics::{
    lookup_process_info, scan_background_candidates, DiagnosticsEngine, OptimizationMode,
    SafetyAdvice, SystemStatus,
};
use pulsar::error::TelemetryError;
use pulsar::telemetry::grouping::group_processes;
use pulsar::telemetry::{MockTelemetryProvider, ProcessSample, SystemSnapshot, TelemetryProvider};

const GIB: u64 = 1024 * 1024 * 1024;
const MIB: u64 = 1024 * 1024;

fn make_process(
    pid: u32,
    name: &str,
    cpu_pct: f32,
    memory_bytes: u64,
    disk_read_bps: u64,
    self_pid: u32,
) -> ProcessSample {
    ProcessSample {
        pid,
        name: name.to_string(),
        exe_path: None,
        cpu_pct,
        memory_bytes,
        disk_read_bps,
        disk_write_bps: 0,
        status: "Run".to_string(),
        category: pulsar::telemetry::classify_app(name),
        is_protected: is_protected_process(pid, name, self_pid),
    }
}

fn build_snapshot(
    timestamp: DateTime<Utc>,
    total_cpu_pct: f32,
    used_memory_bytes: u64,
    total_memory_bytes: u64,
    processes: Vec<ProcessSample>,
) -> SystemSnapshot {
    let groups = group_processes(&processes, total_memory_bytes);
    SystemSnapshot {
        timestamp,
        total_cpu_pct,
        total_memory_bytes,
        used_memory_bytes,
        total_swap_bytes: 4 * GIB,
        used_swap_bytes: 0,
        cpu_cores: 8,
        host_name: "pulsar-qa-host".to_string(),
        os_version: "Windows 11".to_string(),
        groups,
        processes,
    }
}

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    std::env::temp_dir().join(format!("pulsar_it_{label}_{nanos}"))
}

#[test]
fn multi_tick_optimal_to_high_load_spike_reclaim_and_recovery() -> Result<(), Box<dyn Error>> {
    let self_pid = 99_999_u32;
    let total_mem = 16 * GIB;
    let t0 = Utc::now();
    let settings = UserSettings::default();

    // Verify OS & self-process guardrails on representative processes.
    assert!(is_protected_process(0, "System Idle Process", self_pid));
    assert!(is_protected_process(4, "System", self_pid));
    assert!(is_protected_process(700, "lsass.exe", self_pid));
    assert!(is_protected_process(self_pid, "pulsar.exe", self_pid));
    assert!(!is_protected_process(2001, "onedrive.exe", self_pid));

    // Pin Chrome to the user's Watchlist (case/suffix normalized).
    let mut watchlist = Watchlist::new();
    assert!(watchlist.add("Chrome.exe"));
    assert!(watchlist.contains("chrome"));
    assert_eq!(watchlist.len(), 1);

    // Tick 1: Optimal baseline (low CPU, low RAM).
    let tick1 = build_snapshot(
        t0,
        10.0,
        3 * GIB,
        total_mem,
        vec![
            make_process(4, "System", 1.0, 200 * MIB, 0, self_pid),
            make_process(1001, "code.exe", 5.0, 512 * MIB, 0, self_pid),
        ],
    );

    // Tick 2: HighLoad spike with CPU/RAM alerts, background bloat, and a heavy protected process.
    let tick2 = build_snapshot(
        t0 + Duration::seconds(2),
        85.0,
        14 * GIB,
        total_mem,
        vec![
            make_process(700, "lsass.exe", 40.0, 4 * GIB, 0, self_pid),
            make_process(2001, "onedrive.exe", 1.0, 240 * MIB, 0, self_pid),
            make_process(2002, "chrome.exe", 1.5, 600 * MIB, 0, self_pid),
            make_process(1001, "code.exe", 4.0, 512 * MIB, 0, self_pid),
        ],
    );

    // Tick 3: Calm recovery well below the hysteresis deadband (< 21% composite load).
    let tick3 = build_snapshot(
        t0 + Duration::seconds(10),
        8.0,
        2 * GIB,
        total_mem,
        vec![
            make_process(4, "System", 1.0, 200 * MIB, 0, self_pid),
            make_process(1001, "code.exe", 4.0, 400 * MIB, 0, self_pid),
        ],
    );

    let mut provider = MockTelemetryProvider::new(vec![tick1, tick2, tick3]);
    let mut engine = DiagnosticsEngine::new(
        settings.default_mode,
        settings.cpu_alert_threshold_pct,
        settings.mem_alert_threshold_pct,
    );

    // Tick 1 -> Optimal
    let snap1 = provider.sample()?;
    engine.update(&snap1);
    assert_eq!(engine.current_status(), SystemStatus::Optimal);
    assert!(engine.health_score >= 85);
    assert!(engine.status_summary.contains("smoothly"));
    assert_eq!(engine.spike_log.len(), 0);
    assert_eq!(engine.candidates, []);

    // Tick 2 -> HighLoad + SpikeLog + BloatCandidates (lsass.exe excluded).
    let snap2 = provider.sample()?;
    engine.update(&snap2);
    assert_eq!(engine.current_status(), SystemStatus::HighLoad);
    assert!(engine.health_score < 30);
    assert!(engine.spike_log.len() >= 2);
    assert!(engine
        .spike_log
        .events()
        .iter()
        .any(|e| e.app_name == "System" && e.metric == "CPU"));
    assert!(engine
        .spike_log
        .events()
        .iter()
        .any(|e| e.app_name == "System" && e.metric == "RAM"));

    let scanned = scan_background_candidates(&snap2, OptimizationMode::Balanced);
    assert_eq!(engine.candidates, scanned);
    assert_ne!(engine.candidates, []);
    assert!(engine.candidates.iter().all(|c| c.group_id != "lsass"));
    assert!(engine.candidates.iter().any(|c| c.group_id == "onedrive"));
    assert!(engine.candidates.iter().any(|c| c.group_id == "chrome"));

    // User reclaims all detected bloat candidates.
    let reclaim_bytes: u64 = engine.candidates.iter().map(|c| c.memory_bytes).sum();
    let reclaim_count = engine.candidates.len() as u64;
    engine.record_reclaimed(reclaim_bytes, reclaim_count);
    assert_eq!(engine.reclaimed_ram_bytes, reclaim_bytes);
    assert_eq!(engine.closed_process_count, reclaim_count);

    // Tick 3 -> Recovery back to Optimal.
    let snap3 = provider.sample()?;
    engine.update(&snap3);
    assert_eq!(engine.current_status(), SystemStatus::Optimal);
    assert!(engine.health_score >= 85);
    assert_eq!(engine.candidates, []);

    // Exhausted provider returns NoMoreSamples.
    let exhausted = provider.sample();
    assert!(matches!(exhausted, Err(TelemetryError::NoMoreSamples)));

    Ok(())
}

#[test]
fn process_kb_lookup_and_config_toml_roundtrip() -> Result<(), Box<dyn Error>> {
    // Process knowledge base lookups (case-insensitive and .exe-normalized).
    let lsass = lookup_process_info("lsass.exe").ok_or("expected lsass in process_kb")?;
    assert_eq!(lsass.safety, SafetyAdvice::SystemCritical);
    assert_eq!(lsass.friendly_name, "Local Security Authority");

    let lsass_upper = lookup_process_info("LSASS").ok_or("expected LSASS in process_kb")?;
    assert_eq!(lsass_upper, lsass);

    let explorer = lookup_process_info("explorer.exe").ok_or("expected explorer in process_kb")?;
    assert_eq!(explorer.safety, SafetyAdvice::CautionClose);

    let spotify = lookup_process_info("spotify.exe").ok_or("expected spotify in process_kb")?;
    assert_eq!(spotify.safety, SafetyAdvice::SafeToClose);

    assert_eq!(lookup_process_info("nonexistent_custom_app_xyz.exe"), None);

    // ConfigManager / UserSettings TOML roundtrip.
    let dir = temp_dir("config_roundtrip");
    let config_mgr = ConfigManager::with_dir(&dir);

    let custom_settings = UserSettings {
        tick_rate_ms: 500,
        theme: ThemeId::PaperTelemetry,
        default_lens: ResourceLens::Memory,
        show_satellites: false,
        default_mode: OptimizationMode::WorkFocus,
        cpu_alert_threshold_pct: 60.0,
        mem_alert_threshold_pct: 80.0,
        allow_protected_override: false,
    };
    config_mgr.save(&custom_settings)?;

    let loaded_settings = config_mgr.load();
    assert_eq!(loaded_settings, custom_settings);

    let engine = DiagnosticsEngine::new(
        loaded_settings.default_mode,
        loaded_settings.cpu_alert_threshold_pct,
        loaded_settings.mem_alert_threshold_pct,
    );
    assert_eq!(engine.active_mode, OptimizationMode::WorkFocus);

    let _ = fs::remove_dir_all(&dir);
    Ok(())
}
