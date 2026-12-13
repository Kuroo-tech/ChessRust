# ChessRust Permanent Engineering & Release Governance Workflow

See the [ChessRust design guide](design/README.md) for the visual specification and supplementary UX tasks.

This document defines the long-term GitHub workflow, branch lifecycle, archival policy, and task-continuation rules for `Kuroo-tech/ChessRust`. Canonical specifications (`AGENTS.md`, `docs.md`, `CONTRACTS/`, `SCHEMAS/`, `TASKS/`) remain frozen and hash-verified via `tools/check_spec.py` and `scripts/milestone-audit.py`.

---

## 1. Permanent & Temporary Branch Model

| Ref | Permanence | Role | Protections |
| --- | --- | --- | --- |
| `main` | Permanent | Verified integration baseline of accepted work only | Deletion blocked, non-fast-forward blocked, PR-only integration, merge commits preserving task SHA history, strict 6-check CI gate |
| `work` | Permanent | Active development and staging integration branch | Deletion blocked, non-fast-forward blocked, automatically retained on PR merge |
| `feature/*`, `fix/*`, `task/*` | Temporary | Isolated feature, bugfix, or single canonical task slices | Explicit owner/task scope; merged into `work` (if accepted) or archived under `archive/*` (if blocked) and deleted |
| `archive/*` | Immutable Tags | Non-release archival snapshots of blocked or superseded work | Exempt from CI workflow triggers; preserves parent commit OID and untracked evidence without cluttering active branch refs |

Never keep long-lived `wip/*` branches on `origin`, never squash historical accepted task commits into `main`, and never commit Apple support or unauthorized release/signing changes.

---

## 2. Standard Canonical Task Lifecycle

1. **Synchronize baseline:** Ensure `main` and `work` match (`git switch work && git pull --ff-only origin work`) and confirm `git status` is clean.
2. **Select eligible task:** Choose only a task in [TASKS/tasks_manifest.json](../TASKS/tasks_manifest.json) whose dependencies are genuinely accepted (`verified-local` or `accepted-with-disabled-capabilities`), never blocked.
3. **Restore archived work (if resuming):** Branch from `work` or the verified `archive/*` tag as documented in Section 4.
4. **Develop on `work` or temporary `task/<id>-<slug>` branch:** Implement only the scoped slice without weakening contracts, tests, or performance budgets.
5. **Run local gates:** Run `python tools/check_spec.py`, `git diff --check`, `cargo fmt`, `cargo clippy -- -D warnings`, workspace & `chess-store --features native` tests, `wasm32-unknown-unknown` checks, browser/PWA suites, and disposable PostgreSQL suites when applicable.
6. **Record genuine evidence:** Write schema-valid `evidence/task_N/result.json` and `evidence/task_N/report.md` (unavailable runtime checks MUST be recorded as `NOT RUN` / `blocked`).
7. **Execute independent CI:** Push to a `task/*` branch / open PR to `work`, or push to `work` / open PR to `main` and require all 6 checks to pass on the exact candidate SHA.
8. **Integrate only verified, eligible work:** Blocked tasks MUST NOT be merged into `work` or `main`.
9. **Consolidate accepted milestones into `main`:** Merge `work` -> `main` via GitHub PR using a history-preserving merge commit after all 6 CI checks pass.
10. **Synchronize `work`:** Immediately fast-forward `work` to the resulting `main` merge commit (`git checkout work && git merge --ff-only origin/main && git push origin work`) so `main == work`.
11. **Clean up temporary branches:** Delete completed temporary branches locally and on `origin` (`git push origin --delete <branch>`), then `git fetch origin --prune`.

---

## 3. Handling Blocked Tasks (Archival Without Data Loss)

When a task passes local code/host gates but is blocked on external hardware, staging, or human calibration:

1. Ensure its status remains honestly `blocked` in its evidence directory.
2. Create an immutable archival tag under `archive/<label>` whose commit wraps any untracked evidence (with `[skip ci]` and without `.github/workflows/` so tag pushes do not re-run workflows) on top of the exact original implementation commit (`archive/<label>^`).
3. Create and verify a local recovery bundle/patch/ZIP in `target/recovery/`, testing restoration into a disposable directory (`git bundle verify` and `git apply --check`).
4. Close stale WIP pull requests and delete the temporary branch only after verifying both the remote `archive/*` tag and local bundle restore cleanly.

---

## 4. Archived Task Restoration Quick Reference

- **Task 24 (`archive/task-24-local-complete`):** Parent commit `archive/task-24-local-complete^` holds the exact `wip/task-24-local-complete` commit (`6a76a4b...` based on `85dcb44`).
  ```sh
  git fetch origin --tags
  git switch -c task/24-calibration-pilot archive/task-24-local-complete^
  git merge main
  ```
- **Task 29 (`archive/task-29-native-recovery`):** `archive/task-29-native-recovery` includes untracked `evidence/task_29/` on top of `archive/task-29-native-recovery^` (`48f886c`), and `target/recovery/consolidation-2026-12-13/` stores portable patches and full worktree ZIP archives.
  ```sh
  git fetch origin --tags
  git switch -c task/29-native-qualification archive/task-29-native-recovery^
  # Also restore evidence/task_29/ from archive/task-29-native-recovery if desired:
  git checkout archive/task-29-native-recovery -- evidence/task_29
  ```
