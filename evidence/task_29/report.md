# Task 29 native qualification · 2026-12-13

**Blocked.** Development packages only. No platform support or offline milestone approval. No signing, release, publication or merge into main.

## Source and scope

Main, work and both tracking refs were clean at 74f1d9f with core.autocrlf=false. The fetched annotated tag archive/task-29-native-recovery matched governance object 9478bff7f1dbe8b397a61fe136cfce46fdfbcb2dae99c5b04d9b2a934f7878f8. Its wrapper 4ba5b22 supplied the original Task 29 evidence. The branch starts at its parent 48f886c. Merge 7fa4424 resolved one native.yml conflict in favor of the protected matrix. A separate branch workflow runs the package probes. The tag retains the prior logs. This directory reports new observations only.

Result source identity covers all non-evidence inputs except presentation README in the scope hash. Local package source is unchanged from 7a4c2e2 through the recorded source commit. Subsequent changes affect the CI runner, qualification scripts and evidence. The canonical fingerprint is 4bc504a4639d0a391940bd240197727458434c6a3ee7e9a179d63f981c17c9cf. Frozen inputs and evidence for 1–23 and 27 match main. No change to rules, engine, Elo, storage schema or lockfiles.

The inherited Task 27 audit rejected this branch because it requires work. See audit.log.gz. The Task 29 audit reconstructs the historical inventory at 704ba99, including the retired task1.yml and feasibility capability. It verifies original hashes, accepted groups, prerequisite chains and retained artifacts for 1–21 and 27. It enumerates the scope differences against each direct dependency in latestPrerequisites.log.gz. Generated artifacts superseded by later builds are identified separately. Native IPC, repository detection and packaging changed, so we repeated storage, board, gameplay, Study, recovery, Review, Trainer, PWA and shell gates. The compact result links original prerequisite hashes. Task 1 platform exceptions remain open here.

## Acceptance

| Group | Verified subset | Missing Core evidence |
| --- | --- | --- |
| 29-A | Windows per-user installation, fresh-profile launch, process kill, reopen, same-schema upgrade and uninstall. Linux bounded tmpfs recovery. | Windows host-disconnected boot, isolated Windows capacity exhaustion, populated prior-schema package matrix, interactive Linux and physical Android installation, lifecycle, upgrade and rollback. |
| 29-B | Windows Standard AI, Chess960 hotseat, mouse, keyboard, annotations, promotion, castling, premove and cancellation. No signed ranked history. Library, Review, Study, Trainer and browser ↔ redb transfer. | Complete physical Android and interactive Linux workflows including portable restore, rating isolation and target file integration. |
| 29-C | Local capability and origin tests, parser rejection, WebView2 request restrictions, redb ACL, worker and browser egress checks. | Interactive Windows Open confirmation, host-level network isolation and trace, Linux and Android permissions, picker, workers, egress and IPC checks. |
| 29-D | Package hashes and toolchain details below. | Representative arm64 device latency, heat, memory pressure and lifecycle. Minimum supported OS and WebView versions unqualified. |

All four aggregate groups are not-run for the complete matrix. No exemption for mandatory runtime. Next eligible work is to finish Task 29. Tasks 28 and 30 remain blocked.

## Windows 11 Pro 10.0.26300 x86_64

Intel i5-12450H, MSVC Rust 1.100.1, Tauri 2.13.0 with CLI 2.13.1, Trunk 0.22.2, preinstalled WebView2 158.0.4370.61. NSIS skips runtime acquisition. The existing dev.chessrust.offline database was left alone. Both test versions use dev.chessrust.qualification and a separate product name. The 0.1.1 fixture changes only version relative to the qualification 0.1.0 configuration.

| Unsigned NSIS package | SHA-256 |
| --- | --- |
| Offline Dev 0.1.0, build only | 4782b840fca9ed793abe8111e675967a0af729f13e6c02fbf5291ba25b923b29 |
| Qualification 0.1.0 | 4801b099e54051f06f874a7857f013c6697f285eba5fc40cd59919b2cc267893 |
| Qualification 0.1.1 | 62478abee1c86e55464a7831d3385fd248b9e1227a5f7b2ada6d57542f3ba55d |

