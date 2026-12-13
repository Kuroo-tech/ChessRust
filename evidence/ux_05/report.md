# UX-05 · Local play and discovery

[Receipt](result.json) · [baseline tablet](../ux_04/after/dark-768.png) · [aligned controls](after/dark-768.png) · [desktop](after/light-1440.png) · [replay](profile/mobile-personal-replay.png).

The prior board and shell receipts remain applicable outside the setup and player sheet. Local Web verification uses the final 5s build. An initial undefined color variable was replaced with the shared accent. A subsequent [320 px check](occluded.png) exposed a clock behind the sheet. The sheet now occupies only the board row and the regression measures both clocks for overlap. [Corrected view](profile/mobile-live-profile.png).

- **A** arena5s covers intro cancellation, both colors and variants, draw, mate, rematch ID, exact Review, real flag, background time, lease contention, failed save and reload.
- **B** tests5 includes the 10,000 seeded match test, fallback, direct challenges, exclusions and corpus replay. The unrated target remains 1200. Range widening is disclosed from the existing route. No rating or matchmaking change.
- **C** profile5s traverses three opponents, forward and back, refresh, favorite and rival, replay and missing data. The running-clock notice follows an anchored ongoing game. The clock advances with the sheet open. The native storage feature test reopens profiles and rejects corruption.
- **D** layout5s, board5s, profile5s and the PWA pass check bounded mobile and desktop presentation, offline assets, worker failure and cache recovery. No network, dependency, rights, telemetry or private data changes.

Installed Brotli set 1156167 → 1156261 B. PWA p95 in ms for offline startup 183.63 → 248.29, paint 34.495 → 34.23, cancel 98.195 → 115.51. Browser runs overlapped development checks, so these are budget observations only. Host gates include Windows shell compilation. Native runtime, remote CI and live services remain outside this local result. Revert the source commit listed in the receipt and rebuild offline assets without altering records. UX-06 is eligible.
