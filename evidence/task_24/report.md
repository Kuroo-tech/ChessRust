# Task 24 · Blocked pending human calibration

The local executor, queue and room tests use disposable PostgreSQL 16.16 and authenticated loopback HTTPS/WSS. The default service returns `practice_only` for ranked AI requests. No roster anchor qualifies for ranked use. The owner confirmed that staging and a consented participant pool are unavailable. The pilot has zero observations. Expected-versus-observed scores, human confidence intervals and drift are unavailable.

Section 4.6 requires a qualified anchor set for Core ranked AI. Sections 12.1.1 and 12.4 reserve `accepted-with-disabled-capabilities` for tasks with all four Core groups passed. The result schema also requires four passes and zero blockers for that status. The disabled runtime and deferred pilot therefore block Task 24 and Task 25. Task 27 is eligible independently. The Git index remains empty at the Task 23 baseline. [Rating contract](../../CONTRACTS/04-unified-elo.md) · [Acceptance rules](../../CONTRACTS/12-quality-release.md) · [Machine-readable evidence](result.json)

## Acceptance

| Group | Status | Local evidence |
| --- | --- | --- |
| 24-A | Pass | Two authenticated accounts matched. A second session could not duplicate a ticket. Cancellation raced reservation, expiry released locks and requeued the ready player, incompatible settings waited, and guest casual play produced no rating change. [Admission](logs/admission-postgres.log.gz) |
| 24-B | Pass | Invite terms, expiry, revocation, self-join denial and contested single redemption passed. The agreed Chess960 game used the shared actor, atomic account updates and signed receipts. [Admission](logs/admission-postgres.log.gz) · [Authority](logs/match-postgres.log.gz) |
| 24-C | Not run in full | The isolated native executor controlled both colors, charged elapsed time, replayed the seeded opening, rejected a client bot move and recovered from a forced worker unwind without Elo. The consented staging pilot remains deferred. [Bot execution](logs/bots.log.gz) · [Practice fallback](logs/admission-postgres.log.gz) |
| 24-D | Pass locally | Shared human-pair and anchor limits, duplicate admission, all-mode lock exclusion, cancellation, worker failure, human capacity and local load passed. The eleventh game at the same fixture anchor was denied across variants and aging the window restored admission. [Bot limits](logs/bots.log.gz) · [Capacity](logs/capacity.log.gz) · [Soak](logs/soak.log.gz) |

## Runtime and load

The Windows x86_64 host has an Intel Core i5-12450H with eight cores and twelve logical processors. Release binaries use the pinned Rust 1.100.1 MSVC toolchain. The installed PostgreSQL listener answered locally and required credentials. Restricted SQL roles in temporary clusters exercised migrations, grants, transactions, rollback, restart and restore. Disposable TLS certificates, seeds and database files stayed outside the checkout. No external service received load. [Listener](logs/postgres-listener.log.gz) · [Account regression](logs/postgres.log.gz)

The default binary ran 100 authenticated sockets and 50 simultaneous bullet games with the normal admission rate limits. Each game completed six moves and a resignation. All 100 rating events committed and no lock remained. Round-level move p95 ranged from 15.26 to 21.48 ms. The first connection ramp timed out during a handshake. The repeat allowed up to three attempts on timeouts and reached 100 sockets without using a retry. [First ramp](logs/capacity-retry0.log.gz) · [Completed run](logs/capacity.log.gz)

The separate fixture binary requires a loopback PostgreSQL connection to the test database and writer. Its three synthetic policy entries exercise engine admission only. Each search uses the native scalar policy with one thread and the tier's bounded node and memory budgets. This host reserves four active AI slots and rejects the fifth before start. The ten-job engineering target exceeds this host's headroom policy. The human capacity run and four-job measurements were separate. The fixture-only limit increase for the soak prevented repeat-game limits from ending the workload. The cap tests used the default limit of ten.

The driver used the same 24-ply human bullet sequence every 12 seconds. The idle phase ran seven cycles. The loaded phase launched four native turns per cycle across Standard and Chess960 alongside the human moves. This measures repeated saturation bursts and recovery. The server was not continuously at full CPU utilization. Other local gates overlapped part of the run. The elapsed phases include a separate disconnected one-minute flag each. [Idle samples](logs/idle.txt.gz) · [Loaded samples](logs/saturated.txt.gz) · [Resource samples](logs/resources.csv.gz)

