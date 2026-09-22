//! End-to-end integration tests for the PULSAR GUI-free domain core.

use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{DateTime, Duration, Utc};
use pulsar::actions::process_guard::is_protected_process;
use pulsar::actions::watchlist::Watchlist;
use pulsar::config::schema::UserSettings;
use pulsar::config::ConfigManager;
use pulsar::error::TelemetryError;
use pulsar::gamification::{GamificationEngine, LoadTier, QuestStatus};
use pulsar::telemetry::grouping::group_processes;
use pulsar::telemetry::{
    AppCategory, MockTelemetryProvider, ProcessSample, SystemSnapshot, TelemetryProvider,
};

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
fn multi_tick_zen_to_overdrive_boss_hog_reclaim_and_quests() -> Result<(), Box<dyn Error>> {
    let self_pid = 99_999_u32;
    let total_mem = 16 * GIB;
    let t0 = Utc::now();
    let settings = UserSettings::default();

    // Verify OS & self-process guardrails on representative processes.
    assert!(is_protected_process(0, "System Idle Process", self_pid));
    assert!(is_protected_process(4, "System", self_pid));
    assert!(is_protected_process(700, "lsass.exe", self_pid));
    assert!(is_protected_process(self_pid, "pulsar.exe", self_pid));
    assert!(!is_protected_process(2001, "chrome.exe", self_pid));

    // Pin Chrome to the user's Watchlist (case/suffix normalized).
    let mut watchlist = Watchlist::new();
    assert!(watchlist.add("Chrome.exe"));
    assert!(watchlist.contains("chrome"));
    assert_eq!(watchlist.len(), 1);

    // Tick 1: Zen baseline (low CPU, low RAM).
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

    // Tick 2: Overdrive spike with a Chrome Boss Hog and a heavy protected process.
    let tick2 = build_snapshot(
        t0 + Duration::seconds(2),
        85.0,
        12 * GIB,
        total_mem,
        vec![
            make_process(700, "lsass.exe", 40.0, 4 * GIB, 0, self_pid),
            make_process(2001, "chrome.exe", 24.0, 2600 * MIB, 0, self_pid),
            make_process(2002, "chrome.exe", 18.0, 2000 * MIB, 0, self_pid),
            make_process(1001, "code.exe", 4.0, 512 * MIB, 0, self_pid),
        ],
    );

    // Ticks 3..=6: Calm Zen recovery over 36 seconds (4 * 9s) after taming Chrome.
    let mut snapshots = vec![tick1, tick2];
    for step in 1..=4_i64 {
        snapshots.push(build_snapshot(
            t0 + Duration::seconds(2 + step * 9),
            8.0,
            2 * GIB,
            total_mem,
            vec![
                make_process(4, "System", 1.0, 200 * MIB, 0, self_pid),
                make_process(1001, "code.exe", 4.0, 400 * MIB, 0, self_pid),
            ],
        ));
    }

    let mut provider = MockTelemetryProvider::new(snapshots);
    let mut engine = GamificationEngine::new(None);

    // Tick 1 -> Zen
    let snap1 = provider.sample()?;
    engine.update(&snap1, &settings, watchlist.len());
    assert_eq!(engine.current_tier(), LoadTier::Zen);
    assert!(engine.health_score >= 80);
    assert_eq!(engine.boss_hogs, []);

    // Tick 2 -> Overdrive + Boss Hog (Chrome flagged, protected lsass.exe excluded).
    let snap2 = provider.sample()?;
    engine.update(&snap2, &settings, watchlist.len());
    assert_eq!(engine.current_tier(), LoadTier::Overdrive);
    assert_ne!(engine.boss_hogs, []);
    assert_eq!(engine.boss_hogs[0].app_name, "Chrome");
    assert_eq!(engine.boss_hogs[0].category, AppCategory::Browser);
    assert!(engine.boss_hogs.iter().all(|b| b.app_name != "Lsass"));

    // User reclaims Chrome's RAM & CPU.
    let chrome_group = snap2
        .groups
        .iter()
        .find(|g| g.id == "chrome")
        .ok_or("expected chrome group in tick 2")?;
    engine.record_process_reclaimed(chrome_group.total_memory_bytes, chrome_group.total_cpu_pct);
    assert_eq!(engine.profile.bosses_tamed, 1);
    assert!(engine.profile.xp >= 25);

    // Ticks 3..=6 -> Recover to Zen, complete Trim the Herd, Watchlist Guardian, and Zen Streak.
    while provider.remaining() > 0 {
        let snap = provider.sample()?;
        engine.update(&snap, &settings, watchlist.len());
    }
    assert_eq!(engine.current_tier(), LoadTier::Zen);
    assert_eq!(engine.boss_hogs, []);

    // All three default quests should now be completed (120 + 100 + 75 = 295 XP) + 25 reclaim XP = 320 XP.
    assert!(engine
        .quest_tracker
        .quests
        .iter()
        .all(|q| q.status == QuestStatus::Completed));
    assert_eq!(engine.profile.xp, 320);
    assert!(engine.profile.level >= 2);
    assert!(engine
        .quest_tracker
        .achievements
        .iter()
        .any(|a| a.id == "first_reclaim" && a.unlocked));

    // Exhausted provider returns NoMoreSamples.
    let exhausted = provider.sample();
    assert!(matches!(exhausted, Err(TelemetryError::NoMoreSamples)));

    Ok(())
}

#[test]
fn settings_and_profile_persistence_affect_boss_detection() -> Result<(), Box<dyn Error>> {
    let dir = temp_dir("persist");
    let config_mgr = ConfigManager::with_dir(&dir);

    let custom_settings = UserSettings {
        boss_cpu_threshold_pct: 15.0,
        boss_mem_threshold_pct: 10.0,
        ..UserSettings::default()
    };
    config_mgr.save(&custom_settings)?;
    let loaded_settings = config_mgr.load();
    assert_eq!(loaded_settings, custom_settings);

    let total_mem = 16 * GIB;
    let snap = build_snapshot(
        Utc::now(),
        35.0,
        4 * GIB,
        total_mem,
        vec![make_process(3001, "node.exe", 18.0, 512 * MIB, 0, 99_999)],
    );

    // With custom 15% CPU threshold, Node is flagged; with default 25% it would not be.
    let state_path = config_mgr.state_path();
    {
        let mut engine = GamificationEngine::new(Some(state_path.clone()));
        engine.update(&snap, &loaded_settings, 0);
        assert_eq!(engine.boss_hogs.len(), 1);
        assert_eq!(engine.boss_hogs[0].app_name, "Node");

        engine.record_process_reclaimed(512 * MIB, 18.0);
    }

    // Reloading GamificationEngine from state.json restores XP and bosses_tamed.
    let reloaded = GamificationEngine::new(Some(state_path));
    assert_eq!(reloaded.profile.xp, 25);
    assert_eq!(reloaded.profile.bosses_tamed, 1);

    let _ = fs::remove_dir_all(&dir);
    Ok(())
}
