# Task 1 evidence

**Status: verified-local. Next eligible task: 2, Canonical board, Standard rules and state machine.** Task 2 remains untouched.

The supplied archive was named `ChessRust.zip` and already had the required files at its root. It was integrity-checked, extracted into the empty checkout and removed. The first post-import command, `python3 tools/check_spec.py`, passed. It verified 7 schemas, 30 tasks, 120 acceptance IDs, 532 Markdown links and 183 structural fixtures. The canonical files remain unchanged.

## Acceptance

| Group | Outcome | Reproduction and evidence |
| --- | --- | --- |
| 01-A | PASS | Pinned Rust 1.100.1 and Cargo lockfiles. [Host build](logs/native-build.log), [fmt, check, Clippy, tests and WASM checks](logs/gates.log), [diff check](logs/difference.log) and [purity gate](logs/purity.log) |
| 01-B | PASS | Shared Standard and Chess960 fixture, including legal king/rook exchange and castle rejection under attack. Nested PGN RAV round-tripped on host and in the dedicated WASM worker. [Release build](logs/release.log), [Chromium smoke and samples](logs/browser.log), [target and license audit](logs/dependency-audit.log) |
| 01-C | PASS | Chromium committed in IndexedDB and reopened the exact fixture value on every same-origin reload. [Host redb](logs/redb.log) reopened the baseline after signal 9 before commit and the replacement after signal 9 after commit. [Loopback HTTPS and WSS](logs/server-runtime.log) passed three runs, including rejection of absent and wrong Origins. [PostgreSQL 17.12](logs/postgres.log) committed the first row and rolled back the second in a disposable DB. The native target runtime checks below remain open |
| 01-D | PASS | [Architecture decisions](../../docs/task-1-adr.md), [purity and rights inventory](../../docs/purity-exceptions.md), [Cargo profile graphs](deps/inventory.json), [bundle metrics](logs/bundle.log), [RustSec workspace](logs/rustsec-workspace.log) and [shell scan](logs/rustsec-shell.log), [result validation](logs/evidence-validate.log) |

The RustSec database revision was `b6bd079d7ce4e1ea314929f0f34728f9a4bef488`. Neither lockfile reported vulnerability advisories. The maintenance warnings were `paste` in the workspace and `chrono` in the shell. The measured browser graph excludes redb, PostgreSQL/SQLx, Tauri, the server and the TLS provider. Server transport uses rustls with ring. SQLx is confined to the current test profile. Browser traffic observed in the fixture was limited to same-origin assets. The intended product retains accountless, unrated offline play and one server-authoritative account Elo.

## Initial bundle and timing baselines

Chromium 156.0.8078.79 on the Cloud Linux x86_64 executor, 5 allocatable vCPUs and AMD EPYC 9V74. Trunk 0.21.14 used Rust 1.100.1, separate UI/worker feature sets, thin LTO and no wasm-opt. The browser used loopback HTTP with COOP/COEP. Each cold sample used a fresh browser context and each warm sample reloaded the same context. Both modules were fetched and run. These are fixture timings under a virtualized environment with no CPU isolation and no engine benchmark.

| Output | Raw bytes | gzip-9 bytes | Brotli-11 bytes |
| --- | ---: | ---: | ---: |
| UI WASM | 382,525 | 93,277 | 71,003 |
| Worker WASM | 1,799,720 | 184,817 | 104,024 |
| Total WASM | 2,182,245 | 278,094 | 175,027 |
| Whole bundle, including HTML and bindings | 2,233,958 | 289,170 | 184,638 |
| PGN fixture contribution, worker ablation | 211,763 | 59,344 | 47,330 |

The 2 MiB Brotli WASM budget retains 1,922,125 bytes of headroom. The PGN ablation disabled only the worker PGN fixture and produced identical UI files. Production codec choice and later bundle growth remain open.

| Timing, 30 cold and 30 warm samples | p50 ms | p95 ms |
| --- | ---: | ---: |
| Cold navigation to Leptos mount | 68.3 | 84.6 |
| Warm reload to Leptos mount | 25.3 | 38.4 |
| Cold worker handshake | 75.3 | 124.2 |
| Warm worker handshake | 45.1 | 85.7 |

## Scoped NOT RUN checks

| Check | Observed blocker | Owning gate |
| --- | --- | --- |
| Linux Tauri bridge and AppImage runtime | The [SDK check](logs/native-sdk.log) exited 101 because `glib-2.0.pc` was missing. GTK3, WebKitGTK 4.1 and libsoup development packages were absent in the host environment | Task 29, actual local WebView IPC, app-private storage and packaged offline launch |
| Windows x86_64 package and WebView2 | Cloud host is Linux and lacks a Windows/MSVC/WebView2 test environment | Task 29, actual Windows package, offline launch, IPC and storage |
| Android arm64 hardware and x86_64 emulator | Android SDK/NDK, adb, emulator, KVM and qualifying devices were unavailable | Task 29, both ABI paths and app-private redb after process death |

Task 22 still owns production server and database qualification. The local tests used a temporary TLS certificate and isolated database, with no signing of release artifacts, purchase, deployment or publication.

## Source identity and rollback

The checkout was unborn at start and remains uncommitted. The empty baseline content fingerprint is the SHA-256 of the canonical JSON list `[]`. [result.json](result.json) records the observed source, spec and scope fingerprints plus actual command durations, exit codes and artifact hashes. Fingerprints use a UTF-8 path-sorted JSON list of relative POSIX paths, octal file modes and file content SHA-256. Scope includes the whole structural checker input and locked source/build graph used in Task 1. Evidence and generated output are outside source scope. The native binary and Trunk output remain generated local artifacts.

[Reproduction instructions](../../docs/task-1-reproduction.md) include the independent runtime and target profiles. To roll back Task 1, remove its implementation and generated artifacts while retaining the imported specification. Its runtime probes stop their own browser, server and database and the fixture data is disposable.
