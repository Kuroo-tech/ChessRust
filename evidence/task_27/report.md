# Task 27 offline PWA preview

**Accepted with disabled capabilities.** All scoped Core groups passed on
Windows x86_64 with Chromium 160.0.8195.19. Task 29 is eligible on the
offline branch. Task 24 remains eligible independently. No deployment,
signing, native package or online service qualification is included.

## Source and prerequisites

The checkout started clean on work at 85dcb4478be0376b314e518b3192650660a16eb837c0329db836bd8a368dee82
with core.autocrlf false. Before implementation the milestone audit passed,
the Windows inventory matched Task 23 and the native core, bot and storage
smoke passed. The retained [audit](logs/audit.log.gz) and [smoke](logs/smoke.log.gz)
repeat those checks against the resulting work. Original reports and results
for 9, 15, 16, 18, 19, 20 and 21 and their transitive dependencies remain
unchanged. The audit reconstructs historical modes and path membership,
checks stored artifacts and prerequisite hashes, and lists added and
changed paths. Historical generated outputs are superseded by current builds.

- Spec SHA-256 4bc504a4639d0a391940bd240197727458434c6a3ee7e9a179d63f981c17c9cf
- Scope SHA-256 bc2c7936dbdcd8d6de3ea6997f01802ce626937263ef37f6a5c72ab52f157c97

Scope includes all source, tests, tooling, assets, toolchain, lockfiles,
build configuration and canonical inputs except the presentation README
and evidence. The global lockfile and receipt changes since Task 21 were
covered by workspace tests and fresh locked target checks. The web changes
affect worker loading and update readiness. Rebuilt Trunk and reran board,
arena, Study, storage and real worker workflows. No engine algorithm,
database schema, authority rule or asset rights changed. No historical
performance or optional capability was promoted.

## Acceptance

- **27-A pass.** [App registration](logs/installed.log.gz) and [TLS runtime](logs/runtime.log.gz)
  used temporary profiles and a single pinned test certificate. Chromium
  reported no installability errors. Its PWA registry installed and launched
  the app after browser restart with the listener stopped. Worker and reopened
  IndexedDB were observed at 563.5 ms. Headless standalone media query returned
  false. Desktop window appearance is unverified. A separate disconnected
  restart reached worker ready at 323.8 ms. Practice, hotseat, deep bot
  navigation, corpus, stats, Library, Review resume, Trainer correction,
  Study, Explorer and backup worked without a service or account.
- **27-B pass.** A same-length corrupted WASM update became redundant.
  The old cache remained intact. A distinct valid shell waited across two
  tabs and a Chess960 game. Rust also blocked checks during import preview,
  commit and backup. The [readiness test](logs/tests.log.gz) covers every
  combination including the future online input. The browser waits for all
  old clients to close. Activation and rollback retained repository keys.
  Saved study content, grades and partial Review reopened offline. Browser
  storage eviction remains a risk. The preview advises portable backups.
- **27-C pass.** HTTPS navigation and module workers were isolated with
  credentialless and require-corp. The header-free profile used compat.
  Positive, denied and opaque CORS probes used a separate controlled fixture.
  Cache contents matched the exact public manifest. Session, game, provider,
  export and query fixtures stayed uncached. A missing cached module failed
  closed without a network replacement. No application egress outside the
  release origin. Chromium can check /sw.js during navigation even with
  Playwright offline, so cold qualification also stopped the listener.
  Real account, provider and reconnect integration remains Task 28.
- **27-D pass.** [Bundle](logs/size.log.gz), [board](logs/board.log.gz),
  [arena](logs/arena.log.gz) and [Study](logs/study.log.gz) checks passed.
  Both variants used local practice without an official rating change.
  SIMD and threads remain disabled under Task 9 qualification. Scalar HCE
  is the tested fallback across all modes. No optional model or book shipped.

## Desktop measurements

| Release bytes | Raw | gzip 9 | Brotli 11 |
|---|---:|---:|---:|
| UI | 4,302,334 | 1,204,250 | 835,702 |
| Compat worker | 6,475,676 | 625,525 | 270,804 |
| WASM total | 10,778,010 | 1,829,775 | 1,106,506 |
| Entire static site | 10,887,471 | 1,853,323 | 1,126,725 |

Chromium estimated 10,905,854 bytes of origin usage after install including
10,894,336 cache bytes. The UI grew 2,900 Brotli bytes over Task 23 with
the registration bindings and readiness controls. Worker bytes are unchanged.

Core i5-12450H, release Trunk, local TLS, 30 samples per latency series,
nearest-rank p50 and p95. Raw samples are in the runtime log. These are
engineering checks on this machine without a population confidence claim.

| Milliseconds | p50 | p95 |
|---|---:|---:|
| Connected cached navigation to worker ready | 368.90 | 425.59 |
| Disconnected cached navigation to worker ready | 355.10 | 399.00 |
| Variant input through two animation frames | 33.06 | 41.25 |
| Cancellation acknowledgment | 19.59 | 66.52 |
| Termination | 0.10 | 0.14 |
| Worker recreation | 118.83 | 199.80 |

No interval exceeded 25 ms in 60 sampled frames. Explorer rendered at
50 ms. The separate single hotseat Playwright click-to-observation sample
was 118.6 ms and includes automation overhead. The bounded search reached
depth 3 with 4,000 nodes in 18 ms, about 222,222 nodes/s. CDP sampled
3,626,928 JS heap bytes and 1.55 s task duration. These samples do not
establish whole-process peak memory, physical Android or long-session results.

## Operations

[Build and rollback](../../docs/offline-preview.md) and [purity inventory](../../docs/purity-exceptions.md)
document the exact host requirements and browser boundary. Restore the
previous complete release, check for updates, then close all clients after
saving. Preserve IndexedDB and backups. The SW never stores private responses
or receives game data. No new dependencies or third-party art. The web
graphs exclude server and native storage dependencies. The [result](result.json)
records all gate commands, code and artifact identities, timings and exit
codes. The JSON schema applies to the result. The report is checked for
matching acceptance IDs and retained by SHA-256.
