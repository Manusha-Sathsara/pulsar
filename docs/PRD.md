# PULSAR — Product Requirements Document (PRD)

> **"See what fuels—or drains—your machine."**

**Product Name:** PULSAR  
**Version:** 0.4.0  
**Status:** Active Development (Release Candidate)  
**Author:** Manusha Sathsara Jayasinghe  
**Platform:** Desktop (Windows primary; cross-platform Rust/egui architecture)  

---

## 1. Executive Summary & Vision

Traditional operating system task managers present system load as dense, anxiety-inducing spreadsheets of raw PIDs, percentages, and flat sparklines. While accurate for systems engineers, they fail to answer the most common user question in under three seconds: *"Why is my machine loud or sluggish right now, and what can I safely do about it?"*

**PULSAR** reimagines the desktop task manager as an **Orbital Telemetry** cockpit—combining high-precision, real-time OS telemetry with calm, meaningful gamification. Instead of drowning users in numbers, PULSAR transforms CPU, memory, and process activity into a living, concentric **Orbital Core**, surfaces heavy resource consumers as **Resource Bosses**, guides safe cleanup via **Clean-up Quests** & **Session XP**, and enforces strict **Critical OS Safeguards** so users can act with confidence.

---

## 2. Target Personas

### 2.1 The Flow-State Developer ("Dev")
- **Context:** Runs IDEs, Docker containers, language servers, local databases, and 40+ browser tabs simultaneously.
- **Pain Points:** Sudden fan spin-up, unexplained RAM pressure, runaway build daemons or orphaned `node`/`cargo` processes.
- **Needs:** Instant visual attribution of top memory/CPU hogs, keyboard-accessible process search, safe process termination, and historical pulse trends without switching away from work for long.

### 2.2 The Creative / Power Multitasker ("Creator")
- **Context:** Works in video/audio/design tools while streaming, chatting, or browsing.
- **Pain Points:** Intimidated by raw OS task managers; afraid of accidentally killing a critical system process and crashing Windows.
- **Needs:** Plain-language health status ("Zen" vs "Overdrive"), clear visual territory proportions, guided **Clean-up Quests**, and guaranteed protection against terminating critical OS services.

### 2.3 The Performance Minimalist ("Tuner")
- **Context:** Gamers, laptop battery-life optimizers, and hardware enthusiasts who keep a monitor open on a secondary display.
- **Pain Points:** Heavy Electron-based monitors that themselves consume 300+ MB of RAM; garish "gamer RGB" UIs that cause eye fatigue.
- **Needs:** Native Rust binary with minimal CPU/RAM footprint, high-contrast *Obsidian Cockpit* dark theme, `tabular-nums` precision, and zero-flicker 60 FPS interpolated telemetry.

---

## 3. Core Product Features

### 3.1 Visualization Modes

PULSAR provides three primary telemetry views accessible from the cockpit navigation:

1. **Interactive Orbital Core (Default View)**
   - A concentric radial visualization where:
     - **Inner Nucleus** displays the **System Health Score (0–100)** and active **Load Tier** badge.
     - **Inner Ring** represents aggregate CPU utilization and core activity pulse.
     - **Outer Segmented Ring** renders the top N (up to 10) process groups/processes as proportional arcs using the 10-slice colorblind-considerate palette, with an aggregated "Other" arc for long-tail processes.
   - **Interactivity:** Hovering any orbital slice highlights the process, displays an immediate telemetry tooltip (Name, PID count/PID, CPU %, RAM MB/GB, Boss status), and clicking selects it in the Process Inspector / Action Drawer.

2. **Territory Map**
   - A proportional 2D treemap / spatial territory view allocating screen area by weighted resource footprint (RAM / CPU toggleable).
   - Enables rapid visual comparison of memory fragmentation (e.g., 12 browser helper processes grouped or individual) vs. monolithic workloads.

3. **Pulse Trends**
   - Rolling time-series telemetry charts (CPU %, Memory %, System Health Score, and Load Tier transitions) over a configurable rolling window (e.g., 60s–300s).
   - Uses crisp vector polylines with subtle area fills and `tabular-nums` min/avg/peak readouts.

### 3.2 System Health Score (0–100) & 5 Load Tiers

PULSAR computes a composite **System Health Score** from `0` (critically overloaded) to `100` (completely idle/optimal) based on weighted CPU utilization, physical memory pressure, and active Resource Boss count.

