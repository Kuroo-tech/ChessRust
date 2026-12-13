# Task 29 offline native packaging

**Blocked. Development work only.** No release, signing, deployment, accepted commit or push. No support claim for any platform. The offline milestone cannot close. Task 24 remains independent and was not executed.

## Source and dependency impact

The initial clean work checkout, origin/work and detached qualification checkout started at 704ba993660c473a13f2635dc62f8157716a1a7f216a167b6dad42853f696b8c. The preflight ran on work before any edits. The isolated checkout preserves that baseline. The source identity in result.json covers all tracked and untracked inputs other than presentation README, evidence and generated files, including both lockfiles. The patch is against the original commit. Canonical inputs, rules, ratings, engine, storage schema and dependencies are unchanged.

The Task 27 validator checked the original result, scope, packaged bytes, logs, direct hashes and acceptance IDs. The milestone audit reconstructed Tasks 1–21, including 1 and 15–21. Preserved original results and reports are linked through the prerequisite hashes. Task 27 recorded Chromium 160.0.8195.19 and the same Windows/MSVC environment. Task 1's target exceptions expire here. The changed WASM probe and shell affect startup and the native boundary. Browser and native gates are repeated below. No changed engine algorithms or fixtures require a new playing-strength campaign.

## Acceptance

- **29-A incomplete.** Windows repository and probe process tests terminated real child processes at both commit boundaries. The application repository reopened revision 0 before commit and 1 after. The synthetic schema transaction abort and future-version rejection passed. No isolated size-limited filesystem was provided. The disk-full test remains explicitly ignored. Never run the fill fixture on a normal user volume. The required three-platform upgrade and recovery matrix remains NOT RUN.
- **29-B incomplete.** The browser and Windows results below cannot establish cross-target file recovery. Linux and Android workflows, input, rotation, back, file picker, premove, review, trainer, study, backup and restore remain NOT RUN. Offline play has no authority to submit official results. The shell has no server, account, rating-write or network command.
- **29-C incomplete.** See the threat assessment below. Physical and cross-platform runtime egress, storage and permissions remain NOT RUN.
- **29-D incomplete.** Linux x86_64 AppImage and Android arm64-v8a APK builds, checksums, ABI/runtime compatibility, memory pressure, latency and thermal measurements remain NOT RUN. No WSL distribution, Linux WebKitGTK host, Android SDK/NDK, adb or physical device was available to this runner. No emulator or viewport evidence substitutes for hardware. No Android signing key was used.

## Local threat assessment

The development identifier dev.chessrust.offline separates the profile from feasibility and production. The shell opens repository/chess_rust.redb under app-local data. Unix directory creation uses owner-only permissions. Windows relies on inherited profile ACLs. Protect local accounts and exported files. No database encryption or protection against privileged local processes is claimed.

Only the local main window receives the bounded repository permission. Navigation and command checks constrain the origin and application paths, including opponent profiles. Desktop popups are denied. No remote capabilities, arbitrary filesystem IPC, shell plugin, updater, localhost asset server, broad JS API, native engine or additional rating implementation. CSP confines workers and scripts to local assets with WASM compilation, permits local IPC transport and inline style attributes for the shared UI, and denies forms, objects, frames and base URLs. WebView file input and Blob export still require target-specific verification, especially Android SAF. Malicious documents remain untrusted typed inputs. Existing parser, replay and transaction tests exercise rejection. A compromised local document could invoke scoped local operations. Keep the remote boundary closed and retain backups.

The native runner uses a temporary WebView2 profile and a test-only loopback debugger. It cannot establish complete egress isolation. Browser measurements use the existing local test server. The package contains no test server or debugger configuration. No private play data or secrets are required.

## Dependencies and rights

No added runtime packages, art, models or third-party game data. The existing lockfiles, license metadata and feature graph are audited. RustSec database 9af89d8dc6de67777f9d58b78106c8add835ea2b, cargo-audit 0.23.0. Raw audits returned 1. RUSTSEC-2026-0620 affects the nightly AVX-512 path of curve25519-dalek 4.1.3 excluded by pinned stable Rust. The workspace also reported inactive libsqlite3-sys and rsa in the reviewed production graphs. Warning inventories remain in the logs. This is scoped reachability analysis, not an advisory-free lockfile or a distribution license certification. No SIMD, threaded worker or other optional acceleration enabled.

## Rollback

Close the development app before changing binaries. Preserve the entire app-private directory and portable backups. Do not reuse the feasibility directory or downgrade a populated schema. Rebuild from 704ba99 for the previous browser preview. Restore only validated compatible data. A package rollback with populated user data still needs real upgrade and uninstall tests.

## Windows 11 x86_64 execution

Windows 11 Pro 10.0.26300, i5-12450H, MSVC Rust 1.100.1, Trunk 0.22.2, Tauri 2.13.0, development CLI 2.13.1 in temporary tooling, WebView2 158.0.4370.61. WebView2 must be preinstalled. The installer skips acquisition. This is a tested configuration only. Minimum supported OS and WebView versions are unqualified.

