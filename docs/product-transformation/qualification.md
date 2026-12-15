# Development qualification

Baseline 824c737. Server 9cb291c. Player experience accd0a7. This is a scoped development change. Older task reports describe their original source only. [Evidence and recordings](../../evidence/product-transformation/report.md).

## What changed

| Area | Baseline | Tested change |
|---|---|---|
| Ratings | One account score, one ledger revision | Server-derived human pools, per-pool peak and results, private history, game-linked corrections. AI reservations are rejected. |
| Play | Disabled online control, numeric target and plain roster | Accountless game setup, difficulty filtering, style labels, computer and shared-board actions, first-session puzzles |
| Completion | Side-based result and two actions | Player-relative result for computer games, termination, rematch, new game, archive and Review |
| Review | Debug-formatted result, engine internals and a possible busy worker | Readable outcome, expandable diagnostics, bounded worker retry and jumps to the three largest confidently classified mistakes or blunders |
| Training | First puzzle required a reviewed game | Three original mate-in-one positions with hints, legal retries and alternate mate acceptance. Separate FSRS cards and grades remain intact. |

## Verification matrix

| Environment | Result and limit |
|---|---|
| Windows host | Workspace checks, tests, Clippy and formatting passed. Native redb and Tauri compile, Clippy and unit checks passed. No installer or interactive native acceptance in this run. |
| Chromium 160 on Windows | Release WASM. Layout checks at 320, 360, 390, 768, 1024, 1440 and 844×390. Light and dark, emulated touch, keyboard, move and annotation gestures, premoves, clocks, profile, recovery and offline review exercised. Physical touch, high DPI, zoom and all large-monitor combinations remain open. |
| PWA | Registered Chromium app launched offline in English and Vietnamese. Cache integrity, interruptions, activation and rollback tested with disposable origins. |
| PostgreSQL 16.16 | Disposable loopback TLS/WSS. Account auth, two-human settlement, flags, ledger isolation, signatures, faults, corrections, backup and restore passed. Test reservations used server tooling. No deployed public queue or production clients. |
| Linux and Android | Local interactive Linux desktop and physical Android tests not run. CI compile checks alone cannot qualify devices. |
| External service | No staging credentials or public deployment used. Internet matchmaking, live friend invites, Daily settlement, verified public leaderboards and abuse operations remain unqualified. |

## Measurements

Eight alternating clean contexts per build in Chromium. The quiet rerun measured median navigation to worker-ready at 226.5 → 195.5 ms. A concurrent run reversed the direction (203 → 226.5 ms), so no startup speedup is claimed. Library click to two frames measured 28.7 → 29.4 ms and e4 input to two frames 27.4 → 27.05 ms. The paint checkpoint is a proxy. The packaged app had 0 of 60 frame intervals above 25 ms and offline restart p50/p95 of 211/277 ms.

Main renderer task time increased from 136.41 to 158.47 ms. Used JS heap at readiness increased from 3,067,732 to 4,684,610 bytes. Explicit collection reduced this difference to 2,324,300 versus 2,551,478 bytes retained. Both runs showed increased task time and retained heap. Profile initial view allocation before adding more home content. These measurements exclude process RSS and native overhead.

UI WASM raw 3,814,821 → 3,845,909 bytes and Brotli 797,284 → 806,209 bytes. Combined WASM Brotli 1,065,835 → 1,074,733 bytes remains within budget. Retained scalar/HCE, no dependency changes or claims of improved engine strength.

## Further qualification

Keep the product in development. A dedicated Home, a real two-client queue, invitation rooms, Daily lifecycle, eligible standings, expanded profile and archive, full learning catalog and integrated editor still require work. No fabricated capabilities or visual score. Product owner usability review, staging and device validation remain open. No new network provider, external art, service credentials or application runtime. The existing rsa lockfile alert remains open. The server dependency query found no active path and the GitHub security workflow checked reachability.
