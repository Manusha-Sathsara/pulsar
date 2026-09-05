# PULSAR — Visual Identity & UI/UX Specification

> **Design Philosophy:** *"Orbital Telemetry"* — Precision aerospace instrumentation meets calm, tactile clarity. Zero visual clutter, zero "RGB gamer" noise, and effortless scannability in under three seconds.

---

## 1. Visual Themes & Color Tokens

PULSAR ships with three curated themes: **Obsidian Cockpit** (default dark), **Paper Telemetry** (light), and **High-Contrast** (accessibility).

### 1.1 Theme Surface & Text Tokens

| Token | Role | Obsidian Cockpit (Dark) | Paper Telemetry (Light) | High-Contrast |
| :--- | :--- | :--- | :--- | :--- |
| `bg.canvas` | Primary window background | `#0B0F17` | `#F4F6FA` | `#000000` |
| `bg.surface` | Cards, panels, orbital well | `#121824` | `#FFFFFF` | `#0A0A0A` |
| `bg.elevated` | Modals, tooltips, hover rows | `#192233` | `#E9EEF6` | `#141414` |
| `border.subtle` | Hairline dividers, card borders | `#232F46` | `#D5DCE8` | `#FFFFFF` |
| `text.primary` | Headings, primary metrics | `#E6EDF7` | `#0F172A` | `#FFFFFF` |
| `text.secondary` | Labels, metadata, PIDs | `#8B9BB4` | `#475569` | `#E2E8F0` |
| `text.muted` | Inactive hints, axis ticks | `#5A6B84` | `#94A3B8` | `#CBD5E1` |
| `accent.primary` | Interactive focus, active tab | `#38BDF8` | `#0284C7` | `#00E5FF` |

### 1.2 Load Tier Semantic Palette

| Load Tier | Health Score | Obsidian Cockpit | Paper Telemetry | High-Contrast |
| :--- | :--- | :--- | :--- | :--- |
| **Zen** | `85 – 100` | `#2DD4BF` (Teal) | `#0D9488` | `#00FFAA` |
| **Flow** | `65 – 84` | `#38BDF8` (Sky Cyan) | `#0284C7` | `#00E5FF` |
| **Charged** | `45 – 64` | `#FBBF24` (Amber) | `#D97706` | `#FFD600` |
| **Overdrive** | `25 – 44` | `#FB923C` (Burnt Orange) | `#EA580C` | `#FF8800` |
| **Critical** | `0 – 24` | `#F43F5E` (Crimson) | `#DC2626` | `#FF2A55` |

### 1.3 10-Slice Colorblind-Considerate Process Palette

Designed for maximum perceptual separation across deuteranopia, protanopia, and tritanopia, with an 11th neutral token for aggregated `"Other"` processes:

| Slice Index | Name | Hex Token |
| :--- | :--- | :--- |
| `0` | Orbital Cyan | `#38BDF8` |
| `1` | Solar Amber | `#F59E0B` |
| `2` | Bio Teal | `#14B8A6` |
| `3` | Signal Coral | `#FB7185` |
| `4` | Indigo Pulse | `#818CF8` |
| `5` | Lime Telemetry | `#84CC16` |
| `6` | Apricot Spark | `#FB923C` |
| `7` | Magenta Drift | `#E879F9` |
| `8` | Cobalt Deep | `#60A5FA` |
| `9` | Gold Ochre | `#EACC15` |
| `Other` | Long-tail Aggregate | `#475569` |

---

## 2. Typography & Numeric Precision

- **UI Sans-Serif:** Clean geometric sans (egui default proportional font stack) for labels, process names, quest titles, and tooltips.
- **Monospace / Telemetry Numerics:** All live metrics (CPU %, Memory MB/GB, PIDs, Health Score, XP counters, timestamps) MUST render with **`tabular-nums`** alignment (or monospace font style) so digits never jitter horizontally during 60 FPS updates.
- **Type Scale:**
  - **Hero Score (Orbital Nucleus):** `36px`, Bold, `tabular-nums`
  - **Panel / Section Title:** `16px`, SemiBold
  - **Primary Data Row:** `13px`, Regular / Medium
  - **Micro Metadata / Axis Labels:** `11px`, Regular, `text.secondary` or `text.muted`

---

## 3. Spatial System & 8px Grid

All layout spacing, padding, and component dimensions adhere to an **8px base grid** (`4px` half-step permitted only for dense table cells and icon gaps):
- `4px` — Tight inline gap (icon-to-label, badge internal padding)
- `8px` — Standard element gap (between pills, table row vertical padding)
- `16px` — Card internal padding, section separation
- `24px` — Major layout region gutters (e.g., Orbital Core canvas to Side Inspector)
- **Corner Radii:** `8px` for cards/panels, `6px` for buttons/inputs, `999px` (pill) for Load Tier and Resource Boss badges.

---

## 4. Orbital Core Concentric Anatomy

The **Interactive Orbital Core** is PULSAR's signature focal point, composed of four concentric layers centered in the primary viewport:

```
          ╭───────────────────────────────────╮
          │   Outer Ring: Top 10 Processes    │  (Proportional arcs + "Other")
          │   ╭───────────────────────────╮   │
          │   │  Middle Ring: CPU Pulse   │   │  (Aggregate CPU load arc)
          │   │   ╭───────────────────╮   │   │
          │   │   │  Inner Nucleus:   │   │   │
          │   │   │  Health Score 88  │   │   │  (0–100 + Load Tier Pill)
          │   │   │     [ ZEN ]       │   │   │
          │   │   ╰───────────────────╯   │   │
          │   ╰───────────────────────────╯   │
          ╰───────────────────────────────────╯
```

1. **Inner Nucleus (`r = 0.00 – 0.34 R`):** Displays the interpolated System Health Score (`0–100`), Load Tier badge (`ZEN`, `FLOW`, `CHARGED`, `OVERDRIVE`, `CRITICAL`), and subtle radial status tint.
2. **CPU / Compute Ring (`r = 0.38 – 0.50 R`):** A continuous circular gauge showing aggregate CPU utilization, smoothly interpolated at 60 FPS.
3. **Process Territory Ring (`r = 0.56 – 0.88 R`):** Segmented arcs representing the top 10 resource-consuming processes (by RAM or CPU) plus `"Other"`.
   - **Hover State:** Expanding outer radius (`+4px`), brighter stroke, and a floating telemetry tooltip.
   - **Resource Boss Indicator:** Processes flagged as a Resource Boss display a subtle outer warning arc or pulsing marker.
4. **Outer Telemetry Ticks (`r = 0.92 – 1.00 R`):** Subtle 12- or 24-tick aerospace dial markers providing visual anchoring without clutter.

---

## 5. Cockpit Layout Structure

- **Top Command Bar (`48px` height):**
  - Left: PULSAR wordmark + live Health/Tier pill.
  - Center: View switcher (`Orbital Core` | `Territory Map` | `Pulse Trends`).
  - Right: Session XP counter, Theme toggle (`Obsidian` / `Paper` / `High-Contrast`), Settings trigger.
- **Main Workspace (2-Column Responsive Split):**
  - **Primary Canvas (~60% width):** Renders the active visualization (`Orbital Core`, `Territory Map`, or `Pulse Trends`) plus a compact **Active Quests** strip along the bottom.
  - **Telemetry & Action Inspector (~40% width):**
    - Searchable, sortable **Process Table** with `tabular-nums` columns (`Name`, `PID`, `CPU %`, `RAM`, `Badge`).
    - Contextual **Selected Process Drawer** showing full path, Boss status, and safe **Terminate** action (disabled with lock icon + explanation when protected by `ProcessGuard`).
