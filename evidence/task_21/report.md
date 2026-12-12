# Task 21 evidence

**Status `accepted-with-disabled-capabilities`.** Task 27 is next on the offline preview branch.

## Source and prerequisites

Preflight began on clean Windows `work` at `31717b3d6b64efb314389c18351378350892d6a5126897aead0d8f26145bb413` with `core.autocrlf=false`. Tasks 4, 13, 15, 16, 19 and 20 were verified through the historical source and dependency chain. Task 20 matched current source membership and both fingerprints. The audit records path differences in older scopes. Focused native chess-core and redb tests passed, followed by the existing production Task 20 Chromium workflow. All Python commands used the Windows environment at `C:/Projects/chessrust-venv/Scripts/python.exe`.

- Scope SHA-256 `2ac7b3f0bc2032308e5c769d78701fe33b747dea1138faaa6d6ee30759ce29b0`
- Specification SHA-256 `4bc504a4639d0a391940bd240197727458434c6a3ee7e9a179d63f981c17c9cf`
- Source tree SHA-256 `15d03b01fee5113f66b95d659babb037d1f49fe764493f9c8e3ac61b9ce61e17`
- Diff SHA-256 `72526d666548cfba37c2c5569e4ef50ad2058fa07107fc451f0784798ed99316`

The fingerprint includes prerequisite source closure, canonical contract and schema inputs, shared build inputs, tests, and both backend and UI sources. The change affects Study persistence and portable records, replay links, local game queries and the shared WASM UI. The retained commands and artifact hashes are in [result.json](result.json).

## Acceptance

- **21-A pass**. Study import, original and annotated PGN, custom FEN, revisions and legal tree edits round-trip without changing the archive or rating.
- **21-B pass**. Canonical Standard and indexed Chess960 mainlines, unique counts and finished denominators, source filters, cancellation and rebuild.
- **21-C pass**. World Explorer is disabled with a reason. Chromium exercised local Opening Explorer and its empty state offline.
- **21-D pass**. Chromium exercises keyboard control and six viewport widths and records requests while offline.

World Explorer has no compatible licensed dataset or qualified opt-in provider configured. The UI explains the disabled state and provides the local explorer. Replay sources are existing records, user PGN and the previously verified simulated corpus. Custom FEN studies have an internal immutable replay root excluded from the Library game list and opening counts. Study records still use the version 1 portable envelope, with optional tags and dates for compatibility. The in-memory index checks repository generation across the build, processes bounded batches, and exposes an explicit coverage warning if its memory limit is reached.

## Performance

- **task20-baseline**. UI WASM 4,071,815 raw, 1,121,815 gzip and 780,482 Brotli bytes. Worker 6,475,294 raw, 625,597 gzip and 270,487 Brotli bytes.
- **task21-production**. UI WASM 4,290,200 raw, 1,200,633 gzip and 832,802 Brotli bytes. Worker 6,475,676 raw, 625,525 gzip and 270,804 Brotli bytes.
- **explorer-interaction**. Explorer move input to rendered next position and paint checkpoint 65 ms.

The timing sample includes Playwright keyboard dispatch and a paint checkpoint. Production Chromium uses the loopback origin to load the app shell before testing disconnected operations. Windows gates exercise redb and check the Tauri shell. The existing native bridge has a 2 MiB serialized frame limit. Installed offline cold boot and package runtime qualification belong to Tasks 27 and 29 respectively.

## Purity, privacy and rollback

Rust owns the archive, index, legal moves, queries and UI state. The browser APIs provide timers, operating-system entropy, IndexedDB and explicit local downloads. Task 21 adds no dependencies, third-party data, network endpoints, rating writers or credentials. Restore the prior source revision to roll back the interface and keep user records and backups. Export Study records before using an older binary that predates the optional Study metadata fields.
