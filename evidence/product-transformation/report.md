# Human rating pools and offline player journeys

Scoped requalification of the affected Task 23 paths, plus UI regression evidence. Source accd0a7 includes server 9cb291c. See [results and open work](../../docs/product-transformation/qualification.md), [migration and rollback](../../docs/product-transformation/migration-strategy.md) and [research](../../docs/product-transformation/research.md). Prior evidence remains unchanged. The changed specification prevents automatic reuse. This does not accept Tasks 24–30.

## Reproduction and scope

Use Windows, Rust 1.100.1, Python 3.12 with UTF-8, Playwright Chromium 160, PostgreSQL 16.16, OpenSSL and the repository lockfiles. See result.json for commands, fingerprints, statuses and output paths. Command duration is null where not captured. The bundle check uses the CI measurement copy excluding .trunk-lock. Only synthetic accounts and isolated local clusters were used. No credentials, private user data or remote engine. The production server and public website were untouched.

- 23-A passed loopback legal moves, Chess960 castling, deadline adjudication and revision rejection.
- 23-B passed independent Blitz, Chess960 and Rapid settlement, global lock races, atomic failure, unsigned pool override rejection, AI rejection and legacy migration checks. Daily is classified only. Legacy preservation used synthetic SQL rows. It did not test a production database.
- 23-C passed signed receipt validation, negative signature, duplicate ACK, bounded WSS replay, restart and unchanged receipt after correction. Old receipts retain the v1 verification path.
- 23-D passed loss of database connections, deterministic retry, corrections, deadline fault tests, storage recovery and offline fallback.

The first sequential expiry runs completed 27/32 and 57/64 within the test window. Bounded concurrency across four independent actors passed the unchanged harness, including 132-ply games. One subsequent WSS run crossed a host clock gap and missed the 70-second test deadline. A fresh run passed without changing the timeout. A first immediate transition to Review reported a busy worker. A bounded retry now handles a rejected dispatch and the same journey passes. Initial tooling errors included the Trunk lock file in measurement, incorrect PWA sibling directory, Windows default text encoding and missing native frontendDist. The final runs used CI directory conventions, UTF-8 and the explicit Tauri frontend override.

## Runtime evidence

Each recording starts in a fresh browser context. The updated run filters opponents, tries a wrong move, requests a hint, solves three mates, starts a computer game, resigns, verifies the review ID, runs the local engine and opens the archive, analysis and settings. These short games demonstrate routing and state integrity. They provide no strength or accuracy calibration.

| View | Before | After |
|---|---|---|
| Desktop | [Recording](before/journey-1440.webm) | [Recording](after/journey-1440.webm) |
| Mobile emulation | [Recording](before/journey-390.webm) | [Recording](after/journey-390.webm) |
| Play | [Desktop](before/play-1440.png) · [Mobile](before/play-390.png) | [Desktop](after/play-1440.png) · [Mobile](after/play-390.png) |
| Opponent | [Desktop](before/profile-1440.png) · [Mobile](before/profile-390.png) | [Desktop](after/profile-1440.png) · [Mobile](after/profile-390.png) |
| Game | [Desktop](before/game-1440.png) · [Mobile](before/game-390.png) | [Desktop](after/game-1440.png) · [Mobile](after/game-390.png) |
| Result | [Desktop](before/result-1440.png) · [Mobile](before/result-390.png) | [Desktop](after/result-1440.png) · [Mobile](after/result-390.png) |
| Review | [Desktop](before/review-1440.png) · [Mobile](before/review-390.png) | [Desktop](after/review-1440.png) · [Mobile](after/review-390.png) |
| Archive | [Desktop](before/archive-1440.png) · [Mobile](before/archive-390.png) | [Desktop](after/archive-1440.png) · [Mobile](after/archive-390.png) |
| Analysis | [Desktop](before/analysis-1440.png) · [Mobile](before/analysis-390.png) | [Desktop](after/analysis-1440.png) · [Mobile](after/analysis-390.png) |
| Navigation | [Desktop](before/navigation-1440.png) · [Mobile](before/navigation-390.png) | [Desktop](after/navigation-1440.png) · [Mobile](after/navigation-390.png) |
| Settings | [Desktop](before/settings-1440.png) · [Mobile](before/settings-390.png) | [Desktop](after/settings-1440.png) · [Mobile](after/settings-390.png) |
| Starter puzzle | Unavailable | [Desktop](after/mate0-1440.png) · [Mobile](after/mate0-390.png) |

The design review found that the original mobile puzzle link occupied only the label column and board controls pushed the hint below the fold. The final layout spans both columns and keeps the exercise next to the board. The main navigation still starts with Play. Online and new competitive profile screens do not exist in this build.