The initial diagnostic build used an absolute Trunk path and attempted file navigation, rejected by the guard. The final configuration uses relative bundled assets. The initial spec scan saw a third-party CLI changelog under target. Moving the tooling outside the checkout restored the unmodified validator. Final spec validation passed all 189 fixtures. The workspace checks, format, lint and 90 workspace tests passed. The additional native storage run passed 11 tests with the disk-full exclusion described above. WASM, actual web and worker profiles, Windows shell check, release lint, navigation tests, production Trunk, static purity and both installers passed their build gates. The first executable smoke forced a page navigation with pending callbacks and logged transport warnings. The installed app used normal history navigation and reopened without those warnings.

Both NSIS installers are unsigned, local and development-only. The 0.1.1 fixture overrides only the version using target/task29/upgrade.json. Both versions use the current schema. No historical product upgrade is implied.

| Version | SHA-256 |
| --- | --- |
| 0.1.0 | 6f99bb783d3430ecd2284032eb4956e9e5b242b76257c5d8d0e6a1c74e65967b |
| 0.1.1 | b7401333f94dfad4dd969b65781a1d1634260d21e09137facb80c8febe273e85 |

Installed 0.1.0 per user, exercised Standard AI and Chess960 hotseat, rejected the old probe, malformed request and filesystem plugin, checked no ranked history and killed the process after save. A fresh WebView profile reopened the native library and exported a 6,784-byte backup. Offline Chromium imported it. The 0.1.1 upgrade preserved the database bytes and repeated the export and restore. The installed executable hash initially differed from the build output. An exact byte comparison verified only the Tauri bundle marker changed from UNK to NSS. See packagedbytes, signature and upgraded logs.

With WebView networking emulated offline after startup, a Chromium fixture restored into Windows redb, three imported records appeared, Review opened and a Study variation was created. The first Trainer test incorrectly attempted Again on a clean solve. The retained grade log shows the control was disabled. The corrected test asserts that restriction and saves Good after restart. No product grading rules changed. The uninstaller removed the binary and retained the database with identical SHA-256, as recorded in preservation. Synthetic test records remain in the isolated dev directory.

Windows limitations include full offline cold boot with the machine disconnected, OS-level egress tracing, native premove, interactive picker coverage, low-space behavior, ACL review, full workflow and long-session hardware qualification. CDP input injection and browser tests cannot close these. Instrumented Windows startup through a fresh temporary profile took 3,485 and 1,281 ms during the installed play test. These two observations include debugger connection and cannot establish a latency percentile.

## Browser regression and budgets

Chromium 160.0.8195.19 on the same Windows host passed Study, arena, board, update safety, asset validation, rollback, disconnected storage, practice, Review, Trainer and backup suites. The registered app reopened without the HTTPS listener. **Standalone appearance remains unresolved.** The headed run launched the registered app with worker and storage available, but the standalone media query was false. The headed assertion failed. Its content screenshot does not verify window chrome.

| Release bytes | Raw | gzip | Brotli |
| --- | ---: | ---: | ---: |
| Mandatory WASM | 10,777,411 | 1,829,578 | 1,106,251 |
| Full PWA | 10,886,872 | 1,853,124 | 1,126,450 |

UI 835,447 and scalar worker 270,804 Brotli bytes remain within 850 and 750 KiB. Total WASM is 255 Brotli bytes smaller than Task 27 and below 2 MiB. Full PWA decreased 275 Brotli bytes. The production worker hash is unchanged.

| Chromium milliseconds | p50 | p95 | Task 27 p95 |
| --- | ---: | ---: | ---: |
| Connected | 232.98 | 272.17 | 425.59 |
| Offline | 242.85 | 366.52 | 399.00 |
| Input to paint | 33.45 | 34.97 | 41.25 |
| Cancel acknowledgement | 36.29 | 87.34 | 66.52 |
| Termination | 0.08 | 0.10 | 0.14 |
| Worker recreation | 90.98 | 161.91 | 199.80 |

Thirty observations per timing and 60 frame intervals. None exceeded 25 ms for frames. JS heap sample 3,604,256 bytes. Cancellation p95 increased 20.82 ms and remains below the 150 ms gate. Input and recreation remain below 100 and 500 ms. These are descriptive samples, with concurrent build and test activity and no paired causal or confidence claim. See the retained runtime log for raw measurements.

## Reproduction and disposition

See result.json for commands, duration, exit codes, hashes and linked compressed logs. Run the host, web, browser, pwa and installed groups of scripts/task29-gates.ps1 in order, then security with CHESSRUST_AUDIT_ROOT pointing to the recorded cargo-audit and database, then native with the CLI installed under the temporary chessrust-task29-cli prefix. The Windows runner is for an isolated development repository only. Run play, portable, recover and grade against the installed binary in that order. Recovery consumes the synthetic browser fixture. Never use a personal repository. The result validator is scripts/task29-evidence.py.

Next offline work is to finish Task 29 on the actual missing targets. Task 28 depends on 29 and online prerequisites, and Task 30 remains blocked. No frozen specification changes.
