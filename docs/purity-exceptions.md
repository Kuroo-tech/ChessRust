# Task 1 Rust purity inventory

| Boundary | Scope and source | Permissions and verification |
| --- | --- | --- |
| `index.html` | Owned HTML and Trunk asset declarations, web and native bundle | Loads the two local modules. Has no gameplay, state, storage, parser or network business logic |
| Trunk/wasm-bindgen | Generated `chess-ui-*.js`, `compat-worker.js` and `compat-worker_loader.js` (Task 1 fixtures used the `task1-worker` name) | Local runtime bindings and worker loader only. Artifact manifest and actual Chromium check verify what is shipped and requested |
| Browser APIs | Leptos CSR, `web-sys`, `js-sys`, and IDB | Rust code owns UI and messages, persistence decisions and value checking. Browser implements platform DOM, Worker and IndexedDB services. No Node runtime shipped |
| `src-tauri/` | Tauri v2 code generation, locally generated checkerboard icon, system WebViews, GTK/WebKitGTK, WebView2 and Android lifecycle bindings | Shell capability is limited to one Rust command on the local main window and a fixed app-private redb record. Shell graphs are inventoried, SDK and device verification recorded independently |
| Axum/Rustls | Server-only transport. `axum-server` opts into the ring provider explicitly. `ring` includes C/assembly and build code, metadata and target dependencies in the server profiles | Loopback HTTPS/WSS transport only. No application signing, chess, storage orchestration or domain crypto exception. No AWS-LC/OpenSSL provider in the Rust server graph |
| PostgreSQL/SQLx | PostgreSQL 17 is external infrastructure. Rust SQLx PostgreSQL driver and declarative SQL in a test | Disposable loopback DB with temporary table and transaction boundaries. No client DB or product SQL logic in the browser |
| `assets/bot-avatars/*.svg`, `assets/opponents.css` | Original static CSS and CC0 SVG drawings embedded as image data in the local Rust UI | Compiled source paths and SHA-256 pin each avatar. Browser decodes image bytes without a fetch. The feasibility shell CSP permits data only for images. |
| `scripts/`, `tools/`, `.github/workflows/` | Python, shell, Node, browser automation, OpenSSL test fixture and configuration. Development only | Only loopback runtime checks. OpenSSL creates a temporary trust fixture with no release or account key. Tooling and evidence are outside Trunk output |
| Build scripts and procedural macros | Cargo executes dependency build scripts and proc macros on the build host | Per-profile Cargo graph and inventory record declared links, build-script packages, duplicate versions, compiler floors and licenses. No build-host sidecar shipped |

cozy-chess supplies the rule fixture on both host and WASM. The MIT PGN candidate is a separate codec feasibility probe over a fixed nested RAV example. Its board semantics are not a production authority. Any production profile must apply the single cozy-chess legality boundary again when the real codec is implemented. The proof here covers the Task 1 fixture plus its measured artifact and graph, with broader audit required at the owning milestones.

The lockfiles include inactive target and feature entries. The per-target trees record selected profiles independently so inactive packages never count as shipped code. A metadata inventory is not a distribution permission. Consult actual package license files and NOTICE obligations before distribution.

The recorded RustSec scans found zero vulnerability advisories in either lockfile. They reported unmaintained `paste` (RUSTSEC-2024-0436) in the workspace and `chrono` (RUSTSEC-2026-0543) in the native lockfile. Re-evaluate with the owning dependency profiles before distribution. The shell graph includes MPL-2.0 packages, so distribution review includes their applicable source and notice obligations.

Task 9 retains the split Trunk build. The UI/worker transport, version handshake, queue, replay, deadlines and search run in Rust. Trunk startup, worker loaders and wasm-bindgen bindings account for all shipped JavaScript. The UI Cargo graph has the domain DTOs and no chess-bot dependency. The engine worker graph excludes UI, storage, networking and native shell packages. SIMD and shared-memory WebAssembly capability probes run only in the development browser harness. Neither probe nor a native engine process is bundled.

