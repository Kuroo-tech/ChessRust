# ChessRust board visual baseline

See the [ChessRust design guide](design/README.md) for the visual specification and supplementary UX tasks.

The shared Rust board accepts canonical positions, typed move transitions and a view orientation. Practice, position analysis and corpus replay each call the same renderer. Focus and selection are stored as canonical squares. Practice defaults to the human's color at the bottom. Position analysis and replay default to White. A persisted flip rotates the board and the two player strips without replaying a move or touching the clock.

| Token family | Definition |
| --- | --- |
| Color and contrast | The light surface uses warm off-white and evergreen ink. The dark surface uses forest charcoal and light sage ink. System mode follows the browser color preference. Sage pairs `#dde8ce` and `#809c73`. Clay pairs `#f2dfc4` and `#bd886e`. Coordinates use dark ink on both squares. |
| Space | `--s1` through `--s6` use 4, 8, 12, 16, 24 and 32 px at the default root size. Gutter is 10 px minimum and grows with viewport width. Safe-area insets set the minimum edge padding. |
| Type | System UI at the browser default root size with 1.45 line height. Secondary labels use 0.875 rem. Clock numbers use tabular figures in a responsive 1–1.35 rem range. |
| Scale and layout | One 8 × 8 CSS grid with equal tracks and a square outer box. Small screens use one column. At 720 px the board and bounded side panel sit side by side, with an earlier breakpoint for short landscape. |
| Shape and elevation | 0.6 rem control radius, 1 rem panel radius, 0.35 rem board radius. One low-elevation shadow distinguishes surfaces from the canvas. |
| Focus and controls | Main controls have a 44 × 44 CSS px minimum. Squares share one tab stop. Arrows and Home/End move focus. Enter/Space selects. Escape clears selection. F flips the focused board. Board focus uses a two-tone inset frame. |
| Icons and pieces | Hand-drawn Classic and Geometric silhouettes use a 48-unit vector viewBox. Fill and stroke distinguish the sides. The board expresses selection with an outline, last move with bars, check with a dashed border and legal destinations with dots or capture rings. |
| Motion | 180 ms display interpolation, with immediate updates when animations are disabled or the OS requests reduced motion. A resize or flip ends the active presentation. Castling uses two typed paths, with stationary pieces kept at their canonical square. A captured piece fades at the actual capture square. A promotion shows the pawn in transit and the promoted piece on arrival. |

Clock text displays rounded-up whole seconds at 10 seconds or more, tenths below 10 seconds, and an untimed label when no clock is available. Active and low time use text. The strip exposes a timer without an automatically announced tick. Material shows the signed difference of the canonical position using P=1, N/B=3, R=5 and Q=9. Capture history uses legal commits. Accountless practice uses an unrated human label and a practice-only AI label.

Preferences use a typed `display_preferences` record in the shared Repository. Web stores it in IndexedDB. The local native window uses the existing scoped redb IPC. The record participates in the existing portable backup format. A prior standalone `board_flipped` preference supplies the initial orientation until a display record is saved. The settings surface reports persistence failure and retains the session's choices.

The Chromium screenshot matrix and measured contrast, board startup and key-input latency are retained with the Task 16 evidence. Physical Android rotation and system back are part of Task 29.

## Asset license

The original Classic and Geometric chess piece path drawings in `crates/chess-ui/src/board.rs` are contributed under [CC0 1.0 Universal](https://creativecommons.org/publicdomain/zero/1.0/). Existing linked [bot avatars](../assets/bot-avatars/README.md) retain their existing CC0 provenance. These are runtime-local resources. The application uses the installed system UI font.
