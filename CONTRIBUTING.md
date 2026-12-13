# Contributing to ChessRust

See the [ChessRust design guide](docs/design/README.md) for the visual specification and supplementary UX tasks.

Thank you for your interest in ChessRust! This repository follows a canonical specification-driven workflow (`AGENTS.md`, `docs.md`, `CONTRACTS/`, `SCHEMAS/`, `TASKS/tasks_manifest.json`).

## Licensing & DCO 1.1

ChessRust is licensed under the [GNU General Public License](LICENSE), version 3 or (at your option) any later version (`GPL-3.0-or-later`).

ChessRust has adopted the [Developer Certificate of Origin 1.1](https://developercertificate.org/). Read it before contributing. If you can certify your contribution, sign off each new commit with `git commit -s`. Git adds a `Signed-off-by` trailer using your configured name and email address.

## Branch Model

Maintain **exactly two permanent branches** on `origin`:

- `main`: Protected, independently verified integration baseline containing only accepted, fully CI-verified work. Integrated exclusively via Pull Requests using history-preserving merge commits (`--merge`, never squashed) after all 6 mandatory status checks pass.
- `work`: Protected active integration branch synchronized with `main` after each consolidated milestone.
- Temporary branches: Short-lived `feature/*`, `fix/*`, or `task/*` branches created only for justified isolated work and deleted after merge or archival. Never keep persistent `wip/*` branches on `origin`.

Blocked or incomplete work MUST NOT be merged into `work` or `main` (`archive/task-24-local-complete` and `archive/task-29-native-recovery` preserve blocked Tasks 24 and 29 via immutable `archive/*` tags). See [docs/workflow.md](docs/workflow.md) for the complete 11-step lifecycle and blocked-task archival/restoration procedure.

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

## Pull Requests

- Keep changes narrowly scoped with focused regression tests.
- Target Pull Requests at `main` (from `work`) or at `work` (from temporary `feature/*`, `fix/*`, or `task/*` branches) using merge commits so historical task evidence commit identities remain intact.
- Reference the relevant canonical task or engineering issue in your PR description.
- Ensure all 6 mandatory checks across `CI`, `Web & PWA`, `Server & PostgreSQL`, `Native CI Checks`, and `Security & Supply Chain` pass on the exact commit.
