# Changelog

All notable changes to **PULSAR** are documented in this file.  
This project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html) and [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

---

## [0.4.0] — 2026-09-26

### Added
- **Theme System:** Added *Paper Telemetry* (light) and *High-Contrast* accessibility themes alongside the default *Obsidian Cockpit* dark theme.
- **Persistent Settings:** User theme selection, polling interval, and UI preferences persisted locally via `directories` and `toml`.
- **Documentation Suite:** Added `docs/PRD.md`, `docs/VISUAL_IDENTITY.md`, `docs/ARCHITECTURE.md`, `CONTRIBUTING.md`, and `RULES.md`.

### Changed
- Refined `tabular-nums` alignment across all live telemetry counters, process tables, and trend readouts.
- Improved 60 FPS visual interpolation smoothing when switching between visualization modes.

---

## [0.3.0] — 2026-09-19

### Added
- **Territory Map View:** Proportional 2D spatial treemap view for comparing process memory and CPU footprints.
- **Pulse Trends View:** Rolling time-series charts for CPU %, Memory %, and System Health Score.
- **Clean-up Quests & Session XP:** Contextual micro-quests, Boss resolution tracking, and Session XP progression.
- **Process Management & `ProcessGuard`:** Safe process inspection and termination with strict protection for `PID 0`, `PID 4`, self-PID, and critical Windows OS services (`System`, `csrss.exe`, `lsass.exe`, `smss.exe`, `wininit.exe`, `services.exe`, `winlogon.exe`).

---

## [0.2.0] — 2026-09-12

### Added
- **Interactive Orbital Core:** Concentric radial visualization with Inner Nucleus (Health Score + Load Tier), CPU Pulse Ring, and 10-slice colorblind-considerate Process Territory Ring with hover tooltips.
- **GamificationEngine:** Composite System Health Score (`0–100`), 5 Load Tiers (`Zen`, `Flow`, `Charged`, `Overdrive`, `Critical`) with hysteresis, and **Resource Boss** detection.
- **Decoupled Telemetry Worker:** Background `sysinfo` polling thread feeding the 60 FPS `eframe`/`egui` UI loop via non-blocking snapshots.

---

## [0.1.0] — 2026-09-04

### Added
- Initial project scaffold with strict panic-free lints (`unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"`).
- GUI-free domain core (`lib.rs`) separated from the `eframe` binary entrypoint (`main.rs`).
- `TelemetryProvider` trait, `SysinfoTelemetryProvider` implementation, and `MockTelemetryProvider` for deterministic testing.
