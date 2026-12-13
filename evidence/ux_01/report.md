# UX-01 · Identity and offline distribution

**Verified locally for web, PWA and asset inputs.** No native runtime claim. [Result and hashes](result.json) · [source scope](source.json) · [color](proof.png) · [grayscale](gray.png) · [mobile before](before/light-320.png) · [after](after/light-320.png) · [desktop before](before/dark-1440.png) · [after](after/dark-1440.png).

## Audit and impact

work, main and remote heads agreed at 74f1d9f. The separate Task 29 branch was 4155461. Its native changes stayed separate. The untracked Tauri generation and permissions files were excluded from staging and checked against their prebuild SHA-256 after restoring generated outputs. The canonical specification remains 4bc504a4…c9cf. Frozen AGENTS.md and docs.md cannot accept even a link under milestone-audit.py. README, CONTRIBUTING, workflow and the Task 16 guide link to [the design guide](../../docs/design/README.md). The repository license and DCO now exist, superseding the older stabilization note.

The original scripts/task27-audit.py exited 1 on retired Task 1 workflow inventory. The Task 29 reconstruction method checked all 24 original receipts, 96 groups, dependency links, historical scopes and retained artifacts against their Git objects. See historycheck.log. To repeat, copy the three .py.txt helpers under target/ux without .txt and run python target/ux/preflight.py. The comparison uses 704ba99 before CI consolidation. Subsequent lease, SW and harness changes require fresh UI and update checks. No new DB, server, legal move, scoring, storage, worker, FFI or runtime dependency change. The five CI workflows cover host, web, native, server and security. Remote CI and server integration were not run here.

| Scope | Observed baseline | Disposition |
| --- | --- | --- |
| 01 | Knight glyph, empty favicon, generated gold rook | Replaced in e2ea27a. Native title and bundle remain Task 29 work. |
| 02–03 | System preferences and Sage/Clay already work. Navigation wraps twice below the title at 320. Practice, Library, Train, Study, Position and Settings links precede setup, roster and a distant board. | Theme and hierarchy pending. |
| 04–05 | Common renderer, one premove, profile, replay, hotseat and real AI | Preserve reducer and clock. Mobile priority and feedback need work. |
| 06–08 | Review v1, FSRS, variations, Library and local Explorer exist | Contextual previews, grouped controls and localization pending. Keep Great, Brilliant, WDL v2, Syzygy and World disabled. |
| 09–10 | Local server receipts and offline PWA only | No public queue. 24-C lacks anchors and pilot. 25/26, 28 and 30 gated. Task 29 still needs a Linux package and interactive session, physical Android, Windows disk-full and disconnected startup, and authorized signing for release. |

## Acceptance

- **A passed.** Original path masters, outlined lettering and four variants. See proofs for 16, 24 and 32 px. Checked 192 and 512 PNG dimensions and safe circle, ICO directory, Android XML and local SVG references. The smallest size retains the three merlons but loses some separation along the base. [Asset inventory](../../assets/branding/manifest.json) and [rights and export](../../docs/design/brand-identity.md).
- **B passed.** Shell, README, embedded favicon and manifest use ChessRust. AX heading verified after fixing the split word. Chromium registered a standalone app and cold-launched offline in 268 ms. The existing native identifier, title and keys are untouched. No separate About page exists on this branch.
- **C passed for inputs.** Offline regeneration and byte comparison passed. Maskable and ordinary PNGs have separate hashed entries. Packaging rejects mismatched PNG hashes. Linux bundler, native adaptive masks and Windows installation NOT RUN under Task 29. Public brand clearance remains with the owner.
- **D passed.** See layout1.log, board1.log, arena1b.log, study1.log and ux1pwa.log for six widths, short landscape, browser zoom, reduced motion, touch, pen, focus, persisted settings, timed flag, reload, backup, Review, Trainer, Study, digest failure, update deferral, rollback and egress. First spec and arena invocations found a broken link in third-party Playwright documentation under target. Relocating the development environment outside the repository restored both checks. No test changes. Windows shell compile only with TAURI_CONFIG pointing frontendDist at the Trunk output.

## Comparison and rollback

Same Windows Chromium host, locked Trunk production build, Task 27 local TLS suite, 30 samples per timing and 60 frame intervals. Offline cached ready p95 180.88 → 177.35 ms, input to second frame 34.59 → 34.95 ms, cancellation acknowledgment 106.79 → 97.62 ms. UI Brotli 835569 → 835171 bytes, combined WASM 1106373 → 1105975, complete install 1126658 → 1145587. See both bytes and pwa logs for raw, gzip, Brotli, hashes, memory and samples. A single Explorer checkpoint took 346 ms during overlapping tests, then 49 ms separately. Hotseat automation observed one move at 102.4 ms. These warrant repeat measurement and do not establish a percentile. No speedup claim.

Baseline command trunk build --release --dist target/ux/base used the locked Trunk.toml. The baseline package used scripts/package-pwa.py with that directory and target/ux/before, then copied to target/ux/baseline/site alongside baseline-dist. Both exited 0. The baseline capture used the earlier ux-screens.py without the new heading assertion. The initial audit and baseline build durations were not instrumented. Historical results remain unchanged.

Rollback by reverting the brand source commit, rebuilding the complete site and delivering the prior compatible generation through normal update deferral. Never clear user storage. UX-02 is next. No push, signature, release or deployment.
