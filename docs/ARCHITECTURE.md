# PULSAR — Technical Architecture

This document describes the software architecture, module boundaries, concurrency model, and safety invariants of **PULSAR**.

---

## 1. Architectural Principles

1. **GUI-Free Domain Core (`lib.rs`)**: All business logic—configuration, telemetry abstraction, gamification state machine, and process safety guards—lives in `pulsar` library modules with **zero dependency** on `egui` or `eframe`.
2. **Binary Shell (`main.rs` + `ui/`)**: The executable crate initializes tracing, loads persisted configuration, spawns the background telemetry worker, and runs the `eframe` 60 FPS render loop.
3. **Panic-Free & Safe Rust**: `unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, and `panic = "deny"` are enforced at compile time via `Cargo.toml`.

---

## 2. Module Structure

```text
src/
├── lib.rs                  # Public library root & re-exports (no egui/eframe)
├── main.rs                 # Binary entrypoint, tracing init, eframe launch
├── config/                 # Persistent user settings (TOML/JSON via directories)
├── telemetry/              # TelemetryProvider trait, sysinfo impl, MockTelemetryProvider
├── gamification/           # Health Score, 5 Load Tiers (hysteresis), Bosses, Quests, XP
├── actions/                # ProcessGuard safety layer & OS termination actions
└── ui/                     # eframe/egui presentation layer, themes, Orbital Core, charts
```

---

## 3. Key Subsystems

### 3.1 `TelemetryProvider` Trait (`src/telemetry/`)
All system metrics flow through a clean trait boundary:

- **Production Implementation (`SysinfoTelemetryProvider`):** Wraps `sysinfo::System` to sample global CPU usage, physical memory (used/total), and running processes (PID, parent PID, name, CPU %, memory bytes, executable path, status).
- **Test Implementation (`MockTelemetryProvider`):** Supplies deterministic, scripted `TelemetrySnapshot` sequences for unit and integration testing of health scoring, hysteresis, Resource Boss detection, and Clean-up Quests without touching the host OS.

### 3.2 `GamificationEngine` State Machine (`src/gamification/`)
The `GamificationEngine` consumes each `TelemetrySnapshot` and produces a `GamificationState`:

1. **System Health Score (`0–100`):** Weighted composite of CPU headroom, RAM headroom, and active Resource Boss penalties.
2. **5-Tier Load State Machine with Hysteresis:**
   - Tiers: `Zen` (`85–100`), `Flow` (`65–84`), `Charged` (`45–64`), `Overdrive` (`25–44`), `Critical` (`0–24`).
   - **Hysteresis:** Tier transitions apply a deadband / consecutive-sample confirmation window so brief single-frame spikes near a boundary (e.g., `84 ↔ 85`) do not cause rapid tier oscillation.
3. **Resource Boss Detector:** Identifies processes exceeding sustained CPU or memory thresholds (`CpuBoss`, `MemoryBoss`, `DualBoss`).
4. **Clean-up Quests & Session XP:** Generates contextual quests based on current Load Tier and active Bosses, tracks completion, and accumulates Session XP and reclaimed memory metrics.

### 3.3 `ProcessGuard` Safety Layer (`src/actions/`)
Every process control request passes through `ProcessGuard` before any OS signal is issued:

- **Hard-Blocked Targets:**
  - `PID 0` (System Idle Process) and `PID 4` (Windows System Kernel)
  - PULSAR's own process ID (`std::process::id()`)
  - Critical OS process names (case-insensitive): `System`, `csrss.exe`, `lsass.exe`, `smss.exe`, `wininit.exe`, `services.exe`, `winlogon.exe`
- **Typed Error Handling:** Attempts to terminate a protected process return a structured `ActionError::ProtectedProcess` via `thiserror`, surfaced cleanly in the UI.

---

## 4. Concurrency & 60 FPS UI Loop

PULSAR decouples slow OS polling from smooth 60 FPS rendering:

```text
┌───────────────────────────┐         mpsc / watch channel        ┌──────────────────────────────┐
│  Telemetry Worker Thread  │ ─── TelemetrySnapshot (every ~1s) ─▶│  UI Thread (eframe @ 60 FPS) │
│  (sysinfo::System)        │                                     │  1. Drain latest snapshot    │
└───────────────────────────┘                                     │  2. Step GamificationEngine  │
                                                                  │  3. Interpolate visual state │
                                                                  │  4. Paint Orbital Core / UI  │
                                                                  └──────────────────────────────┘
```

- **Worker Thread:** Sleeps for the configured polling interval (default `1000ms`), refreshes `sysinfo`, builds an immutable `TelemetrySnapshot`, and sends it over a non-blocking channel. It exits cleanly when the UI drops the receiver on shutdown.
- **UI Thread:** Never blocks on `sysinfo` refreshes. On each `eframe::App::update` tick, it drains any newly arrived snapshots, advances `GamificationEngine`, smoothly interpolates displayed angles/scores/colors (`lerp` / exponential smoothing), and renders the frame.