Task 11 adds the existing Rust `chess-bot` selector to the UI graph for bounded, local roster matchmaking. The UI dispatches search through the existing dedicated worker. Browser Crypto supplies entropy for practice game IDs and seeds. Rust owns the ID representation, seeded selection, game reducer and profile DTO validation. The web adapter writes IndexedDB, and the native redb adapter uses the same profile update contract. Neither adapter sends profile data to a service.

Task 12 embeds CC0 self-play records as static local data. Rust verifies the index and game hashes, uses the canonical chess reducer and PGN codec to validate selected games, and renders the shared board read-only. The Cargo authoring example and verification scripts stay outside the deployment profiles. Corpus browsing does not invoke a worker or open a network connection.

Task 14 runs the FSRS-6 equations, grading, scheduling, SHA-256 parameter IDs, and replay in Rust. Locked MIT-licensed `libm` supplies portable floating-point functions with its architecture feature disabled. The existing `getrandom` 0.2.17 supplies operating-system entropy on native and browser Crypto in the WASM worker. This boundary generates identifiers only. The development-only Python reference and WASM parity harness are outside the Trunk artifact.

### Task 15 client storage

The Rust IndexedDB adapter uses browser transaction events and the IndexedDB
`durability: strict` hint through the platform binding. WebView IPC adds the
`local_repository` command for the app-owned main window. It accepts a bounded,
closed request enum and opens redb only in the shell's app-local data directory.
The command exposes neither the database path nor arbitrary table operations.

Backup SHA-256, JCS number formatting and Ed25519 verification run in Rust.
The new runtime dependency families are `ed25519-dalek` 2.1.1 with the pinned
Curve25519 backend, `ryu-js` 1.0.3, `base64` 0.22.1, and `time` 0.3.55.
Fixture signing uses a synthetic key in the development example. The browser
driver and the Linux mount test are development tools and stay outside Trunk
and native bundle inputs.

RustSec reports RUSTSEC-2026-0620 against Curve25519 Dalek 4.1.3. Its affected
AVX-512 backend requires nightly in this version. The evidence uses the
repository's pinned stable toolchain. The advisory itself is retained in the
scan output. [RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2026-0620.html)

### Task 16 board presentation

The board geometry, presentation state, canonical transition mapping, focus,
player strips, clocks and display preferences are Rust UI logic. The local
`assets/opponents.css` sheet contains presentation tokens, responsive layout
and animation keyframes. Original CC0 vector silhouettes render as local SVG
nodes. The browser implements CSS animation, focus and media queries. The
shared Repository persists only enumerated visual preferences and flags in
IndexedDB or redb through the existing native bridge. The transition example and Python browser harness are
development inputs and stay outside the Trunk bundle.

### Task 18 offline arena

Rust owns the local game session, score and clock commands, worker identity
and deadline checks, recovery and Repository retries. Browser Web Locks
coordinate tabs over a single game ID. Repository revisions still decide
commits, including where Web Locks are unavailable. Web Audio runs a short
oscillator envelope selected from committed Rust events. AudioContext creation
starts in a user gesture. Vibration is opt-in and uses the browser's platform
API when present. These APIs add no remote host, asset, native permission or
runtime dependency. The Chromium instrumentation remains development-only.
### Task 22 PostgreSQL and TLS boundaries

The server owns authentication, bounded DTO parsing, SQL transaction orchestration
and authorization in Rust. Argon2id runs through argon2 0.5.3 and blake2 0.10.6.
getrandom 0.3 uses the native operating-system entropy provider. SHA-256 and
constant-time secret comparison use Rust crates. The password and recovery flows
do not call the TLS provider for application cryptography.

PostgreSQL 16.16 is a separate infrastructure process. SQLx 0.8.6 selects its
Rust PostgreSQL driver. The embedded up/down SQL files are declarative tables,
constraints and indexes. The separate psql script provisions the restricted role.
There are no stored functions, triggers or other application-side executables.
The lockfile's optional SQLite and MySQL drivers are outside the selected server
graph. PostgreSQL binaries and test tooling are outside all client artifacts.

