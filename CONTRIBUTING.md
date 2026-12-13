# Contributing to ChessRust

Thank you for your interest in ChessRust! This repository follows a canonical specification-driven workflow (`AGENTS.md`, `docs.md`, `CONTRACTS/`, `SCHEMAS/`, `TASKS/tasks_manifest.json`).

## Licensing & DCO Notice (Pending Owner Confirmation)

> [!IMPORTANT]
> No `LICENSE` file or `Cargo.toml` SPDX `license` field is currently committed in the repository (`licenseInfo: null`). Formal project licensing (e.g., GPL-3.0-or-later) and Developer Certificate of Origin (DCO / `Signed-off-by`) requirements require explicit repository owner authorization before distribution or external contribution acceptance. Do not assume an implicit license grant until `LICENSE` is committed by the repository owner.

## Branch Model

- `main`: Verified integration baseline (protected against force-push and accidental deletion; reflects accepted, verified work only).
- `work`: Active integration branch for verified tasks and infrastructure stabilization.
- Temporary branches: `feature/*`, `fix/*`, `wip/*` (and `release/*` only when explicitly authorized).

Do not merge blocked or unverified task work (`wip/task-24-local-complete`, Task 29 native recovery, etc.) into `work` or `main`.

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
- Reference the relevant canonical task or engineering issue in your PR description.
- Ensure all applicable CI workflows (`CI`, `Web & PWA`, `Server & PostgreSQL`, `Native CI Checks`, `Security & Supply Chain`) pass on the exact commit.
