# Archive search regression

This follow-up covers the library portion of 20-D on main at base
`612b1fd5afa3cf459e782241670a3feec2805ae715d2fbc28f0aca45c9be60f3`.
The original Task 20 qualification and its platform limits remain historical.
The Task 4 and 13–19 evidence files matched the prerequisite hashes in the Task 20
result and passed schema validation. The baseline native store suite passed.

- Scope SHA-256 `23c45e8ffbc80a23cdf141e04ebf9e9ec8e4cce713873c63d2a27fffe52df005`
- Spec SHA-256 `8e7b36f894cc5252153bd787e0b00afaf2ee9e06b687d4a874bf704597e1d834`

The archive entry in [product research](../../docs/product-transformation/research.md)
motivated this slice. Cloud egress blocked direct Chess.com verification. No external
assets, code or services were added. The existing repository scans bounded pages.
Search uses a trimmed lowercase substring of the displayed participant label or PGN
name. The color applies to the searched name. Results use the recorded winner,
draw or unfinished state, independent of account ownership.

## Local verification

Debian 13 x86_64, Rust 1.100.1, Trunk 0.22.2, wasm-bindgen 0.2.130, Chromium
156.0.8078.79 and Playwright 1.66.0. The following checks exited zero.

- `cargo fmt --all -- --check`, `git diff --check`, `cargo check --workspace --all-targets --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings`.
- `cargo test --workspace --locked` passed 93 tests. `cargo test -p chess-store --features native --locked` passed 14, including original IPC shape, Unicode names, combined filters, cursor progression, oversized input rejection and unchanged generation on redb. Native store Clippy passed with all targets and warnings denied.
- `cargo check -p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui --target wasm32-unknown-unknown --locked` and `cargo clippy -p chess-ui --features web --target wasm32-unknown-unknown --locked -- -D warnings`.
- `trunk build --release --locked --dist target/archive-final` and `python -B scripts/task1-purity.py --dist target/archive-final`.
- `CHROMIUM_PATH=/usr/bin/chromium python -B scripts/archive-browser.py target/archive-final` passed offline in English at 1280 px and Vietnamese at 320 px. Both imported four games into IndexedDB, combined player and result searches, cleared pending input and opened the selected game with no page errors or requests after going offline.
- `scripts/task20-browser.py target/archive-final target/check20` ran with only the Chromium executable path supplied in a temporary runner. 20-A through 20-D passed review resumption, tree edits, FSRS correction, backup restoration and offline request checks.
- `python -B scripts/package-pwa.py target/archive-final target/archive-offline` and `node scripts/task1-bundles.mjs target/archive-offline` measured 1,132,846 Brotli bytes against the 2,097,152-byte offline budget.

No migration, rating update, server change or new game logic. Reverting the code
restores the previous filters without changing saved games. Physical devices and
native shell UI were not tested in this follow-up.
