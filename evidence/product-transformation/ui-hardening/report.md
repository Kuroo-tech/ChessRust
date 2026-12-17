# v0.0.2 visual and interaction audit · 17 December 2026

The baseline is fe93a13, including the accepted offline design. See [native evidence](../../task_29/native-v002/report.md). Screens are independent test profiles. Live clocks, turn timestamps and bot selection can vary. The paired online images use the same two accounts, colors, sequence and viewport. Browser mobile views are Chromium touch emulation. Only the Windows frames are installed application captures.

## Priority findings

1. **Blocking replay defect, connected browser.** Reproduced the Next button containing Rust text in both languages. The unbraced comparison in the Leptos attribute ended the opening tag at the greater-than token. The disabled predicate was truncated and the click handler became text. Bracing restores both the predicate and callback. The integration test verifies localized Previous/Next, disabled boundaries, active move, stable board width and the four moving pieces at every cursor from 4 to 0 and back. It checks the durable move inputs and checkmate against PostgreSQL as well as the two terminal clients. See [before](before/desktop-result.png), [after](after/desktop-result.png), [ply three](after/desktop-replay.png) and [Vietnamese](after/mobile-result.png).
2. **Misleading result capture.** On f3 e5 g4 Qh4#, h4 already held the queen in the DOM while the one running animation offset it by −301 px per axis and +187 in the opposite orientation. After settling both offsets and animation counts were zero. No persistent position mismatch was found. New online checks wait for frames and finite board animations, verify square centers within one CSS pixel and capture settled results. No rule or interpolation change.
3. **Inconsistent online hierarchy.** The previous terminal view repeated the winner in the status area and split terminal details. One result card now groups winner, termination, receipt changes and New game. The header uses the existing mark and typography. Offline tokens, board, clocks and actions remain shared, with safe-area insets and larger primary controls. Queue, cancellation, ready, waiting, friend invitation, reload, interruption, resync, live action and completion ran over local TLS. Account sessions, recovery, sign-out and expiry remain in separate routes. No code or credential was recorded during registration.
4. **Review, Analysis and identification.** Retry text explicitly asks for another move from the same position. Analysis distinguishes engine line and variations, puts coordinate diagnostics under details and retains screen-reader output. Preserved evaluation direction, legal moves and keyboard controls. Settings now identifies the testing build. No strength or accuracy algorithm changed.

## Visual checks

Reviewed the baseline and updated captures for Home, Computer, two-player setup, midgame, Review, Analysis, Study, Explorer, Games, Profile, Settings, Mate in one, authentication, active online play and results. The existing Learn entry is offline Study. No empty course, invented rating or public queue data was added. Check the [mobile board](after/midgame-390.png), [guided retry](after/review-guided-390.png), [analysis branches](after/analysis-branched-1440.png), [Windows](after/windows.png) and [version](after/settings-version.png). [Desktop](recordings/desktop.webm) and [touch](recordings/mobile.webm) recordings start after registration and end before private invitation codes.

150 route/viewport checks, light/dark, English/Vietnamese, focus and Escape, keyboard input, roving focus, 200% real Chromium tab zoom (640 CSS px, 293 px square board), touch and pen, short landscape and long names passed. Connected checks include 320, 360, 390, 430, 768, 640×320 and 1280×720. The mobile result keeps the board first. Replay actions below the history may require scrolling. Android system insets, IME, rotation, native touch and back navigation still require hardware. Windows process termination preserved finalized data. An unfinished game is not guaranteed to resume.

## Measured impact

Windows production release, Brotli quality 11. Baseline deltas against the policy reference are in size3.log.gz. Multiplayer grew 811 bytes from the separate v0.0.1 release measurement of 493,067. No policy or runtime changes.

| Module | Raw | Brotli | Used | Remaining | State |
|---|---:|---:|---:|---:|---|
| UI | 4,038,436 | 867,892 | 66.21% | 442,828 | Healthy |
| Worker | 6,432,658 | 263,815 | 34.35% | 504,185 | Healthy |
| Account | 242,391 | 83,987 | 18.31% | 374,765 | Healthy |
| Multiplayer | 2,446,933 | 493,878 | 94.20% | 30,410 | Warning |
| Offline | 10,471,094 | 1,131,707 | 53.96% | 965,445 | Healthy |
| Connected | 13,160,418 | 1,709,572 | 54.35% | 1,436,156 | Healthy |

The exact body comparison found 216 matching UI/multiplayer functions (17,819 raw bytes) and 82 account/multiplayer matches (5,523 bytes). This counts binary matches including small compiler helpers. It cannot price semantic duplication or predict compressed savings. The account and game clients remain separate. Avoid cross-module serialization and initialization changes without a measured benefit. The production graph excludes chess-connect from ordinary UI and chess-bot from multiplayer. The offline worker failure paths retained playable hotseat.
