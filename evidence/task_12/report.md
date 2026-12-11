# Task 12 Legal AI-vs-AI history corpus

**accepted-with-disabled-capabilities.** The next eligible task is Task 13.

## Pre-flight and source

The clean `work` checkout was `e389290ced844afec91662699b38c9458eaaddc9f292e4540acd7650f52d5b15`. Task 4, 6, 10 and 11 result schemas, acceptance IDs, dependency receipts, retained artifact hashes and historical scope/spec fingerprints were verified. Task 11 scope matched the checkout. The pre-flight logs list changed earlier inputs. Focused notation, search and Bot Universe tests ran before the edit. Host, per-profile and cross-target regressions rechecked shared integration after the edit.

| Identity | SHA-256 |
| --- | --- |
| Source tree | `6e8e24aae4d4f7e25aca6664d5733c5c1a63605642d767cff18ee7306d507728` |
| Patch from base | `f4ad2b9bd9a6d6b05bcd1fa18a2f11745e2b21e7247575be32d9aa938a370c0d` |
| Canonical spec | `56e3a8bc27ec2cc99af8b958bed5a87cdff9bb402ce0ef4949abfd0f5a0de9d4` |
| Task scope | `96ecc679b90d2ccb96704dbb51f0eb8fa1bf1a8d2a2439ed64beaaf560ca39ca` |

Scope includes the prerequisite closure, full structural spec inputs, workspace, native shell, locks, fixtures, browser tools and corpus assets. Evidence and generated outputs are excluded from source hashes. Exact commands, environment, exit codes and artifact hashes are in [result.json](result.json).

## Acceptance

| Group | Status | Result |
| --- | --- | --- |
| 12-A | pass | 24 distinct legal simulations cover both variants and all 24 bots in one connected graph. |
| 12-B | pass | Repeated release authoring reproduces every asset byte. Canonical PGN and canonical moves replay to the recorded outcomes. Personal history remains distinct. |
| 12-C | pass | The indexed CC0 assets fit the initial budget. Browser corruption fallback preserves local practice and the retained snapshot keeps its original Study tree binding. |
| 12-D | pass | Generation runs explicitly through a native Cargo example. The offline shipped reader remains usable with extra generation disabled. |

## Corpus and bounds

24 unique games, [16, 8] Standard/960, [14, 1, 9] White/draw/Black, 2830 plies, 24 connected bots. Both bots use their pinned practice styles and targets with one scalar search thread. The harness limits each turn to 8,000 nodes, each attempt to 512 plies and 30 seconds, each pair to four attempts, and the full run to 240 seconds. Wall time only cancels attempts. All published games completed on the first attempt. The single draw was automatic fivefold repetition. The assets record untimed games, pinned practice-only anchors, actual terminations, replayable transcripts and canonical PGN. Source SHA-256, compiler, versions, seed, sequence and per-game checksums are in the asset manifest.

Roster source + 24 avatars + corpus raw/gzip/Brotli: 285517/35634/24909 bytes. Corpus raw/gzip/Brotli: 255521/27647/18948 bytes. The roster component uses all of the Rust source file as a conservative bound. Actual production WASM bytes across UI and worker were 10,221,404 → 10,944,122 / 1,062,348 → 1,167,180 / 505,641 → 567,580 (raw, gzip and Brotli, before and after). The reader verifies the manifest and pack when opened, pages 20 summaries and decodes one selected record. The Chromium comparison uses 30 samples per release build on the same host and CPU affinity. Task 11 is listed first. [Raw metrics](logs/metrics.log.gz)

- warm worker startup p50/p95 165.4/185.98 ms; practice click-to-result p95 1380.71 ms; page JS heap peak sample 36454924 bytes; main-thread task CPU p95 12.69 ms; Chromium process VmHWM by type (KiB) {'browser': 224320, 'renderer': 328880, 'GPU': 93564, 'network.mojom.NetworkService': 135464, 'storage.mojom.StorageService': 54040}
- warm worker startup p50/p95 169.7/189.41 ms; practice click-to-result p95 1367.71 ms; page JS heap peak sample 37858132 bytes; main-thread task CPU p95 12.57 ms; Chromium process VmHWM by type (KiB) {'browser': 226176, 'renderer': 329032, 'GPU': 95904, 'network.mojom.NetworkService': 137668, 'storage.mojom.StorageService': 56152}

## Purity, storage and rollback

The data is original engine self-play under CC0-1.0. The static assets and Rust replay add no runtime dependency, external engine, worker request, user data upload, or official rating event. No PGN contains an invented date or clock. Browser corruption testing verifies that practice and favorites still save through the existing IndexedDB path. The canonical Study tree remains bound to a self-contained snapshot of the original game across a corpus version change. Full Study authoring and backup integration belong to their owning tasks.

Extra generation is disabled because cancel, thermal and active-rated checks do not yet have a qualified in-app path. The tested fallback is the immutable offline corpus. Windows GNU and Android x86_64 replay tests run under Wine and an Android emulator. Android arm64 is compile/link tested. Physical Android arm64, installed Windows WebView2, installed PWA and distributed shell runtime are later package qualifications.

Revert Task 12 and rebuild the UI and worker. Preserve version 1 assets or the pinned game snapshot paired with the study tree. The corpus does not write profile or rating data.