Axum Server 0.9.2 and SQLx use rustls 0.23.48 with ring 0.17.14. ring's compiled
C and assembly and Windows system interfaces are limited to transport and OS
services. SQLx requires verified remote database TLS. The authenticated HTTPS
and WSS integration run uses loopback and a disposable certificate. The Windows
graph inventory records the actual versions, license expressions, build scripts
and linked-package declarations. Neither production WASM profile reaches the
server, SQLx, Argon2 or ring. Python, Playwright, openssl and PostgreSQL's CLI
programs run only in the verification harness. The HTTPS client trusts the test
certificate. The isolated Chromium context pins the fixture identity and bypasses
document CSP to run the test script from the actual loopback API response.

### Task 23 match authority

Rust owns the per-game mailbox, the server monotonic timebase, legal replay,
idempotency, the Elo transaction and receipt signing. The server reuses
chess-core and the receipt DTOs and canonicalization in chess-store. Ed25519
signing uses the existing ed25519-dalek Rust dependency. The server graph has
no IndexedDB or redb adapter. The SQL migration defines tables and constraints,
and the psql scripts assign separate account and match writer roles. Test-only
SQL injects a rollback fault and an isolated anchor fixture. OpenSSL verifies
the receipt signatures in the test harness. These tools and the private receipt
seed are outside the client artifacts.

### Main consolidation & cleanup updates

- Removed dead Task 1 `chess_store::web::probe()` and replaced `rexie` (`0.6.2`) in `legacy_practice` with direct `web-sys` IndexedDB bindings (removing `rexie` from `chess-store` and `Cargo.lock`); `chess_store::native::write_probe`/`read_probe` remain test/example-scoped (`native`).
- Removed unused `sha2` from `chess-bot` and made `chess-bot` optional on `chess-ui` (`web` feature).
- Modularized `crates/chess-ui/src/opponents.rs` into `crates/chess-ui/src/opponents/{mod,session,persistence,game_view,roster}.rs` without altering runtime JS/WASM boundaries.
- Removed unreferenced `src-tauri/icons/icon.png` while preserving bundled `icons/128x128.png` and `icons/icon.ico` referenced by `src-tauri/tauri.conf.json`.

## Task 27 offline preview

Rust owns update readiness and the visible installation controls. The only
additional shipped JavaScript source is [the service worker](../pwa/sw.js).
It handles installation, SHA-256 checks through the browser's SubtleCrypto
API, generation retirement and exact static cache routing. It has no game,
storage repository, account, signature or rating logic. Trunk's generated
module bootstrap is externalized unchanged. The compat loader and binding
use content-addressed paths. All required pieces, avatars, corpus and
evaluation data remain local in the existing Rust build. The rook icons
are original geometric artwork. Python packaging, Node compression, local
TLS keys and Chromium probes are development inputs only. No new crate,
native interface, model, provider, remote font or analytics service is used.

## PT-07 browser account surface

The opt-in account build uses Rust in `chess-connect` and the `account` binary of `chess-ui`. The owned HTML and CSS provide layout, pinned origin metadata and Trunk declarations. Generated WASM bindings use platform Fetch, AbortSignal, cookie handling and WebSocket transport. Only Rust owns request construction, decoding, session state and user actions. No handwritten JavaScript, remote executable content, native permission, provider, credential store or telemetry is added. The static service worker cache includes the installed account bytes and excludes all API routes. The optional loopback site loader serves a trusted local release manifest using the existing Rust TLS service. The offline app and native shell do not import the account client. Python integration and Node size analysis are development tooling.

See the [account runbook](product-transformation/pt07.md) and [graph and bundle evidence](../evidence/product-transformation/pt07/report.md). Only workspace dependency edges changed. All package versions and sources remain pinned.
