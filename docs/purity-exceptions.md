# Task 1 Rust purity inventory

| Boundary | Scope and source | Permissions and verification |
| --- | --- | --- |
| `index.html` | Owned HTML and Trunk asset declarations, web and native bundle | Loads the two local modules. Has no gameplay, state, storage, parser or network business logic |
| Trunk/wasm-bindgen | Generated `chess-ui-*.js`, `task1-worker.js` and `task1-worker_loader.js` | Local runtime bindings and worker loader only. Artifact manifest and actual Chromium check verify what is shipped and requested |
| Browser APIs | Leptos CSR, `web-sys`, `js-sys`, Rexie and IDB | Rust code owns UI and messages, persistence decisions and value checking. Browser implements platform DOM, Worker and IndexedDB services. No Node runtime shipped |
| `src-tauri/` | Tauri v2 code generation, locally generated checkerboard icon, system WebViews, GTK/WebKitGTK, WebView2 and Android lifecycle bindings | Shell capability is limited to one Rust command on the local main window and a fixed app-private redb record. Shell graphs are inventoried, SDK and device verification recorded independently |
| Axum/Rustls | Server-only transport. `axum-server` opts into the ring provider explicitly. `ring` includes C/assembly and build code, metadata and target dependencies in the server profiles | Loopback HTTPS/WSS transport only. No application signing, chess, storage orchestration or domain crypto exception. No AWS-LC/OpenSSL provider in the Rust server graph |
| PostgreSQL/SQLx | PostgreSQL 17 is external infrastructure. Rust SQLx PostgreSQL driver and declarative SQL in a test | Disposable loopback DB with temporary table and transaction boundaries. No client DB or product SQL logic in the browser |
| `scripts/`, `tools/`, `.github/workflows/` | Python, shell, Node, browser automation, OpenSSL test fixture and configuration. Development only | Only loopback runtime checks. OpenSSL creates a temporary trust fixture with no release or account key. Tooling and evidence are outside Trunk output |
| Build scripts and procedural macros | Cargo executes dependency build scripts and proc macros on the build host | Per-profile Cargo graph and inventory record declared links, build-script packages, duplicate versions, compiler floors and licenses. No build-host sidecar shipped |

cozy-chess supplies the rule fixture on both host and WASM. The MIT PGN candidate is a separate codec feasibility probe over a fixed nested RAV example. Its board semantics are not a production authority. Any production profile must apply the single cozy-chess legality boundary again when the real codec is implemented. The proof here covers the Task 1 fixture plus its measured artifact and graph, with broader audit required at the owning milestones.

The lockfiles include inactive target and feature entries. The per-target trees record selected profiles independently so inactive packages never count as shipped code. A metadata inventory is not a distribution permission. Consult actual package license files and NOTICE obligations before distribution.

The recorded RustSec scans found zero vulnerability advisories in either lockfile. They reported unmaintained `paste` (RUSTSEC-2024-0436) in the workspace and `chrono` (RUSTSEC-2026-0543) in the native lockfile. Re-evaluate with the owning dependency profiles before distribution. The shell graph includes MPL-2.0 packages, so distribution review includes their applicable source and notice obligations.