The loaded phase ran for 1,801.16 seconds, completing 151 cycles, 604 bot searches and 3,624 human moves. The pool reached four occupied slots. No active ranked locks remained at either phase boundary. Percentiles below are in milliseconds, ordered p50 / p95 / p99.

| Measurement | Idle | Four-slot bursts |
| --- | --- | --- |
| WSS round trip | 2.735 / 4.859 / 8.998 | 2.627 / 6.169 / 10.345 |
| Ingress to ACK | 1.288 / 2.887 / 7.499 | 1.263 / 2.541 / 3.595 |
| FIFO wait | 0.002 / 0.004 / 0.005 | 0.002 / 0.005 / 0.007 |
| Actor to commit | 1.209 / 2.828 / 7.434 | 1.212 / 2.463 / 3.486 |
| PostgreSQL commit | 0.166 / 0.333 / 0.667 | 0.152 / 0.326 / 0.540 |
| Estimated actor to reply | 1.286 / 2.885 / 7.496 | 1.262 / 2.537 / 3.593 |
| Event-loop lag | 5.953 / 14.361 / 17.382 | 6.915 / 16.030 / 17.470 |

The disconnected clocks overshot their deadlines by 30 ms idle and 17 ms loaded. Search duration was 12 / 18 / 25 ms. Delay wake-up jitter was 3 / 14 / 16 ms. The maximum search used 20,000 nodes. Windows process samples at ten-second intervals during the loaded phase recorded a peak working set of 34,062,336 bytes and 57.97 cumulative process CPU seconds at the last sample. The measured p95 stayed below the 50 ms server target. This run supports retaining the shared process on the tested host.

Queue time starts at authenticated mailbox insertion. Actor-to-commit includes processing and database work. DB commit covers the final PostgreSQL commit call. The raw actor_ack_us marker precedes ACK assembly. The table estimates actor-to-reply using paired ingress-to-dispatcher times less FIFO wait. WSS includes JSON validation and the local network round trip. The loop lag measure is the lateness of the 100 ms watch timer and includes scheduling and earlier watch work. The single flag sample per phase is descriptive. The server admission threshold and OS scheduling results apply to this host.

## Reproduction and scope

Work began clean on `work` at `85dcb44` with `core.autocrlf=false` and resumed from the uncommitted Task 24 tree. The audit verified the dependency closure, retained hashes, historical scope membership and specification fingerprints. Task 23 matched the initial source. Earlier scopes include intervening offline and authority changes. The native policy, storage smoke, actor regressions and browser runs exercised those paths. Scope covers all source, tests, protocol fixtures, assets, toolchain and build inputs under the repository identity rules. The result records the original commit and current diff, scope and spec hashes. All frozen canonical inputs match the Task 23 baseline. [Audit](logs/audit.log.gz) · [Native smoke](logs/prerequisite-smoke.log.gz)

The Task 23 isolated transaction fixture originally used an unknown random bot identity. The executor rejected that missing style and aborted the fixture. Its test now uses the stable Cinder Kite identity and retains the original transaction and move rejection assertions. The fixture build is copied to `target/task24/fixture.exe` before the default release build. Reproduction uses the commands, durations and artifact hashes in the result. The logged fixture executable and default server have separate hashes. [Operator notes and pilot design](../../docs/task-24-server.md)

Workspace formatting, check, Clippy, tests, locked WASM, explicit web and worker profiles, Trunk and Windows shell gates passed. The production manifest matches Task 23 byte for byte. Combined WASM measured 10,765,876 bytes raw, 1,826,158 gzip and 1,103,606 Brotli. Chromium exercised the real worker, recovery, study and board. Initial cross-tab and resignation-control timeouts are retained alongside the successful unchanged arena repeat. Successful runs reported zero unauthorized requests. [Bundle](logs/bundle.log.gz) · [Arena](logs/arena.log.gz) · [Board](logs/board.log.gz) · [Study](logs/study.log.gz)

Rust owns the executor, protocol, limits and authoritative state. PostgreSQL and TLS are documented infrastructure. Fixture drivers, timing output and fault injection stay outside shipped clients. No third-party data, private player records or new licensed assets were introduced. Early resignation signals support review without automatic scoring changes. Quiesce and back up any upgraded database before rollback. Preserve signed receipts and official events and discard the isolated fixture clusters. [Purity inventory](../../docs/purity-exceptions.md) · [Graph](logs/graph.log.gz)
