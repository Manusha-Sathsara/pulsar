# Contributing to PULSAR

Thank you for contributing to **PULSAR** (*"See what fuels—or drains—your machine."*).  
All contributors are expected to follow the mandatory engineering standards defined in [`RULES.md`](RULES.md).

---

## 1. Development Setup

1. Ensure you have a recent stable Rust toolchain installed (`rustup update stable`).
2. Clone the repository and verify the baseline checks:
   ```bash
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

---

## 2. Coding Standards & Safety Rules

Per [`RULES.md`](RULES.md), the following rules are strictly enforced by `Cargo.toml` lints and CI:

- **Zero Panics in `src/`:** Never use `.unwrap()`, `.expect()`, or `panic!()`. Return typed `Result<T, E>` errors via `thiserror` or degrade gracefully with `tracing` warnings.
- **No `unsafe`:** `unsafe_code = "forbid"` is enabled crate-wide.
- **GUI-Free Domain Core:** Keep `config`, `telemetry`, `gamification`, and `actions` completely independent of `egui` and `eframe`.
- **Documentation:** All public modules, structs, enums, traits, and functions must have concise `///` doc comments (`missing_docs = "warn"`). Comment **why** (invariants, hysteresis, safeguards), not **what**.
- **Critical OS Safeguards:** Never bypass `ProcessGuard` protections for `PID 0`, `PID 4`, PULSAR's own PID, or critical OS processes (`System`, `csrss.exe`, `lsass.exe`, `smss.exe`, `wininit.exe`, `services.exe`, `winlogon.exe`).

---

## 3. Conventional Commits

All commits must follow [Conventional Commits](https://www.conventionalcommits.org/):

```text
<type>(<optional-scope>): <short imperative summary>
```

Allowed types:
- `feat:` — New user-facing feature or capability (e.g., `feat(ui): add orbital core hover tooltip`)
- `fix:` — Bug fix (e.g., `fix(gamification): prevent tier flicker at 85 boundary`)
- `refactor:` — Code restructuring without behavior change
- `perf:` — Performance or frame-pacing improvement
- `test:` — Adding or updating unit/integration tests
- `docs:` — Documentation updates (`docs/`, `README.md`, `CHANGELOG.md`, `///` comments)
- `chore:` — Build, tooling, or maintenance tasks

---

## 4. Branch & Pull Request Checklist

1. Create a focused branch from `main` (e.g., `feat/territory-map-zoom` or `fix/process-guard-case`).
2. Write deterministic unit tests for domain logic using `MockTelemetryProvider` rather than depending on live OS state.
3. Run the full verification suite before opening a PR:
   - [ ] `cargo fmt --check` passes with zero diffs
   - [ ] `cargo clippy --all-targets -- -D warnings` passes with zero warnings
   - [ ] `cargo test` passes 100% of unit and integration tests
   - [ ] Public APIs have `///` doc comments
   - [ ] `CHANGELOG.md` updated if the change is user-facing

---

## 5. Testing Standards

- **Domain Core (`lib.rs`):** Test `GamificationEngine` health scoring, Load Tier hysteresis, Resource Boss promotion/demotion, Clean-up Quests, and `ProcessGuard` rules deterministically via `MockTelemetryProvider`.
- **Regression Tests:** Every bug fix must include a unit test reproducing the failure condition before the fix.
