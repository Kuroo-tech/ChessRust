# PT-08 • Human multiplayer on local HTTPS

16–17 December 2026. Started on clean main at 004317630f6c14a5dca61555d9c4ef7e90314a97342745548e14b6de9675e44d, matching origin/main with five successful workflows. Three archive tags were preserved. No prior GitHub release or v0.0.1 collision. The earlier 0.1.0 was a development version. The testing series uses isolated test profiles, with no automatic downgrade. The [testing guide](../../../docs/testing-release.md) covers integrity, installation, the pinned origin, least-privilege roles, migrations, backup and recovery.

## Implemented and exercised

The Rust queue pairs human sessions with matching rules and expanding Elo bands. The shared reservation, player lock, cancellation and expiry path covers matchmaking and private rooms. Single-use random codes stay outside URLs. Both players confirm terms. Guests are casual only. PostgreSQL is authoritative for committed events, results and paired rating changes. The separate Rust client uses the shared board and legal history with server snapshots, sequences and receipts. No engine assistance is offered in active play.

Independent English desktop and Vietnamese touch Chromium contexts used secure cookies, CSRF and WSS against a real loopback Rust process. Real PostgreSQL exercised ACLs, revocation, expiry, migration rollback, dump/restore, session isolation, duplicate joins, cancellation races, stale commands, delayed delivery, simultaneous move/resignation, promotion with capture, castling, draw handling, checkmate, flagging, resignation and finalization. Standard and Chess960 covered rated and casual paths. A failed second write rolled back. A lost ACK and retries preserved one durable result. A restart with uncertain time closed the game with an incident and no Elo. Browser reload and simulated offline recovery took 843 ms and 828 ms in the last two successful production journeys. Recovery used the same game. An interrupted service left offline play available. No external network test.

[Desktop search](en-US-queue.png) · [game](desktop-game.png) · [result](desktop-result.png) · [recording](desktop.webm)
[Mobile search](vi-VN-queue.png) · [game](mobile-game.png) · [result](mobile-result.png) · [recording](mobile.webm)

Recordings exclude credential entry, recovery codes and invitation exchange. Touch evidence is browser emulation only.

## Interaction study

