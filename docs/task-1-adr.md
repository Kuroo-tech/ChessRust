# Task 1 architecture decisions

## Rules and notation

Use cozy-chess as the candidate for the single canonical legal board. The fixed Task 1 fixture exercises a Standard opening move and orthodox king-to-destination UCI, a Chess960 indexed start, a king/rook exchange castle in Shredder-FEN, and a castle rejected when the king's destination is attacked. Persist a typed castle with the rook origin. At boundaries use Standard UCI for orthodox castling, king-to-rook UCI_Chess960 for Chess960, SAN O-O/O-O-O and canonical Shredder-FEN for Chess960. Preserve variant separately from the board layout. Task 2 owns the state machine and counters, Task 3 owns variant coverage, and Task 4 owns strict PGN legality, replay and input bounds.

The MIT `rusty-chess-notation` parser/writer is enabled only for the fixed Task 1 RAV feasibility fixture. The library contains its own board logic, so the production candidate remains provisional. A production codec must preserve raw PGN, retain nested variations, honor explicit variant and FEN tags, replay all branches through cozy-chess and bound input and nesting before parsing. Do not enable a second rules authority or ship the fixture profile as production. `pgn-reader` is GPL-3.0-or-later and was excluded from the application graph pending an owner distribution choice. No third-party games, art, engine, weights, corpus, or book were copied.

## Storage and authority

Web uses IndexedDB under its own origin. The feasibility page records transaction completion, closes its DB connection and reads the exact value on reload. Native uses app-private redb behind fixed-purpose IPC. The host test terminates an independent writer before commit and after commit and reopens from its parent. This checks abrupt process termination on the host. Android process death, OS crash, power loss, upgrade and long-term storage retention have separate qualification.

PostgreSQL is the sole authoritative ledger for one account Elo across all eligible ranked variants, time controls, and modes. Axum + Tokio + rustls handle transport and SQLx PostgreSQL handles transactions. The Task 1 service binds loopback and serves a fixed health and WSS fixture. The disposable PostgreSQL test checks independent commit and rollback. Authentication, CSRF, TLS service configuration, exact WebSocket Origin, bounded messages/rates, authoritative clocks/results, idempotency, atomic rating events and receipt issuance belong to the online tasks. No release certificate or external service is configured.

Offline AI practice and hotseat remain accountless and unrated. Imports, study and direct casual play never write official Elo. The local feasibility page has no game controls, account, profile, or advertising. Its fixture database has an isolated name and is never an authoritative rating store.

## Runtime and targets

| Profile | Intended runtime | Task 1 verification |
| --- | --- | --- |
| Web/PWA | Chromium-compatible Leptos CSR and separate compat Worker WASM | Loopback Trunk release bundle and browser smoke. Service worker install/update and real HTTPS deployment belong to later tasks |
| Linux x86_64 | Tauri v2, WebKitGTK 4.1, app-private redb | Host Rust/redb checked. Tauri build prerequisite/runtime results in evidence |
| Windows x86_64 | Tauri v2, MSVC, WebView2 | Target dependency graph only. Actual Windows package and runtime belong to Task 29 |
| Android arm64-v8a | Tauri v2, Android SDK/NDK, local WebView, app-private redb | Target graph only. Physical arm64 lifecycle, process death and performance belong to Task 29 |
| Android emulator x86_64 | Same Android shell and local bundle | Target graph only. Emulator smoke belongs to Task 29 |
| Server Linux x86_64 | Loopback Axum, rustls and disposable PostgreSQL | Local feasibility only. Task 22 owns authentication and DB runtime qualification |

The UI and worker are independent compilation units, with no shell, server, native DB or transport TLS provider reachable from the browser graph. Use one shared UI bundle across the supported non-Apple client targets. The Task 1 release profile uses thin LTO and strips debug information. The alternative Cargo size profile is available for comparison, with no production profile selected from unmeasured results. The original Task 1 baseline used 850 KiB UI plus 750 KiB worker with at least 448 KiB reserved out of 2 MiB Brotli. Apply [§11.3](../CONTRACTS/11-runtime-distribution.md) to new builds. Record raw/gzip/Brotli by shipped file and PGN fixture ablation separately. Chromium samples on the recorded host provide an initial baseline only. No engine or strength benchmark precedes Task 6.

## Threat model and rights

Treat PGN, FEN, protocol messages, URLs and persisted values as untrusted. The demo parses only embedded notation fixtures and rejects an unknown worker message version. The native bridge exposes a single fixed record in an app-private path and declares a local-only capability for the `main` window. Platform isolation, tamper-resistant updates, file picker bounds, navigation denial, account recovery and rate/size controls need later negative runtime tests on the owning targets. Offline egress checks here cover browser requests for the loopback fixture. Data never leaves the fixture and the offline product still needs its egress gate.

Review locked dependency SPDX metadata, system FFI and rights inventory before enabling additional features. Record any RustSec advisories by profile and assess reachability. Owner approval is required for distribution license/NOTICE selection, signing and publication.
