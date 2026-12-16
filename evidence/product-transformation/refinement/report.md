# ChessRust local product refinement

16 December 2026 · Windows x64 · main · [implementation 9c5db7a](https://github.com/Kuroo-tech/ChessRust/commit/9c5db7a8ac590b254e6ffb9da34d16ac88369e68390bbcbf45eb5634b3636380)

**Locally verified for the exercised Web and Windows journeys.** This is a cross-cutting product change after PT-06B. The [screen comparison](../../../docs/product-transformation/experience.md) distinguishes guest observation, official guides, local behavior and differences. The [handover](../../../docs/product-transformation/handover.md) records the next authorized boundary. The original 30 tasks and their results are unchanged.

## Keyboard follow-up after the first push

The first push `81b9cd1` passed CI, Security, Native and Server checks. [Web & PWA failed](https://github.com/Kuroo-tech/ChessRust/actions/runs/49719689992) on the next keyboard move with the first save pending. A queued browser toggle could arrive after the game panel was replaced. [ca612d8](https://github.com/Kuroo-tech/ChessRust/commit/ca612d8c31293aa0246b8ff262089cccf862583d531ab3b5cdc50f74c2e185fe) records the open state on activation and uses a separate effect to expose save errors. It preserves the user's choice when a successful save clears the error.

The new Chromium case opens the summary and selects e4 in one browser task, before that queued notification. It failed on the first build with the legal selector hidden. It passed on the revision, including e5, Enter, Space and the stored sequence. The original two-transaction test independently passed without a retry or a longer timeout. The Windows journey now checks the selector through Qxd5 and Nf3 before resizing and reviewing. See the [Windows frame](after/windows-keyboard.png), [follow-up log](logs/keyboard.txt), [artifact sizes](logs/keyboard-bundle.json) and [updated scope audit](logs/keyboard-impact.json).

The revised UI is 4,029,789 bytes raw and 864,988 bytes Brotli, leaving 5,412 bytes under the cap. Total WASM is 1,128,809 bytes Brotli. The revised PWA passed with 267.35 ms offline startup, 34.14 ms paint and 53.43 ms acknowledgement at p95. In eight new local pairs, median fresh readiness moved from 195.5 to 203 ms, warm reload from 93.5 to 125 ms and board input from 29.2 to 29.95 ms. The warm reload increase merits monitoring. Direction varied between runs. The recordings were refreshed. The comparisons and measurements below describe the first implementation. The follow-up measurements and command exits in the result file apply to the revised build. Both iterations leave the same canonical tasks and release limits in place.

## Starting point and method

Local main, origin/main and the remote HEAD of main matched `0b44d2fe47d517ad1d3cdb617150db3b43afaa86cfb7bb5ccf8c0a25a97fc1bd` with a clean working tree. This included the `70f6bd1` rebuild, with no additional online client package found. The external pre-change Git bundle passed verification. Its SHA-256 was `2b0bd9de9d6d4faa759e525d45d4ccd5e5d24064c401cb41d06694236a7e7f9d`. No branch, release, service or deployment was created.

Both snapshots used local production Trunk builds, test games and fresh Chromium profiles. The test host ran rustc 1.100.1, Trunk 0.22.2, Node 26.15.0, Python 3.12, Chromium 160.0.8195.19 and WebView2 159.0.4402.55. See [commands and exit codes](logs/gates.txt), [runtime excerpts](logs/runtime.txt) and [hashes and status](result.json). The two final build directories named ship-dist and rc-dist were compared byte for byte for all emitted top-level app files. They matched. Their packaged sites were checked separately. No output includes private profiles, the recovery database or native network traces.

## Visual evidence

Watch the [390 px touch journey](recordings/journey-390.webm) or the [1440 px desktop journey](recordings/journey-1440.webm). Both go through local play, completion, matching review and supporting tools. Use the [before](before) and [after](after) folders to inspect the same screen by name. Route images marked initial are captured before interacting with the page. Journey images reflect real actions. After completion, the initial and scrolled views are separate. The older journey captures used Playwright interaction scrolling and are unsuitable for measuring the initial position.

| Screen | Starting UI | Current UI |
|---|---|---|
| Home | [Phone](before/home-initial-390.png) | [Phone](after/home-initial-390.png) |
| Play Computer | [Phone](before/play-initial-390.png) | [Phone](after/play-initial-390.png) |
| Timed game | [720p](before/en-US-1280.png) | [720p](after/en-US-1280.png) |
| Vietnamese, landscape | [640×320](before/vi-VN-640.png) | [640×320](after/vi-VN-640.png) |
| Result | [Interaction](before/journey-result-390.png) | [Initial](after/journey-result-initial-390.png) and [scrolled](after/journey-result-scrolled-390.png) |
| Game Review | [Summary](before/review-summary-1440.png) and [coach](before/review-guided-1440.png) | [Summary](after/review-summary-1440.png), [coach](after/review-guided-1440.png) and [retry](after/review-guided-390.png) |
| Analysis | [Branches](before/analysis-branched-1440.png) | [Branches](after/analysis-branched-1440.png) |
| Puzzles | [Starter](before/train-mate-initial-390.png) | [Starter](after/train-mate-initial-390.png) and [FSRS grade](after/grade.png) |

## Gameplay geometry

The new check measures the visual viewport before any scroll helper. It tests every square, both identities, strips and clocks for positive dimensions, containment, text overflow and center-point occlusion. A real Blitz game plays e4 d5 exd5 Qxd5, then resizes in place. English dark and Vietnamese light ran independently. Board sides below are CSS pixels rounded to the nearest pixel from the English run. The [original](logs/geometry-before.jsonl) and [current](logs/geometry-after.jsonl) rows retain coordinates for both languages.

| Viewport | Before | After | Earlier problem | Current checks |
|---|---:|---:|---|---|
| 320×640 | 296 | 309 | Page displaced | Pass |
| 360×740 | 336 | 349 | Page displaced | Pass |
| 390×844 | 366 | 379 | Page displaced | Pass |
| 430×932 | 406 | 419 | Page displaced | Pass |
| 640×320 | 168 | 179 | Player strip clipped | Pass |
| 844×390 | 190 | 249 | Player strip clipped | Pass |
| 768×1024 | 460 | 456 | No clipping | Pass |
| 1024×768 | 420 | 519 | No clipping | Pass |
| 1280×720 | 536 | 518 | Strip and clock clipped | Pass |
| 1366×768 | 584 | 566 | Strip and clock clipped | Pass |
| 1440×900 | 704 | 698 | Strip and clock clipped | Pass |
| 1920×1080 | 704 | 878 | Unused height | Pass |
| 2560×1440 | 704 | 1152 | Unused height | Pass |

At 390×844 the original page started 65 px down. The board moved 3.83 px when captures appeared. The revised view starts at zero and the board rectangle stayed identical through all four moves in both languages. The grid now gives player rows and tools their actual height before allocating the square. On short desktop displays this costs a few pixels of board width. At 640×320 individual squares are small and secondary tools require panel scrolling. Long-name checks at 320, 640 and 1280 used substituted display text after genuine moves, without altering the stored game. Two rematches per locale produced fresh IDs and empty notation. [Critical time](after/critical.png) was observed before a real flag after 60.25 seconds.

## Acceptance and evidence impact

The table maps the exercised areas to all four original acceptance groups per row. It does not recertify entire tasks. See [per-ID historical status and scope intersection](logs/impact.json) and the [responsive audit](logs/a11y-responsive.json).

| Groups | Locally exercised behavior | Boundary |
|---|---|---|
| 15-A through 15-D | Native redb suite, IndexedDB quota pressure, migration abort and reopen with 1,005 games. Ten forced restore aborts preserved existing keys. | No schema or migration change |
| 16-A through 16-D | Layout, motion and special moves, touch, pen, keyboard, roving focus, preferences and real 200% Chromium tab zoom in [English](after/en-US-zoom-200.png) and [Vietnamese](after/vi-VN-zoom-200.png) | No human screen-reader sign-off |
| 17-A through 17-D | Drag and lost capture, legal keyboard input, [promotion](after/promotion.png), en passant, Chess960 castling, manual annotation, queued AI premove and cancellation, saved Study marks | No online premove qualification |
| 18-A through 18-D | Standard and Chess960 practice as both colors, stale worker response, Zen, flag, pause, result, shared-device draw and mate, recovery, two-tab ownership, audio and worker-failure fallback | Unrated only. Vibration API availability does not establish physical haptics |
| 19-A through 19-D | 24 simulated games, 21 personal games, 320 px profile with running clock, favorite and rival persistence, rotated replay through profile and Back, missing routes and zero offline requests | Simulated history remains labeled |
| 20-A through 20-D | 36-ply review, three key moments, both directions, accuracy, graph, PV, retry, checkpoint resume, equivalent mates, backup and 20 grade/undo cycles | Evidence-limited classifications and local training |
| 21-A through 21-D | e4 e5 and e4 c5 branches, engine completion, stale output cleared on switching, selected branch restored on Back, Chess960 annotations, Study reopen, Explorer counts and cancellation | World Explorer disabled |
| 27-A through 27-D | Local TLS, isolation policies, lost module, installed offline launches, two-tab digest failure, activation and rollback with a populated database | No hosted origin tested |
| 29-A through 29-D | Windows x64 release binary, WebView2 and redb, IPC rejection, special moves, resizing, capture, resignation and review | Partial. Task 29 remains blocked |

The responsive suite checked 150 route and viewport combinations plus ten routes at 2× DPR. It tested mobile menu Escape and focus return, keyboard movement and resignation cancellation. Sampled minimum text and nontext ratios were 5.29 and 3.29 on light sage and 5.36 and 3.62 on dark clay. These are sampled colors, not a WCAG certification. Localized setup, opponent descriptions, action labels and preference persistence were exercised. No full linguistic audit or assistive-device user study was performed.

The initial implementation exposed further defects. The notation selection could scroll the page, the retry view could reveal the answer, the advanced keyboard disclosure could close across plies, and replay orientation was lost through player navigation. These were fixed and retested. Analysis now returns to the same active game without exposing prior suggestions or starting a search. Review and the saved record retain their identity. A 20-cycle review test exercised graph selection, Quick/Deep/Quick changes, partial persistence and line resets. Study holds exploratory moves separately. No engine strength, classification or rating changes were made.

## Runtime cost and limits

| Production asset | Before raw / Brotli bytes | After raw / Brotli bytes |
|---|---:|---:|
| UI WASM | 4,014,708 / 862,291 | 4,030,694 / 865,454 |
| Compatibility worker | 6,432,661 / 263,821 | 6,432,661 / 263,821 |
| Stylesheet | 50,450 / 9,139 | 62,941 / 11,121 |

The UI grew 3,163 compressed bytes and retains 4,946 bytes under the 870,400-byte cap. The two WASM payloads total 1,129,275 bytes Brotli. Compare [Trunk inputs](logs/bundle-before.json) with [packaged assets](logs/bundle-after.json) by component. Packaging changes filenames and includes extra PWA resources, so whole-directory totals are not directly comparable.

Eight alternating Chromium pairs at 1440×900 used the same machine, routes and e4 action. [Raw local observations](logs/performance.txt) include the earlier run under load. In the last set the medians went from 211 to 195.5 ms for fresh-context worker readiness, 148.5 to 133 ms for warm reload, 130.61 to 118.86 ms for renderer task time and 29.5 to 29.6 ms for board input through two frames. Retained JS heap increased from 2,095,186 to 2,098,344 bytes. Heap is not process memory. The small samples and host load do not establish a speed improvement. The motion fixture now verifies 30 independent document time origins. Its keyboard-to-two-frame p95 was 24.4 ms and frame interval p95 was 16.8 ms over 60 intervals.

One parallel run missed the offline p95 limit at 1,046.3 ms. The repeat with fewer concurrent jobs measured 399.92 ms over 30 cached offline loads, 34.33 ms paint and 17.91 ms cancellation acknowledgement. Limits are 1,000, 100 and 150 ms. The heavier-load miss remains a risk. Two installed standalone launches without the HTTPS listener reached the worker and database at 546 and 563 ms. The first PWA harness attempt had an incorrect sibling dist directory. The final run uses the same directory convention as Web CI. [PWA data](logs/pwa.txt) preserves the measured failure and successful run.

## Native, ownership and rollback

Windows used an isolated Tauri application identifier and embedded the same ship-dist. WebView2 observed actual client bounds of 1280×720 and 900×900, plus emulated [1280](after/windows-1280.png), 768 and [390](after/windows-390.png) viewport widths. The local bridge rejected invalid requests. The launch fixture recorded zero TCP attempts outside its reserved port. Windows packaging, scaling across physical monitors and native file picker journeys were not rerun. Linux GUI and Android SDK, emulator and physical device checks were unavailable locally. Apple is outside scope.

Static purity, branding and icon gates passed. Owned product changes use Rust and CSS, with Python browser tooling and CI checks. No new shipped dependency, imported art, third-party UI code, external runtime request, upload, credential, privileged capability, server authority, storage format or public endpoint was added. Offline and fallback paths were tested. All data in captures comes from test journeys. Existing feature limits and the absence of an authorized live service remain unchanged.

All 25 retained task results passed their schema, manifest ID, dependency set and linked evidence digest checks. None of their historical broad scope fingerprints matches this working tree in full. Several generated assets are absent and the rebuilt Task 15 repository fixture differs from its historical hash. Historical reports were left intact. Current proof applies to the commands and artifacts here. Release qualification and unrelated benchmarks remain separate. The implementation can be reverted with normal reverts of ca612d8 and then 9c5db7a and regenerated static assets. Keep user databases and historical records in place. Follow the [Actions runs](https://github.com/Kuroo-tech/ChessRust/actions) for the pushed commit. CI conclusions are reported separately after the push.
