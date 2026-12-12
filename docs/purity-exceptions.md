# Task 1 Rust purity inventory

| Boundary | Scope and source | Permissions and verification |
| --- | --- | --- |
| `index.html` | Owned HTML and Trunk asset declarations, web and native bundle | Loads the two local modules. Has no gameplay, state, storage, parser or network business logic |
| Trunk/wasm-bindgen | Generated `chess-ui-*.js`, `compat-worker.js` and `compat-worker_loader.js` (Task 1 fixtures used the `task1-worker` name) | Local runtime bindings and worker loader only. Artifact manifest and actual Chromium check verify what is shipped and requested |
| Browser APIs | Leptos CSR, `web-sys`, `js-sys`, Rexie and IDB | Rust code owns UI and messages, persistence decisions and value checking. Browser implements platform DOM, Worker and IndexedDB services. No Node runtime shipped |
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

### Task 19 Bot Universe

Rust resolves local profile and replay routes, limits retained view state,
validates replays, and builds and queries the history index. IndexedDB and
redb use the same projection and transaction rules. The index remains
outside the portable record set. Browser history, focus and scroll are DOM
services. Directory artwork and self-play data come from the existing
bundled assets, and the directory and statistics open no remote resource.

Trunk applies pinned Binaryen wasm-opt 131 to the UI WebAssembly at build time. The tool optimizes the compiled Rust module and stays outside the runtime artifacts.
