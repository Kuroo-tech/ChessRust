# Task 11 Bot Universe evidence

**Verified locally.** Task 12 is the next eligible Bot Universe task.

## Pre-flight and source

The clean `work` checkout started at `c9186482a45d1f82b691b22be9d36ce3dda491488c6fa8d221053fa7e508d6cb`. The direct prerequisite results for Tasks 3, 5 and 10 and their dependency chain matched their schemas, acceptance IDs and retained artifact hashes. The pre-edit audit reconstructed historical scopes and specification fingerprints with their original file modes. Task 10 scope matched the clean checkout. Earlier cumulative source changes were reviewed against the scoped native smoke and current regression gates. [Prerequisite audit](logs/prerequisites.log) · [Focused smoke](logs/smoke.log.gz) · [Source impact](logs/scope-impact.log)

| Fingerprint | SHA-256 |
| --- | --- |
| Source tree | `fea6d6a370b3b8844f85b3c25062ae65ff2e7204df351cdda60efa438a0c4d85` |
| Patch from base | `0c11f49902236b53c684ff3529ec565112a03088bb322e8bd9fe6783d943d713` |
| Canonical specification | `56e3a8bc27ec2cc99af8b958bed5a87cdff9bb402ce0ef4949abfd0f5a0de9d4` |
| Task scope | `6db02f7e37868f09b4530a89a67d762f1f97ebb64ca506bc6e19f12bccfcf069` |

The scope retains the prerequisite closure and includes the canonical spec, both lockfiles, target configuration, Rust and web assets, and in-scope verification tooling. Outputs and prior evidence are excluded from source scope. Worker schema and Task 11 manifest entries reflect the additive practice style enum. The prior worker choices and rating rules retain their existing behavior. [Result and exact commands](result.json)

## Acceptance

| Group | Status | Verification |
| --- | --- | --- |
| 11-A | Pass | 24 fixed fictional identities, six style families and verified original local SVG hashes. [roster](logs/roster.log.gz) · [assets](logs/assets.log) · [browser](logs/browser.log) |
| 11-B | Pass | Seeded branch selection, favorite bias within its band, direct challenge, cancel and fresh rematch IDs. [matches](logs/matches.log.gz) · [browser](logs/browser.log) |
| 11-C | Pass | Bounded, legal style distributions and no official anchor for any shipped profile. [distribution](logs/distribution.log.gz) · [matches](logs/matches.log.gz) · [wire-styles](logs/wire-styles.log) · [platform-windows](logs/platform-windows.log) · [platform-android](logs/platform-android.log) |
| 11-D | Pass | Standard and Chess960, persistent personal profiles, and no egress or fictional history counts. [browser](logs/browser.log) · [redb](logs/redb.log.gz) · [workspace-test](logs/workspace-test.log.gz) · [browser-regression](logs/browser-regression.log) |

## Roster and calibration

The roster has four profiles each for aggressive, defensive, tactical, positional, endgame and balanced/unorthodox play. Handles, public route slugs and typed IDs are fixed. Twenty-four original CC0 SVGs are embedded in the UI and pinned individually by SHA-256. Both variants support untimed practice and the nine realtime presets. Repertoire labels describe configured preferences. Personal records are derived only from completed canonical local games. Task 10 supplied no qualified anchor, so every roster entry stays practice-only for each variant and preset. The public human queue and official rating ledger were outside the Task 11 change. [Avatar asset receipt](logs/assets.log) · [Roster test](logs/roster.log.gz)

In each variant, 10,000 deterministic seeds produced 9,058 inner-band and 942 outer-band selections. In a paired run on the same seeds, the favorite was selected 1,346 times after being favorited, compared with 768 times before. Direct challenges bypass band selection. Game starts pin a game ID, bot ID, roster version, artwork hash, policy, engine, evaluator, seed and empty practice anchor. Rematches select current eligible policy and swap the human color. The browser uses cryptographic random 128-bit game identifiers. [Match and pinning receipt](logs/matches.log.gz)

The matched controlled sampler fixture used the same five exact legal continuations per variant, a fixed seed and 12,000 decisions per style and neutral baseline. The weighted candidates were chosen only after filtering legality, bounds, max centipawn drop and typed mate ordering. Personality multipliers reached at most 1.24. All six families measurably increased the frequency of their favored features. Mean selected fixture-score drops ranged from 19.02 to 21.02 cp. These are fixture estimates of move selection. Benchmark results support no claim about match strength, Elo or human-like agreement. [Style distributions](logs/distribution.log.gz) · [Native and Chromium worker parity](logs/wire-styles.log)

## Runtime, rights and rollback

Production Task 10 WASM was 6,744,022/696,739/352,382 bytes raw/gzip/Brotli. Task 11 was 10,221,404/1,062,348/505,641 bytes with the same compression settings. The avatar asset receipt reports independent SVG sizes. The 30-sample-per-build Chromium run compares worker startup, click-to-practice latency, main-thread CPU and memory under the same browser and CPU affinity. [Asset comparison](logs/artifacts.log) · [Runtime comparison](logs/metrics.log) · [Environment](logs/environment.log.gz)

Host default and explicit feature gates, all client WASM checks, production Trunk, the Linux shell build check and a disposable PostgreSQL commit/rollback regression passed. Windows GNU style decisions ran under Wine and Android x86_64 style decisions ran on an Android 15 emulator. Android arm64 linked against the local NDK. Physical arm64, installed Windows WebView2, installed PWA and distributed shell integration are later target gates. [Host and WASM profiles](logs/profiles.log) · [PostgreSQL](logs/postgres.log.gz) · [Wine](logs/platform-windows.log) · [Android emulator](logs/platform-android.log) · [Arm64 link](logs/android-arm64-link.log)

Profile persistence passed in Chromium IndexedDB and the native redb adapter. The native adapter test covered reopen and corruption preservation. Chromium verified favorite reload, separation of actual Standard and Chess960 W/D/L, cancel/rematch and zero requests during offline games. No private profile data leaves storage. Asset data URIs contain only bundled images. Rust owns selection, state, game transitions and storage, and the shipped CSS and SVG contain no executable code. The existing shell CSP allows the bundled data image source. [Purity](logs/purity.log) · [Offline browser](logs/browser.log) · [Native persistence](logs/redb.log.gz)

Revert the Task 11 source and rebuild the bundled UI and worker together. Retain the local opponent-profiles-v1 record and the original avatar assets.
