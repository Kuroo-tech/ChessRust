# ChessRust Single-Main Engineering Workflow

See the [ChessRust design guide](design/README.md) for the visual specification and supplementary UX tasks.

ChessRust is a personal open-source project following a **`main`-only development workflow**:

```text
main -> Understand -> Implement -> Test -> Commit -> Push origin/main -> Product owner testing
```

Canonical specifications (`AGENTS.md`, `docs.md`, `CONTRACTS/`, `SCHEMAS/`, `TASKS/`) remain verifiable via `tools/check_spec.py`.

---

## 1. Branch & Tag Policy

| Ref | Role | Policy |
| --- | --- | --- |
| `main` | Single active & default branch | All owner and AI agent work occurs directly on `main`. Never force-push `main`. |
| `archive/*` | Immutable archival tags | Preserves historical snapshots (`archive/task-24-local-complete`, `archive/task-29-native-recovery`, `archive/wip-task-19`) without maintaining extra branches. |

Do not create persistent development, `feature/*`, `develop`, `release/*`, `hotfix/*`, `backup/*`, `work`, or `wip/*` branches. Avoid overengineering and unnecessary bureaucracy. Version tags are created only when requested by the product owner.

---

## 2. Standard Development Loop on `main`

1. **Understand:** Sync `main` with `origin/main` (`git switch main && git pull --ff-only origin main`), read relevant first-party code and invariants, and inspect `git status`.
2. **Implement:** Make minimal, clean, well-scoped changes directly on `main` without weakening contracts, security boundaries, or tests.
3. **Test:** Run local verification gates (`python tools/check_spec.py`, `git diff --check`, `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `cargo test -p chess-store --features native --locked`, `wasm32-unknown-unknown` checks, and applicable Trunk/browser/PWA/PostgreSQL/`src-tauri` suites).
4. **Commit:** Create clear commits on `main` (external contributors sign off with `git commit -s` per DCO 1.1; never forge `Signed-off-by` trailers).
5. **Push:** Push directly to `origin/main` (never force-push `main`). External contributors may submit optional pull requests targeting `main`.
6. **Verify:** Confirm automatic GitHub Actions CI checks pass on the pushed commit and hand over for product owner testing.

---

## 3. External Recovery Snapshots

Before risky refactors or consolidations, keep recovery snapshots outside the working tree (never as extra Git branches):

1. Create a full SHA-256 Git bundle (`git bundle create <outside-dir>/chessrust-all-refs.bundle --all`).
2. Save binary-safe patches (`git diff --binary`) and untracked archives with `SHA256SUMS.txt`.
3. Verify `git clone` + `git apply --check` in an isolated temporary directory before proceeding.

---

## 4. Historical Archival Tags Reference

- **Task 24 (`archive/task-24-local-complete`):** Parent commit `archive/task-24-local-complete^` holds the historical blocked Task 24 local pilot (`6a76a4b` based on `85dcb44`) for reference or cherry-picking when staging/calibration resumes.
- **Task 29 (`archive/task-29-native-recovery`):** Preserves the earlier Task 29 recovery snapshot (`48f886c` + `evidence/task_29`) prior to consolidation onto `main`.
