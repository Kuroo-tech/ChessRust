# Offline milestone audit for Tasks 1–21

The audit ran on Windows x86_64 from Task 21 commit `f8ebf58531b6f50bb6122d996e4aeb6f74c3c88d940d9d98e8340f071469851c` on `work`. It used Rust 1.100.1, Trunk 0.22.2, Chromium 160.0.8195.19, and the Python environment at `C:\Projects\chessrust-venv\Scripts\python.exe`. It verified the offline application as a development build. Installed PWA and native package runtime qualification are covered by Tasks 27 and 29.

## Evidence and gates

All 21 historical reports and results matched their repository snapshots. The result records passed the schema, acceptance ID, prerequisite hash, and original scope and specification fingerprint checks. The audit reconstructed Task 1's probe source from the early history and used retained file digests for the pre-commit Tasks 1–4. Missing or superseded generated output was tracked separately from retained evidence. The frozen specification and Task 1–21 evidence matched the Task 21 commit. [Audit output](../evidence/milestone_1_21/audit.log.gz) · [Gate receipts](../evidence/milestone_1_21/gates.json)

The workspace format, check, Clippy, test, and explicit client WASM gates passed. Native redb tests, backup schema parity, web and worker Clippy and dependency checks, production Trunk, purity, and the Windows Tauri shell compile passed. The audit used the existing Task 21 gates and ran the older board and arena scenarios against the same production build. The arena harness gained Windows Chromium selection. The sweep found no product regressions that needed a fix.

| Production WASM | Raw bytes | gzip bytes | Brotli bytes |
| --- | ---: | ---: | ---: |
| UI | 4,290,200 | 1,200,633 | 832,802 |
| Compatibility worker | 6,475,676 | 625,525 | 270,804 |
| Total | 10,765,876 | 1,826,158 | 1,103,606 |

At that milestone the production UI was **813.3 KiB Brotli** against the former 850 KiB limit. New builds follow [§11.3](../CONTRACTS/11-runtime-distribution.md). Total WASM is **1.05 MiB Brotli** against the 2 MiB limit. gzip level 9 and Brotli quality 11 were used for the development measurements. [Bundle output](../evidence/milestone_1_21/bundle.log.gz)

## Chromium sweep

| Scenario | Verified behavior |
| --- | --- |
| Arena and rules | Standard and Chess960 hotseat and AI on both colors, real clocks and flagging, stale worker reply handling, interrupted and resumed games, and local storage abort and retry |
| Board input | Mouse, touch and keyboard moves, promotion, en passant, three forms of Chess960 castling, marks and arrows, board flip, and a queued premove applied once |
| Bot Universe | Three-opponent traversal through real local simulations, replay state on back and forward, profile and game persistence, and local challenge |
| Review and training | Review cancellation and resume, immutable archive, variation editing and recovery, FSRS grade correction, backup export and restore |
| Study and Explorer | Reopened offline studies, custom FEN, PGN exports, exact filtered counts, index cancellation and rebuild, disabled World Explorer and working local fallback |
| Layout and egress | Keyboard actions, 320–1440 CSS px, short landscape, zero horizontal overrun in the checked layouts, and zero unauthorized requests |

Chromium loaded the production shell from loopback before going offline. The arena also injected broken worker assets and verified the hotseat fallback. [Board](../evidence/milestone_1_21/board.log.gz) · [Arena](../evidence/milestone_1_21/arena.log.gz) · [Bot Universe](../evidence/milestone_1_21/task19-regression.log.gz) · [Review and Trainer](../evidence/milestone_1_21/task20-regression.log.gz) · [Study and Explorer](../evidence/milestone_1_21/e2e.log.gz)

Task 22 begins the online branch. Task 27 is the next independent offline packaging prerequisite. The promotion is a source integration milestone. There is no published deployment or release.
