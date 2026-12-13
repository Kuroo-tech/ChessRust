# Protected-Branch Integration Readiness Report (`UX-FINAL`)

## 1. Branch Topology & Recovery Checkpoint

- **Baseline Protected Branches**: `main == work == origin/main == origin/work` at `74f1d9f`.
- **Target Integration Branch**: `work` (per [CONTRIBUTING.md](../../CONTRIBUTING.md) and [docs/workflow.md](../../docs/workflow.md), feature work opens PRs into `work`, and protected `main` merges follow owner review and required status checks).
- **Source Branch**: `feature/ux-10-qualification` (22 upstream UX commits `74f1d9f..98d0d9a` + audit/stability/localization/acceptance commits added cleanly on top; zero history rewrites, zero force-pushes).
- **Preserved Out-of-Scope State**:
  - `task/29-native-qualification` (`4155461`) untouched.
  - All historical `archive/*` tags preserved untouched.
  - Pre-existing untracked `src-tauri/gen/` and `src-tauri/permissions/` backed up in `target/recovery/ux-audit-2026-12-14/` and restored bit-for-bit to their exact checkpoint SHA-256 hashes (kept untracked).
  - Pre-integration recovery bundle verified at `target/recovery/ux-audit-2026-12-14/chessrust-ux-all-refs.bundle`.

## 2. Canonical & Governance Integrity Checks

- **Canonical Freeze Verified**: `git diff 74f1d9f..HEAD -- AGENTS.md docs.md CONTRACTS SCHEMAS TASKS evidence/task_* evidence/milestone_* evidence/repository_stabilization Cargo.toml Cargo.lock src-tauri` is empty (zero weakened contracts, schemas, task definitions, historical evidence, or Rust dependencies).
- **Historical Verification**: All 24 canonical task receipts (`task_1`..`task_23`, `task_27`) pass against `704ba99` via `evidence/ux_01/history.py.txt` (note `scripts/milestone-audit.py` fails only due to the prior retirement of `.github/workflows/task1.yml` before `74f1d9f`).
- **DCO Compliance**: All audit/qualification commits signed (`Signed-off-by:` via `git commit -s`).

## 3. GitHub Rulesets & Required CI Workflows

Repository rulesets (`29410164` Protect `main`, `29410165` Protect `work`) require PR-based integration, no force-push or branch deletion, and 6 passing status checks across 5 workflows on `ubuntu-24.04` and `windows-latest`:

| Workflow File | Required Status Check | Target PR Run Status |
|---|---|---|
| `.github/workflows/ci.yml` | `Spec, Rust, Native Storage, WASM & Wire` | Pending push & PR creation |
| `.github/workflows/web.yml` | `Production Trunk, Bundles, Browser & PWA` | Pending push & PR creation |
| `.github/workflows/server.yml` | `Disposable PostgreSQL 16 & Authoritative Server` | Pending push & PR creation |
| `.github/workflows/native.yml` | `Tauri Shell Compile & Unit Checks (ubuntu-24.04) — CI Only` | Pending push & PR creation |
| `.github/workflows/native.yml` | `Tauri Shell Compile & Unit Checks (windows-latest) — CI Only` | Pending push & PR creation |
| `.github/workflows/security.yml` | `RustSec Audit, Reachability, Licenses & Hygiene` | Pending push & PR creation |

*(This section will be updated with exact PR URL/number, head commit SHA, and all 5 GitHub Actions run IDs once executed in Phase G.)*

## 4. Merge Readiness & Remaining Blockers

- **Offline Web/PWA & UX Branch Readiness (`feature/ux-10-qualification` -> `work`)**: **Ready pending green GitHub Actions CI and owner review**. All local visual, usability, brand-asset, accessibility/EN+VI localization, bundle/latency, and Task 22/23 stability gates pass.
- **Canonical Production / Public Release Readiness (`Task 30`)**: **BLOCKED** (by design, until resolved in their owning canonical tasks):
  1. Genuine native Windows, Linux (AppImage `F-14` interactive run + packaging), and Android hardware runtime qualification (**Task 29**, `task/29-native-qualification`).
  2. Live authoritative bot anchor calibration (`24-C` -> `25` -> `26`) and live online UI integration (`UX-09` live).
  3. Server production ops, TLS/staging deployment & recovery (**Task 28**).
  4. Independent public trademark / brand-name rights clearance and third-party WCAG accessibility audit before public release.
