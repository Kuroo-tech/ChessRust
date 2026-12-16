# PT-07 · Browser connectivity and account sessions

The [implementation](https://github.com/Kuroo-tech/ChessRust/commit/29d8bcf4ca3cf2d696c76886e67612c481e2fbaf78494c4d54af56c0c49d5cbd) is verified on local Windows Chromium with loopback TLS, WSS and disposable PostgreSQL 16.16. The [runbook](../../../docs/product-transformation/pt07.md) describes the authorized boundary, session protocol, manual testing, rollback and focused design references. See the [desktop sign-in](account.png) and [Vietnamese mobile layout](mobile.png). The narrow viewport is browser layout evidence only.

## Scope and prerequisites

The owner accepted 88d4501 within its demonstrated scope. Review covered the [refinement report](../refinement/report.md), [experience comparison](../../../docs/product-transformation/experience.md), [handover](../../../docs/product-transformation/handover.md) and five actual Actions results. The [prerequisite checkpoint](prerequisites/report.md) retained all 25 originals. Historical fingerprints, referenced artifacts, acceptance IDs and prerequisite links were checked separately from schema validation. Every historical scope differs. Only the 17-task closure feeding 22 and 23 received supplemental local regression records. The [implementation delta](scope.json) rechecks those linked records and reports the exact changed inputs. The specification fingerprint is unchanged.

* Only two local dependency lists changed in Cargo.lock. All package sources and versions are identical. Build graph, host tests, client target check, both Trunk clients, worker, browser, server and security checks cover this change. No change to legal moves, search, clocks, evaluation, ratings, engine parameters, storage formats, game protocol, migrations, worker code or native ACL. Retain the checkpoint's differential, calibration and migration evidence within those boundaries.
* The Profile and Settings entry is conditional on a matching HTTPS origin. Check responsive gameplay, keyboard input, review hierarchy and retry, Analysis variations, Study, PWA update safety, actual worker jobs, late responses and offline launch. The browser suite exercised 150 viewport checks and a 36-ply review. Both account actions and the account module are absent from offline startup. Installation of a connected package caches the account assets like all other mandatory files.
* Server changes affect Tasks 22 and 23. Re-run both real suites, simultaneous deadlines and the new client journey. The Task 23 run exercised both variants, global lock, missing acknowledgement, transaction rollback, outage, restart and signed rating events. Its 132 loopback acknowledgements measured 3.18 ms median, 3.99 ms p95 and 8.91 ms p99. No external network qualification follows.
* The new browser suite checks explicit navigation, opener isolation, bad input, duplicate signup, failed login, recovery rotation, reload, real WSS, cross-device revocation, guest expiry, failed logout, retry, actual logout, offline access, static cache exclusions and request origins. The server suite covers false Origin, absent Origin, duplicate cookies, bearer rejection, multiple CSRF reads, logout and revoked cookies. No account token appears in the supplied screenshots or logs.

The [commands](commands.json) reference [local output](checks.txt) by key, with raw hashes before path sanitization. The workspace passed 93 tests. Disposable database tests also ran separately. Two intermediate checks failed. Clippy caught ambiguous assignment spacing in the visibility toggle and passed after correction. The PWA fixture required a sibling directory ending in `-dist`. After copying the same Trunk output into that layout, the unchanged update suite passed including rollback. Current verification uses `aclintweb2`, `acbuild2`, `acpack2`, `acbytes2`, `acjourney2` and `acpwa2`. Intermediate logs remain available.

## Measured installation cost

Before authentication, standalone probes with the locked bindings measured 5,250 bytes Brotli for a minimal string export, 7,078 with browser request construction and 23,669 with typed JSON. These figures describe independent binaries. They do not estimate incremental linking in Leptos. The accepted UI had just 5,412 bytes left. The account page therefore has its own Rust binary. The security graph checks that offline UI omits chess-connect and the account module omits chess-store, chess-bot and server crates.

| Production file | Raw bytes | Gzip | Brotli | Brotli cap |
|---|---:|---:|---:|---:|
| Main UI | 4,032,664 | 1,190,150 | 866,574 | 870,400 |
| Compat worker | 6,432,661 | 617,225 | 263,821 | 768,000 |
| Account | 239,589 | 98,925 | 82,858 | 458,752 |
| All connected WASM | 10,704,914 | 1,906,300 | 1,213,253 | 2,097,152 |
| Complete connected install | 10,920,984 | 1,966,711 | 1,267,678 | |
| Complete offline install | 10,639,230 | 1,858,089 | 1,176,479 | |

The main UI grew 1,586 bytes Brotli, leaving 3,826 bytes. No budget increased. The [complete file inventory](bundles.json) includes generated JS, CSS, worker, icons, manifests and SHA-256 values. The [result](result.json) records the separate local release server artifact. Native packaging was outside this web change.

## Performance and variability

The original parallel-build failure of 1,046.3 ms p95 remains recorded, alongside the lighter-load 399.92 ms and later 267.35 ms runs. The original eight-pair reload medians were 93.5 and 125 ms. Those earlier protocols and statistics are distinct from this investigation. The unchanged PWA suite measured 146.70 ms cached offline worker readiness, 33.85 ms paint and 102.65 ms cancellation acknowledgement at p95. The installed standalone launch without a listener took 301.76 ms.

The [timing comparison](timings.json) uses 30 alternating blocks per build, one foreground navigation or reload with zero or three simultaneous peer reloads, the installed worker cache and a disconnected server. Each run checks 120 different navigation time origins. See the full samples under each command key. Worker availability is measured from navigation start. The start and worker-duration percentiles are independent and cannot be summed.

| Worker-ready p95, ms | One navigation | One reload | Navigation with three peer reloads | Four reloads |
|---|---:|---:|---:|---:|
| Accepted baseline, first run | 80.75 | 86.33 | 119.38 | 124.75 |
| Offline PT-07, first run | 99.00 | 104.97 | 150.91 | 136.86 |
| Accepted baseline, later run | 158.93 | 203.96 | 351.13 | 340.02 |
| Offline PT-07, later run | 188.88 | 217.38 | 647.80 | 370.09 |
| Account assets installed, offline start | 219.35 | 213.24 | 365.18 | 326.02 |
| Accepted baseline, return run | 194.40 | 190.53 | 350.90 | 313.42 |
| Accepted baseline under simultaneous load | 816.56 | 454.73 | 642.31 | 836.85 |
| Offline PT-07 under simultaneous load | 793.20 | 516.02 | 808.43 | 845.97 |

The last two rows ran concurrently in separate browser profiles on the same host, with up to eight overlapping launches. Their four-tab warm medians were 417.57 and 431.09 ms. One baseline navigation reached 1,337.95 ms. One final navigation reached 1,122.19 ms and one final reload reached 1,354.80 ms. Each p95 stayed below 1,000 ms. The account-enabled row tests the installed static payload using the offline fixture's separate origin. The pinned server journey independently checks that the entry is visible and no account fetch occurs before navigation.

The unchanged baseline varied substantially across runs. Both time to worker creation and the worker's own startup grew under contention. No run initialized authentication on the game route. These observations support host contention as a contributor. They do not isolate the original cause, reproduce the exact earlier build load, rule out a smaller regression or close the slow-tail risk. Preserve the 1,000 ms gate and retest under a controlled load before release.

## Security and limits

[Security CI](https://github.com/Kuroo-tech/ChessRust/actions/runs/49800088369) passed the existing reachability policy. Both raw audit commands returned 1. See the [audit excerpt](security.txt). The [open Dependabot alert](https://github.com/Kuroo-tech/ChessRust/security/dependabot/1) remains. The only lockfile parent of [rsa 0.9.10](https://rustsec.org/advisories/RUSTSEC-2023-0071.html) is sqlx-mysql. The normal plus build graphs for server, connectivity, UI, account, worker and native targets exclude both. SQLite was also inactive. The existing curve25519-dalek 4.1.3 dependency is reachable. The [AVX-512 advisory](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) is backend-specific. The retained CI check requires the reviewed version and stable compiler. The local server build reported the simd backend. No audit suppression, crypto upgrade or graph override was introduced. Reassess after dependency, backend or compiler changes.

All five [implementation runs](actions.json) passed on 29d8bcf. See [Security & Supply Chain](https://github.com/Kuroo-tech/ChessRust/actions/runs/49800088369), [CI](https://github.com/Kuroo-tech/ChessRust/actions/runs/49800088245), [Server & PostgreSQL](https://github.com/Kuroo-tech/ChessRust/actions/runs/49800088095), [Native CI Checks](https://github.com/Kuroo-tech/ChessRust/actions/runs/49800088149), [Web & PWA](https://github.com/Kuroo-tech/ChessRust/actions/runs/49800088111). The [Ubuntu browser log excerpt](web-ci.txt) confirms the live account journey ran, including actual WSS, recovery, revocation and offline failure. Native CI covered compilation and scoped unit tests. The follow-up evidence and handover revision changes only documentation and evidence. Check Actions separately for that revision.

This is a product slice. Task 24 as a whole is unqualified. PT-08 has not started. Linux GUI, Android device, native account client, external staging, cross-network conditions and release remain unverified. The existing offline native shell and earlier scoped Windows journey remain separate. There was no deployment, tag, signing or release.
