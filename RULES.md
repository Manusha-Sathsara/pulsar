# PULSAR Engineering Ruleset & Standards

This document defines the mandatory engineering, design, and quality standards for **PULSAR**.

## 1. Safety & Panic-Free Production Code
- **Zero `.unwrap()`, `.expect()`, or `panic!()`** in `src/` (enforced via `[lints.clippy]` in `Cargo.toml`).
- All fallible operations must return typed `Result<T, E>` errors using `thiserror` or degrade gracefully with logged warnings.
- `unsafe` code is **forbidden** (`unsafe_code = "forbid"`).
- Critical OS processes (e.g., `System`, `csrss.exe`, `lsass.exe`, `smss.exe`, `wininit.exe`, `services.exe`, `winlogon.exe`, PID `0`, PID `4`, and PULSAR's own PID) must never be terminated or suspended without explicit guardrails.

## 2. Architecture & Separation of Concerns
- **GUI-free Domain Core (`lib.rs`)**: `config`, `telemetry`, `gamification`, and `actions` must have zero dependency on `egui` or `eframe`.
- **Trait-driven Telemetry**: All system metrics flow through `TelemetryProvider`, enabling deterministic unit tests via `MockTelemetryProvider`.
- **Non-blocking UI**: Telemetry polling runs on a dedicated worker thread; the UI thread only drains snapshots, updates gamification state, interpolates animations, and paints frames.

## 3. Code Quality, Formatting & Linting
Before every release or PR, all checks must pass with zero warnings:
1. `cargo fmt --check`
2. `cargo clippy --all-targets -- -D warnings`
3. `cargo test`

## 4. Documentation & Comments
- Every public module, struct, enum, trait, and function must have concise `///` doc comments (`missing_docs = "warn"`).
- Comments explain **why** (invariants, edge cases, hysteresis), not **what**.

## 5. Versioning & Git Conventions
- **Semantic Versioning (`SemVer`)**: `MAJOR.MINOR.PATCH` tracked in `Cargo.toml` and `CHANGELOG.md`.
- **Conventional Commits**: `feat:`, `fix:`, `refactor:`, `perf:`, `test:`, `docs:`, `chore:` with optional scope (e.g., `feat(ui): add orbital core hover tooltip`).