The upgrade preserved database SHA-256 4ff28df4c897971b05f13c98dbe76299d7b91573df593ea41145ac466918dedf. After additional workflows, uninstall removed the executable and preserved c21429f60dbedb8663274462182d4f77d1b27ffa30b45b09f2dec84cdf612c17. Synthetic records remain in the isolated profile. The installed 0.1.1 executable differs from the build by the UNK to NSS marker only. Directory and database allow ACLs were limited to this user, SYSTEM and Administrators.

All 30 cold samples started a new installed process with a fresh WebView2 profile and reopened Chess960 from redb. Process start to durable storage and compat readiness including debugger attachment measured **563 ms p50, 625 ms p95**. Samples use nearest rank on the same host and may benefit from OS caching. The harness reserves a non-listening loopback proxy and configures DNS failure and QUIC suppression before launch. Each trace confirmed the startup proxy, with zero WebView TCP attempts outside it. The harness checks local resource origins and then switches CDP offline. These observations cover WebView2 only. The host stayed connected. No machine-wide disconnect, reboot or full OS packet trace was performed.

Native backups of 3,693 and 6,158 bytes restored into disconnected Chromium. A browser fixture restored three imported games into Windows, Review opened, Study branched and the Trainer saved Good after restart. Playwright chooser rejected malformed JSON and previewed valid JSON. The separate real Open dialog appeared, but confirmation timed out across the WebView2 process boundary. See picker.log.gz and chooser-0.1.1.log.gz. No pass for that manual step.

The 90 workspace tests and 11 native storage tests passed, including process death before and after commit, future-schema refusal and upgrade rollback. One additional Windows capacity test was ignored. The medium-integrity host had over 406 GB free. No build ENOSPC occurred and no normal volume was filled. A dedicated size-limited Windows volume or elevated disposable VHDX is still needed. Run the ignored disk_full_preserves_generation_and_retry test only on such an isolated filesystem.

## Browser and production gates

The host fmt, locked check, Clippy with warnings denied, tests, five-client WASM, web and worker profiles, release Trunk, debug and release shell tests and lint, static purity and specification QA passed. Seven schemas, 30 tasks, 120 IDs and 189 structural fixtures passed. Chromium 160.0.8195.19 reopened the registered app without the HTTPS listener in 338.46 ms with standalone mode true. Worker failures retained hotseat fallback. Update rollback, import, populated storage and offline recovery passed.

| Production bytes | Raw | gzip | Brotli |
| --- | ---: | ---: | ---: |
| Combined WASM | 10,777,384 | 1,829,774 | 1,106,597 |
| Full PWA | 10,887,107 | 1,853,400 | 1,126,881 |

UI 835,793 and scalar worker 270,804 Brotli bytes are below 850 and 750 KiB. Combined WASM is 224 bytes above the governance baseline and below 2 MiB. In 30 browser samples per timing, p50/p95 ms were 183.09/324.55 connected, 173.93/188.27 offline, 33.23/34.99 input to paint, 36.16/108.51 cancel acknowledgement, 0.085/0.10 termination and 77.55/163.21 recreation. Frame p95 was 16.67 ms with 0 of 60 intervals above 25 ms. JS heap sample 3,538,284 bytes. Concurrent builds may affect timings. No causal or playing-strength inference.

## Linux and Android CI

