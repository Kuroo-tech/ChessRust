# UX-06 · Review and playback

Local Web result over ca6883b. [Scope and commands](result.json) · [legend and scoring source](../../docs/design/interaction-design.md) · [before](before/review-1440.png) · [desktop](review/review-1440.png) · [mobile](review/review-320.png) · [Vietnamese evidence](journey/vi.png).

- **A** The existing v1 classifier and accuracy calculation remain untouched. tests6 exercises same-root evaluation, both sides, uncertainty, mate and thresholds. English and Vietnamese move labels and model loss follow browser language. Technical details and other existing controls remain in English.
- **B** review6 exercises the worker with a draw, missed mate and Chess960 castle. cycles6b uses reduced motion, moves on both sides, explicit playback and graph seek. It compares stored rows, keys and accuracy after the preview. Only an explicit save may create an analysis branch.
- **C** Twenty fresh cancellation and resume pairs reached partial checkpoints in cycles6b. A profile switch during playback discarded the previous line. review6 covered reload, changing game ID, worker completion and a separate tree round trip. Quick resumed in 345 ms from 5 plies versus 365 ms from 5 before. Single observations are descriptive only.
- **D** No new labels outside the supported v1 set, active human assistance, classifier changes, external calls or runtime dependencies. Great, Brilliant, WDL v2 and tablebases remain disabled. Tests include worker fallback, IDB recovery, disconnected play and cache rollback.

Installed set Brotli 1156261 → 1159569 B. PWA offline, paint and cancellation p95 in ms 248.29 / 34.23 / 115.51 → 189.01 / 34.355 / 99.15. Same desktop and fixtures. Windows compile only, no new rights or privacy boundary. Native runtime and remote CI remain unverified. Cancel the job and revert the source commit in the receipt without deleting checkpoints. UX-07 eligible.
