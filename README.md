# PULSAR

> *See what fuels—or drains—your machine.*

**PULSAR** is a gamified, orbital-telemetry desktop task manager and visual resource monitor built in safe, panic-free Rust with `eframe`/`egui` and `sysinfo`. Instead of burying system health in dense spreadsheets, PULSAR turns live CPU, memory, disk, and process telemetry into an interactive 60 FPS cockpit with real-time health scoring, Boss Hog detection, Clean-up Quests, and strict OS process guardrails.

---

## Feature Highlights

- **Orbital Core Visualization** — Interactive concentric donut/sunburst with a capacity-true headroom track, inner nucleus (System Health Score + Load Tier), and orbiting satellite orbs representing grouped applications.
- **Territory Map** — Proportional squarified 2D treemap for comparing application memory and CPU footprints at a glance.
- **Pulse Trends** — Live rolling sparklines tracking CPU %, Memory %, and System Health Score over time.
- **System Health Score (0–100) & 5 Load Tiers** — Weighted composite health score paired with a hysteresis-stabilized 5-tier load state machine (`Zen`, `Flow`, `Charged`, `Overdrive`, `Critical`) to prevent boundary flicker.
- **Boss Hog Detection** — Automatically identifies the top 1–3 non-protected resource heavyweights (`CPU Inferno`, `Memory Titan`, `Disk Storm`) exceeding configurable CPU or memory thresholds.
- **Clean-up Quests & Session XP** — Contextual micro-quests (*Trim the Herd*, *Zen Streak*, *Watchlist Guardian*), milestone achievements (*Clean Sweep*, *Orbital Calm*), and persistent XP/level progression.
- **Critical OS Process Guardrails** — Built-in `process_guard` protection locks `PID 0`, `PID 4`, PULSAR's own PID, and critical OS processes (`System`, `Registry`, `Memory Compression`, `smss.exe`, `csrss.exe`, `wininit.exe`, `services.exe`, `lsass.exe`, `svchost.exe`, `dwm.exe`, `winlogon.exe`, `fontdrvhost.exe`) against accidental termination.
- **Themes, Lenses & Watchlist** — Switch between *Obsidian Cockpit* (default dark), *Paper Telemetry* (light), and *High Contrast* themes; filter by 5 resource lenses (`Combined`, `CPU`, `RAM`, `Disk`, `Net`); and pin priority apps to your Watchlist.

---

## Controls & Shortcuts

| Input | Action |
|---|---|
| `Ctrl+K` (`Cmd+K` on macOS) | Focus the quick process search bar |
| **Freeze / Live** button (Header) | Pause or resume live telemetry polling |
| **Lens Switcher** (Header) | Switch focus between `Combined`, `CPU`, `RAM`, `Disk`, and `Net` |
| **Mode Tabs** (Center Canvas) | Toggle between `Orbital Core`, `Territory Map`, and `Pulse Trends` |
| **Theme / Gear** buttons (Header) | Cycle visual themes or open the Settings modal |

---

## Architecture Overview

PULSAR enforces a strict separation between its **GUI-free domain core** (`src/lib.rs`) and the **`eframe`/`egui` presentation shell** (`src/main.rs` + `src/ui/`):

```text
src/
├── lib.rs              # GUI-free domain core & public API (zero egui/eframe deps)
├── main.rs             # Binary entrypoint, tracing setup, eframe launch
├── error.rs            # Typed domain errors (TelemetryError, ActionError, ConfigError)
├── config/             # UserSettings schema & TOML persistence via directories
├── telemetry/          # TelemetryProvider trait, SysinfoProvider, MockTelemetryProvider, grouping & history
├── gamification/       # Health Score, LoadTierTracker, Boss Hog detector, Quests & PlayerProfile XP
├── actions/            # ProcessController, process_guard safety layer, and Watchlist
└── ui/                 # 60 FPS eframe/egui cockpit, themes, Orbital Core, Territory Map, Pulse Trends
```

All crates compile with strict safety and reliability lints configured in `Cargo.toml`:
- `unsafe_code = "forbid"`
- `unwrap_used = "deny"`
- `expect_used = "deny"`
- `panic = "deny"`

---

## Getting Started

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (2021 edition, stable toolchain)

### Build, Test & Lint

```bash
# Build optimized release binary
cargo build --release

# Run unit and integration test suites
cargo test

# Run strict clippy checks (zero warnings policy)
cargo clippy --all-targets -- -D warnings

# Launch PULSAR
cargo run --release
```

---

## Documentation

- [Product Requirements Document (PRD)](docs/PRD.md)
- [Visual Identity & Design System](docs/VISUAL_IDENTITY.md)
- [Technical Architecture](docs/ARCHITECTURE.md)
- [Engineering Rules](RULES.md)
- [Contributing Guide](CONTRIBUTING.md)
- [Changelog](CHANGELOG.md)

---

## License

Licensed under the [MIT License](Cargo.toml).