The archive recovery probe is now branch-specific. Run 49130112969 was superseded during tool installation. In [run 49130521813](https://github.com/Kuroo-tech/ChessRust/actions/runs/49130521813), Linux initially exited 126 inside a user namespace. The corrected workflow mounts a 6 MiB tmpfs with privilege, checks the mount type, and executes the test as the checkout owner. The Android job produced an unsigned APK with SHA-256 35772f6a1b94d7e6b6ea89f2ea82740eb96515d5babec7c6eed2d8a69829a0ff. The workflow checks locked source, generates Tauri platform glue, uses the aarch64 target and inspects the APK. No signing credentials supplied.

[Run 49130806834](https://github.com/Kuroo-tech/ChessRust/actions/runs/49130806834) passed real capacity failure and retry. The configured 128×128 RGBA PNG and Windows ICO fixed bundle.icon. The AppImage built, but a 12-second Xvfb timeout left an empty XDG directory. That probe failed. The new probe sets a private HOME and XDG paths, starts a session bus and waits for a named window and nonempty redb on both launches.

[Final run 49131895854](https://github.com/Kuroo-tech/ChessRust/actions/runs/49131895854) passed both jobs on b53ed40, Ubuntu 24.04. The unsigned x86_64 AppImage SHA-256 is 739f01e46c1d6323aaf8b3ca94aef79b53cfc7fcfc5e2d7560286df5f3233bfe. Under Xvfb with WebKitGTK 4.1 dependencies and extraction mode, both cold launch and reopen showed the 800×600 window and the same 73,728-byte redb path. The enclosing directory was mode 0700 and the file 0644. DRI3 warnings occurred. This checks startup and private file creation only. No interactive rendering, gameplay or disconnected Linux claim. Linux builds produced differing AppImage hashes, so no bit-reproducibility claim.

The unsigned APK hash above matched across all three Android builds. The latest job confirmed lib/arm64-v8a/libchessrust_shell.so, minSdk 24, compileSdk and targetSdk 37, NDK 27.3.13750724 and OpenJDK 17.0.21.1. The release build profile was used solely to produce an unsigned development artifact. No installable signed APK or physical runtime claim.

The Windows host has no WSL distribution, local adb or configured Android SDK/NDK, and no available interactive Linux or physical Android target. On Linux, repeat disconnected launches, updates, uninstall, redb recovery, worker behavior, permissions, file selection and both-variant workflows in a real desktop session. On representative Android arm64 hardware, verify app-private redb commit/reopen and termination on either side of commit, disk-full retry, upgrade, airplane mode, background/resume, process death, SAF content URIs, keyboard, safe areas, rotation, back navigation, memory pressure, latency and thermals. Perform cross-device backup round trips and confirm no rating effects or unauthorized traffic. No emulator qualification. Build outputs in CI were ephemeral and not published.

## Threat model and rollback

The local main window has only the bounded repository command. The navigation guard rejects foreign origins, userinfo, ports, queries and unsupported routes. Desktop popups are denied. No HTTP asset daemon, server, arbitrary file API, telemetry, automatic updater or native engine. The app retains the scalar compat worker. Stale probe, malformed request and filesystem plugin calls were rejected. CSP restricts scripts, worker and IPC origins. Untrusted imported files require validation and explicit commit. Local profile ACLs do not protect against privileged processes. No database encryption claim. Debugger ports, proxy and logs are test-only. Only synthetic game data was used.

The icon was generated from the existing project icon using the Tauri CLI. No new runtime dependencies, game data, third-party art or model licenses. Static checks covered 120 Rust sources, the capability file, generated loader, licenses and selected dependency graphs. Raw cargo-audit 0.23.0 returned 1 against RustSec database 9af89d8dc6de67777f9d58b78106c8add835ea2b. RUSTSEC-2026-0620 concerns a nightly AVX-512 path excluded on pinned stable Rust. libsqlite3-sys and rsa were inactive in reviewed workspace profiles. Warnings remain in the logs. This scope review cannot certify all targets for release.

For rollback close the development app, preserve the complete private directory and portable backups, then remove the test binary. Rebuild the browser baseline from 74f1d9f. Never downgrade a populated database or reuse another profile. No historical product upgrade claim.

## Reproduction

Use C:/Projects/chessrust-venv/Scripts/python.exe and run scripts/task29-gates.ps1 groups preflight, host, web, browser, pwa, installed, security and native. Set CHESSRUST_AUDIT_ROOT to the extracted cargo-audit directory with advisory-db. Use Tauri CLI 2.13.1 under the temporary chessrust-task29-cli prefix. On a clean disposable profile run scripts/task29-package.ps1 with build, install, play, portable, premove, upgrade, portable, recover, grade, board, cold, picker, chooser, inspect and uninstall. The picker step needs the Windows dialog to select target/task29/fixture-backup.json. No automatic reset of retained game data. The run used a direct picker invocation as recorded in result.json. Commands and exit codes refer to local processes or the identified Actions jobs. Compressed CI extracts retain job links, step outcomes and relevant measurements. Run scripts/task29-evidence.py for schema, IDs, source, prerequisites and artifact verification on this build host.
