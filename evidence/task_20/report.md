# Task 20 evidence

**Status `accepted-with-disabled-capabilities`.** Task 21 is the next eligible task on the offline branch.

## Source and prerequisites

The clean Windows checkout began on `work` at `b7e377e77fe210c4a53feb96899616f214c37183687a92690771940e158eff4d` with `core.autocrlf=false`. The prescribed Python environment ran specification QA and Chromium. No virtual environment was created in the repository. The historical audit checked Tasks 4, 13–19 and their prerequisite closure, including accepted status, acceptance IDs, dependency hashes, original source bytes, path membership, scope and spec fingerprints, reports and retained artifact hashes. Task 19 matched the clean checkout exactly. Earlier path differences are in the audit. The native smoke covered Standard, Chess960, raw PGN and tree operations, Review, FSRS and redb transaction recovery. The existing production Chromium workflow repeated on the baseline.

- Scope SHA-256 `573cbbe8a90cc7068d5f7b700cf5ac5085141cc59dabef185f8fd2faf0ead251`
- Specification SHA-256 `9adcd553dd8cee6ea0d9d92c2eb50296d5f97f7e5585a82c3de187d62e441933`
- Source tree SHA-256 `26d287b47e885c8d35a270caf66f1d80827dbec0f0364cd792bc7ab08356d908`
- Diff SHA-256 `a6416ea3d01cc51106385afa62fe5453a829ed06cb564a749e83669cc071a425`

The scope includes the prerequisite closure, locked targets, canonical inputs, release and gate scripts, and the application and fixture paths. The changed inputs share the compatibility worker, board renderer, UI routing, repository and native IPC. Their host, feature-specific WASM, Chromium, purity, redb and Windows shell regression gates are listed with exact commands and exit codes in [the result](result.json). Earlier receipts retain their original identities.

## Acceptance

- **20-A pass**. Chromium exercised Quick, Standard and Deep Review, correct Standard and Chess960 IDs, real progress, cancel, reload and resume, White-perspective evidence and stale route protection.
- **20-B pass**. Chromium created and promoted a branch, saved a comment and mark, reopened the tree, deleted and undid the branch edit, and retained the raw archived PGN.
- **20-C pass**. Chromium accepted distinct verified mates, handled an incorrect move and hint, saved Again, Hard, Good and Easy, and appended a correction after reload.
- **20-D pass**. Chromium filtered Library games, previewed, cancelled and imported PGN, downloaded raw and annotated files, and recovered a backup on a fresh origin. Desktop and mobile workflows ran with keyboard and zero offline network requests.

The owner confirmed that Task 20 includes the Library import preview, export, backup and recovery screens required by 20-D. Backup recovery merges after explicit confirmation and preserves conflicts. The saved Standard and Chess960 game IDs are immutable inputs to the review worker. Cancellation finishes at a bounded ply checkpoint and resumes from the persisted prefix. The worker uses typed evidence, WinModel v1, uncertainty and per-side classification coverage. Great, Brilliant, WDL v2 and Syzygy retain their previously recorded capability status.

## Performance

- **task19-baseline**. UI WASM 3,408,313 raw, 901,640 gzip and 639,106 Brotli bytes. Worker WASM 5,133,931 raw, 436,412 gzip and 170,989 Brotli bytes.
- **task20-production**. UI WASM 4,071,815 raw, 1,121,815 gzip and 780,482 Brotli bytes. Worker WASM 6,475,294 raw, 625,597 gzip and 270,487 Brotli bytes.
- **review-resume-workflow**. Quick resumed from 5/20. Resume to completion 372 ms.

The timed review sample is a local workflow measurement. Separate device and packaged long-session qualification remain part of the later runtime tasks. The Windows Tauri gate here checks compilation and dependencies. Chromium is the exercised UI runtime. The existing native local-repository IPC still caps serialized frames at 2 MiB, so large transfers through the WebView bridge remain unqualified.

## Boundaries and rollback

Application state, search, rules, storage transactions, parsing and scheduling run in Rust. Browser file selection, local Blob download and dedicated-worker transport use scoped browser APIs. There are no new third-party dependencies or redistributed assets. PGNs and backups are user-triggered local transfers. Comments are escaped text, and offline review and trainer events never write an official rating or a receipt. Revert the Task 20 source commit to roll back the UI. The existing portable data format remains readable and user records must be retained.
