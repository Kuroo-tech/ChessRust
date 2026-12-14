# Contributing to ChessRust

See the [ChessRust design guide](docs/design/README.md) for the visual specification and supplementary UX tasks.

Thank you for your interest in ChessRust! This repository follows a canonical specification-driven workflow (`AGENTS.md`, `docs.md`, `CONTRACTS/`, `SCHEMAS/`, `TASKS/tasks_manifest.json`).

## Licensing & DCO 1.1

ChessRust is licensed under the [GNU General Public License](LICENSE), version 3 or (at your option) any later version (`GPL-3.0-or-later`).

ChessRust has adopted the [Developer Certificate of Origin 1.1](https://developercertificate.org/). Read it before contributing. If you can certify your contribution, sign off each new commit with `git commit -s`. Git adds a `Signed-off-by` trailer using your configured name and email address.

## Branch Model

ChessRust uses a **single-branch (`main`-only) workflow**:

- `main`: The single permanent development and integration branch. ChessRust is a personal open-source hobby project: owner and authorized AI agent work happens directly on `main` (`main -> Understand -> Implement -> Test -> Commit -> Push origin/main -> Product owner testing`), without creating feature, `develop`, release, hotfix, backup, or `work` branches and without PR bureaucracy for direct commits.
- External contributors: Optional Pull Requests target `main` directly and trigger the 6 automated CI/security workflows.
- Version tags are created only when explicitly requested by the product owner; immutable `archive/*` tags (`archive/task-24-local-complete`, `archive/task-29-native-recovery`, `archive/wip-task-19`) preserve historical snapshots without maintaining extra branches. See [docs/workflow.md](docs/workflow.md).

## Architecture & Invariants

1. **All owned domain, UI, engine, storage, and server logic lives in Rust** (native or WASM). See `AGENTS.md` §2 and `docs/purity-exceptions.md`.
2. **One canonical rules engine (`chess-core`)** for Standard and Chess960, and **one official server-authoritative Elo** across all eligible ranked formats (no secondary rating pools, no client-generated rating updates, no Glicko).
3. **Never weaken canonical contracts or tests** merely to achieve a green build. Unavailable runtime checks must be reported honestly as `NOT RUN` / blocked.
4. **Never commit secrets, private keys, database URLs, or personal data.**

## Local Verification Gates

Run from the repository root with the Rust toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml):

```sh
python tools/check_spec.py
git diff --check
cargo fmt --all -- --check
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p chess-store --features native --locked
cargo check -p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui --target wasm32-unknown-unknown --locked
```

For browser/PWA, server PostgreSQL, and Tauri verification commands, see [README.md](README.md) and `.github/workflows/`.

## Pull Requests (External Contributors)

- Keep changes narrowly scoped with focused regression tests.
- Target Pull Requests directly at `main`.
- Reference the relevant canonical task or engineering issue in your PR description.
- Ensure all 6 automated checks across `CI`, `Web & PWA`, `Server & PostgreSQL`, `Native CI Checks`, and `Security & Supply Chain` pass on the exact commit.
