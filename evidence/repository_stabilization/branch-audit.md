# Branch Audit & Git Governance

## 1. Repository Ref & Worktree Inventory (Initial Baseline)

- **Git object format**: `sha256` (`extensions.objectformat=sha256`)
- **Primary remote**: `origin` (`https://github.com/Kuroo-tech/ChessRust.git`)
- **Initial worktrees**:
  - `C:/Projects/ChessRust` on `work` (`704ba993660c473a13f2635dc62f8157716a1a7f216a167b6dad42853f696b8c`, clean)
  - `C:/Users/doann/.codex/worktrees/task29/ChessRust` detached at `704ba99` (19 modified/added/deleted tracked files + untracked `evidence/task_29/`)

## 2. Divergence & Uniqueness Audit

| Ref | Tip OID (abbreviated) | Relationship to `work` | Classification | Action Taken / Recommendation |
| --- | --- | --- | --- | --- |
| `main` / `origin/main` | `f02d2897` | Behind `work` by accepted commits `5459ae1` (Task 22), `85dcb44` (Task 23), `704ba99` (Task 27), plus stabilization commits; `main` has 2 merge commits (`c3f2451`, `f02d289`) with 0 tree diff vs `41569e0` | Accepted baseline (Tasks 1–21) | Keep untouched during stabilization; owner may fast-forward/merge `work` after reviewing stabilization PR #4 / CI |
| `work` / `origin/work` | `704ba993` -> stabilized tip | Active integration baseline | Accepted baseline (Tasks 1–23, 27 + CI/portability/docs stabilization) | Primary PR target; keep free of blocked Task 24/29 code |
| `origin/wip/task-19` | `db51d801` | Branched from `1c08223` (Task 18); mid-session Task 19 checkpoint prior to accepted `b7e377e` | **Superseded experiment / checkpoint** | Audited all 27 touched files against `b7e377e` and `work`: the two superficial differences (`local_game.rs` writing `MonotonicMs` into `finished_at_ms` and an unwired `flip: None` callback) were intentionally fixed/omitted in `b7e377e`. Zero unique fixes remain. Safe to delete **only after explicit owner authorization**. |
| `wip/task-24-local-complete` / `origin/wip/task-24-local-complete` | `6a76a4b7` | 1 commit ahead of `85dcb44` (Task 23); behind `work` (`704ba99` + stabilization) | **Blocked Task 24 local implementation** | Preserve intact; do NOT merge into `work` or `main` until Task 24 staging + consented human calibration pilot passes (`24-C`). Rebase/merge onto `work` only when resuming Task 24. |
| `wip/task-29-native-recovery` / `origin/wip/task-29-native-recovery` | `48f886c4` | Created from stabilized `work` (`6033538`) + Task 29 tracked changes + Linux AppImage/Xvfb CI probe | **Blocked Task 29 recovery branch** | Keeps Task 29 isolated from `work`/`main` while allowing Linux CI verification. Do NOT merge until physical Android, Linux desktop, and Windows low-space gates pass. |
| Detached Task 29 worktree (`C:/Users/doann/.codex/worktrees/task29/ChessRust`) | `704ba993` (dirty) | Contains Task 29 tracked edits + `evidence/task_29/` | **Blocked Task 29 local state** | Preserved untouched and backed up in `target/recovery/stabilization-2026-12-13/task29-worktree-full.zip` and `task29-worktree-tracked.patch`. |

## 3. Recommended Permanent Branch & PR Workflow

- **`main`**: Protected baseline containing only fully accepted, CI-verified milestones.
- **`work`**: Active integration branch for verified tasks and infrastructure fixes.
- **Temporary branches**: `feature/*`, `fix/*`, `wip/*` (never merge `wip/*` into `work` or `main` while blocked).

## 4. Solo-Maintainer GitHub Ruleset Proposal for `main`

Current GitHub API check confirmed `rulesets: []` and `branches/main/protection: 404` (unprotected). Once CI is confirmed green on `work`, apply the following solo-maintainer ruleset via GitHub Settings or `gh api` (requires explicit owner authorization; **do not** add `required_approving_review_count >= 1` for a solo maintainer without bypass, or PR merges will deadlock):

```json
{
  "name": "Protect main (solo maintainer)",
  "target": "branch",
  "enforcement": "active",
  "conditions": {
    "ref_name": {
      "include": ["refs/heads/main"],
      "exclude": []
    }
  },
  "rules": [
    { "type": "deletion" },
    { "type": "non_fast_forward" },
    {
      "type": "required_status_checks",
      "parameters": {
        "strict_required_status_checks_policy": true,
        "required_status_checks": [
          { "context": "Spec, Rust, Native Storage, WASM & Wire" },
          { "context": "Production Trunk, Bundles, Browser & PWA" },
          { "context": "Disposable PostgreSQL 16 & Authoritative Server" },
          { "context": "Tauri Shell Compile & Unit Checks (ubuntu-24.04) — CI Only" },
          { "context": "Tauri Shell Compile & Unit Checks (windows-latest) — CI Only" },
          { "context": "RustSec Audit, Reachability, Licenses & Hygiene" }
        ]
      }
    }
  ]
}
```

## 5. Safe Post-Approval Cleanup Plan

No remote branches were deleted during stabilization. After owner verification of `target/recovery/stabilization-2026-12-13/chessrust-all-refs.bundle`:

1. Confirm `origin/wip/task-19` (`db51d80`) is archived in the verified bundle, then optionally delete `origin/wip/task-19` (`git push origin --delete wip/task-19`).
2. Keep `wip/task-24-local-complete` (`6a76a4b`) and `wip/task-29-native-recovery` (`48f886c`) until Tasks 24 and 29 are formally resumed and completed.
3. Keep `C:/Users/doann/.codex/worktrees/task29/ChessRust` until Windows/Android work resumes from `wip/task-29-native-recovery`.