The [online surface](https://www.chess.com/play/online), [game setup](https://support.chess.com/en/articles/8609779-how-do-i-start-a-game-on-chess-com), [time selection](https://support.chess.com/en/articles/8584509-how-do-time-controls-work-on-chess-com) and [challenge cancellation](https://support.chess.com/en/articles/8648672-how-do-i-create-or-cancel-an-open-challenge) informed the adjacent setup panel, compact presets, visible search status and cancel action. The [friend flow](https://support.chess.com/en/articles/8588467-how-do-i-play-a-friend) informed the invitation entry point. ChessRust requires private code exchange and matching settings. No social graph or invented availability.

[Abandonment](https://support.chess.com/en/articles/8593801-how-does-game-abandonment-work), [resignation](https://support.chess.com/en/articles/8614799-how-do-i-resign-a-game-on-chess-com) and [postgame review](https://support.chess.com/en/articles/10328363-how-do-i-use-game-review-on-the-app) informed persistent player strips, clocks, connection feedback, explicit game actions and result hierarchy. Server deadlines, confirmation, reconnect and verified Elo follow ChessRust rules. Original art, board, navigation and branding retained. No third-party code or media imported.

## Production sizes on Windows

Brotli quality 11. Deltas compare with the owner-accepted policy baseline. [Complete measurements](bundles.json) include gzip and raw deltas. The [policy](../../../CONTRACTS/wasm-budgets.json) remains unchanged.

| WASM | Raw B | Brotli B | Delta B | Limit B | Used | Free B | State |
|---|---:|---:|---:|---:|---:|---:|---|
| Main | 4,033,404 | 866,555 | −19 | 1,310,720 | 66.11% | 444,165 | Healthy |
| Worker | 6,432,658 | 263,720 | −101 | 768,000 | 34.34% | 504,280 | Healthy |
| Account | 242,386 | 84,014 | +1,156 | 458,752 | 18.31% | 374,738 | Healthy |
| Multiplayer | 2,445,053 | 493,473 | +493,473 | 524,288 | 94.12% | 30,815 | **Warning** |
| Offline | 10,466,062 | 1,130,275 | −120 | 2,097,152 | 53.90% | 966,877 | Healthy |
| Connected | 13,153,501 | 1,707,762 | +494,509 | 3,145,728 | 54.29% | 1,437,966 | Healthy |

Multiplayer alone exceeds the main module's remaining margin at its measured standalone cost. Keeping it separate avoids ordinary offline and account-only initialization. Separate compilation shares Rust sources but can duplicate linked code. Standalone size is not a marginal linker estimate. Investigate Warning before adding more features. Explicit PWA installation caches static files only.

## Runtime and risks

Windows 11, i5-12450H, 12 logical processors, stable Rust 1.100.1 MSVC, Chromium 160.0.8195.19, PostgreSQL 16.16. In the PWA run offline startup p50/p95 was 383.51/435.80 ms, server-available readiness 411.70/445.28 ms. Input-to-paint p95 was 35.08 ms, cancellation ACK 36.55 ms, frame interval 16.67 ms, termination 0.145 ms and worker recreation 265.37 ms. Quiet old→new median readiness was 188→172 ms, warm reload 78.5→78 ms, main task 101.97→98.23 ms and JS heap 2.811→2.854 MB. Heap is a proxy. Reverse-order readiness was 187.5→187 ms, reload 78→78 ms. Earlier runs gave 187.5→203 and 211→203.5 ms. Preserve warm tails and the historical 1,046.3 ms concurrent-load failure. No threshold changes or claim that contention is fixed.

132 WSS samples p50/p95/p99 were 7.59/9.63/11.71 ms. With optional timing instrumentation, 60 commands per condition gave idle 2.655/4.508/12.744 and saturated 6.549/13.006/137.331 ms. Saturated p99 actor-to-durable was 130.411 ms, DB commit 1.239 ms, latest timer wake lag 0.663 ms. Ingress delay rounded to zero at millisecond resolution. The tail precedes commit completion and warrants tracing scheduling and lock waits. Earlier saturated p99 was 363.454 ms with concurrent builds and 24.01 ms in a quieter repeat. No evidence to assign all variance to a single worker. Admission returned rate limits during contention. Real disconnected flag broadcast bounds were 73.82–81.46 ms idle and 93.62–101.25 ms under queue load. Separate test-profile 64-way synchronized deadline bursts reached 2,867 ms and 1,581 ms on repeat. The persistent-fault model warns about starvation. Do not extrapolate these tests to public capacity.

## Scope, regressions and governance

All 25 original records have different scope. The compressed scope inventories retain original identity, changed membership and superseded generated outputs. Validate the 17-task closure (1–15, 22, 23) and 68 consumed groups through original integrity and supplementary current checks. No blanket requalification. Shared policy, DTO, graph and packaging changes exercised host tests, explicit WASM profiles, graph and purity, real account and game PostgreSQL suites, storage, authentication and offline browser regressions. No algorithm or strength claim changed. [Task 24](../../task_24/report.md) records only local acceptance. Applicable Task 26 session and integrity behavior was exercised. No completion claim for 26, 28, 29 or 30.

64 geometry cases, 150 responsive checks, keyboard and focus, both languages, 36-ply Review, 20 Review cycles, Analysis branching, Study, arena, board, IndexedDB, native redb, PWA install/update, origin isolation and offline egress passed in the recorded scope. Preserved failed runs include initial compilation and dead-code errors, two collapsed-board interaction failures, an incorrect PWA fixture location, missing guide links and incompatible reset settings and pair-band test data. Repairs retained the original gates. See commands in Task 24 and logs by identifier.

The 483-package production union was evaluated across actual features and targets. [RSA](https://rustsec.org/advisories/RUSTSEC-2023-0071.html) 0.9.10 remains locked through inactive sqlx-mysql. [curve25519-dalek](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) 4.1.3 is reachable. The affected nightly AVX-512 path is outside the pinned stable builds. Local cargo-audit was unavailable. Both raw CI audits reported findings and existing reachability policy passed. No new suppression. Reassess on compiler, flag, feature and dependency changes.

Windows testing NSIS built unsigned, installed, played with WebView2, reopened saved Review, resized and retained data across reinstall/uninstall. Disconnected boot, ENOSPC, picker and full upgrade coverage remain outstanding. Linux AppImage cold/reopen smoke passed under Xvfb in [native development CI](https://github.com/Kuroo-tech/ChessRust/actions/runs/49818771932). Interactive Linux and physical Android were not run. Android's initial Gradle dependency fetch received HTTP 429. No trusted signing or native online qualification. Withhold native downloads. Preserve CSP and scoped IPC.

[Initial workflows](actions.json) on adcaf29 passed except Web packaging. A restored output directory triggered the immutable packaging guard. CI now caches only compiler outputs under target, cleans generated web destinations and rehearses archives before tagging. Retain the guard. The [release contract](../../../CONTRACTS/12-quality-release.md) requires five green runs, a clean exact tag, read-only pipeline, bilingual notes, candidate checks and verified public downloads. See [GitHub](https://github.com/Kuroo-tech/ChessRust/releases) for publication status. Exclude public hosting, signing and PT-09. Rollback follows the Task 24 report.
