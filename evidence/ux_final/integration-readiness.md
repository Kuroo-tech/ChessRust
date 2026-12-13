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

- **Pull Request**: [PR #12](https://github.com/Kuroo-tech/ChessRust/pull/12) (`feature/ux-10-qualification` -> `work`)
- **Verified CI Head Commit (`d12d730`)**: `d12d730d2022477f3d5854f24dabe686c467e2ac7e603dd1053f97eefed3a994` (code/stability commit: `3250ca4c82cd0bebd14b16a8456c526524affd6b4348dc15800de52075a1623b`)

| Workflow File | Required Status Check | Run ID & Conclusion on `d12d730` | Duration |
|---|---|---|---:|
| `.github/workflows/ci.yml` | `Spec, Rust, Native Storage, WASM & Wire` | [Run 49150363444](https://github.com/Kuroo-tech/ChessRust/actions/runs/49150363444) — **pass** | 1m59s |
| `.github/workflows/web.yml` | `Production Trunk, Bundles, Browser & PWA` | [Run 49150363371](https://github.com/Kuroo-tech/ChessRust/actions/runs/49150363371) — **pass** | 5m23s |
| `.github/workflows/server.yml` | `Disposable PostgreSQL 16 & Authoritative Server` | [Run 49150363428](https://github.com/Kuroo-tech/ChessRust/actions/runs/49150363428) — **pass** | 3m8s |
| `.github/workflows/native.yml` | `Tauri Shell Compile & Unit Checks (ubuntu-24.04) — CI Only` | [Run 49150363487](https://github.com/Kuroo-tech/ChessRust/actions/runs/49150363487) — **pass** | 3m39s |
| `.github/workflows/native.yml` | `Tauri Shell Compile & Unit Checks (windows-latest) — CI Only` | [Run 49150363487](https://github.com/Kuroo-tech/ChessRust/actions/runs/49150363487) — **pass** | 4m39s |
| `.github/workflows/security.yml` | `RustSec Audit, Reachability, Licenses & Hygiene` | [Run 49150363363](https://github.com/Kuroo-tech/ChessRust/actions/runs/49150363363) — **pass** | 27s |

*(On initial run `49150363487`, `ubuntu-24.04` hit a transient `packages.microsoft.com` HTTP 403 error during `sudo apt-get update -qq`; rerun of the failed job passed cleanly in 3m39s with no workflow changes.)*

## 4. Merge Readiness & Remaining Blockers

- **Offline Web/PWA & UX Branch Readiness (`feature/ux-10-qualification` -> `work`)**: **Ready for owner review and protected-branch merge**. All local gates and all 6 required GitHub Actions status checks passed on `d12d730`. Do not merge into `main` without owner review/authorization.
- **Canonical Production / Public Release Readiness (`Task 30`)**: **BLOCKED** (by design, until resolved in their owning canonical tasks):
  1. Genuine native Windows, Linux (AppImage `F-14` interactive run + packaging), and Android hardware runtime qualification (**Task 29**, `task/29-native-qualification`).
  2. Live authoritative bot anchor calibration (`24-C` -> `25` -> `26`) and live online UI integration (`UX-09` live).
  3. Server production ops, TLS/staging deployment & recovery (**Task 28**).
  4. Independent public trademark / brand-name rights clearance and third-party WCAG accessibility audit before public release.