To prevent jarring UI flickering when metrics oscillate near a boundary, Load Tier transitions use **hysteresis** (requiring sustained threshold crossing or deadband margins before stepping up/down).

| Tier | Health Score Range | State Summary | Visual & Behavioral Cue |
| :--- | :--- | :--- | :--- |
| **Zen** | `85 – 100` | Whisper-quiet, abundant headroom | Cool cyan/emerald ambient glow; slow, calm orbital rotation |
| **Flow** | `65 – 84` | Healthy active workload | Balanced teal/blue aura; steady rhythmic pulse |
| **Charged** | `45 – 64` | Elevated compute or memory demand | Warm amber accent; faster orbital cadence |
| **Overdrive** | `25 – 44` | Heavy sustained load; responsiveness risk | Burnt orange warning ring; Resource Boss callouts |
| **Critical** | `0 – 24` | Severe contention / near-exhaustion | High-visibility crimson pulse; urgent Clean-up Quests surfaced |

### 3.3 Resource Bosses

Processes (or grouped application trees) that exceed configurable CPU or RAM thresholds for a sustained duration are promoted to **Resource Bosses**:
- **CPU Boss:** Sustained high CPU consumption (e.g., > 25% total CPU).
- **Memory Boss:** Heavy physical RAM footprint (e.g., > 15% of total system RAM or configurable MB threshold).
- **Runaway / Dual Boss:** Simultaneously dominating both CPU and RAM.

Resource Bosses receive a distinct badge in the Process List and Orbital Core, encouraging users to inspect whether the workload is intentional (e.g., a compiler or game) or a stuck background process.

### 3.4 Clean-up Quests & Session XP

Gamification in PULSAR is **grounded, optional-feeling, and never childish**:
- **Clean-up Quests:** Contextual, actionable micro-objectives generated from live system state—for example:
  - *"Reclaim Headroom"*: Bring System Health back above 65 after an Overdrive/Critical spike.
  - *"Tame the Memory Boss"*: Inspect or resolve a flagged Memory Boss process.
  - *"Trim Background Clutter"*: Close or terminate redundant idle user processes to free > 500 MB RAM.
- **Session XP & Milestones:** Completing quests, sustaining **Zen/Flow** streaks, and safely resolving Resource Bosses awards **Session XP** and increments session efficiency stats (e.g., *MB Reclaimed*, *Bosses Tamed*, *Peak Health Restored*).

### 3.5 Process Management & Critical OS Safeguards

Users can inspect, filter, sort, and manage processes directly from PULSAR:
- **Supported Actions:**
  - Inspect process metadata (PID, parent PID, executable path, CPU %, Resident Memory, Status).
  - Request graceful termination / force termination (with explicit confirmation for active or high-impact processes).
- **Critical OS Safeguards (`ProcessGuard`):**
  - PULSAR strictly **blocks** termination of critical OS processes and self-termination, including:
    - Kernel/System PIDs: `PID 0` (System Idle Process), `PID 4` (System)
    - PULSAR's own PID (`std::process::id()`)
    - Protected Windows system binaries: `System`, `csrss.exe`, `lsass.exe`, `smss.exe`, `wininit.exe`, `services.exe`, `winlogon.exe` (case-insensitive matching).
  - Attempting to target a protected process returns a clear, non-destructive refusal reason in the UI rather than executing an OS kill call.

---

## 4. Non-Functional Requirements (NFRs)

| Category | Requirement | Target / Enforcement |
| :--- | :--- | :--- |
| **Performance (UI)** | Smooth frame pacing | 60 FPS interpolated rendering; zero blocking I/O on the UI thread |
| **Performance (Footprint)** | Low self-overhead | < 2% CPU average during normal polling; < 80 MB RAM resident |
| **Reliability & Safety** | Panic-free production code | `unsafe_code = "forbid"`, `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"` in `Cargo.toml` |
| **Accessibility** | Colorblind & contrast support | 10-slice colorblind-considerate palette + **High-Contrast** theme mode + `tabular-nums` alignment |
| **Persistence** | User preferences saved | Theme selection, polling interval, and window/UI preferences persisted locally |
| **Testability** | Deterministic domain logic | 100% GUI-free domain core (`lib.rs`) tested with `MockTelemetryProvider` |
