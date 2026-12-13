# UX-07 · Study and variations

Verified locally over a6f4b50. [Receipt](result.json) · [Study before](../ux_06/review/review-320.png) · [mobile keyboard focus](journey/path-320.png) · [desktop](journey/path-1440.png) · [mode matrix](../../docs/design/interaction-design.md).

The existing tree editor is shared by Review and Study. The displayed comparison root now drives the variation controls during inspection. The prior editor node could disagree with the displayed board. Returning to analysis selects a copy. The path retains at most six ancestors plus the root and the current position. A native disclosure handles continuations at every width.

- **A** paths7 checks legal Chess960 descendants, keyboard focus, ancestor jumps and branch disclosure. review7 and study7 cover Standard moves, promotion of branches, confirmation, undo, annotations, persistence and reload. No game mutation or rating path added.
- **B** paths7 compares original PGN and reimports annotated output. study7 exercises invalid FEN, hostile plain text, RAV and custom roots. Review backup runs in a fresh browser context. Native store tests use the native feature.
- **C** cycles7 checks legal playback, graph selection, cancellation, profile invalidation, unchanged rows and accuracy. Branches retain the existing offline analysis capabilities. No independent MultiPV worker was added.
- **D** tests7 checks 1,000 games and transpositions. study7 runs real local indexing, unfinished records, filters, cancellation, repair and empty states. World Explorer stays unavailable. No new dependency, external call, data export or artwork.

A missing Rust namespace was corrected before the final build. Windows compilation only. Remote CI, native package and online verification remain separate. Revert the source commit in the receipt while retaining all tree revisions. UX-08 eligible.

Installed Brotli 1159569 → 1161719 B. PWA p95 offline / paint / cancel 189.01 / 34.355 / 99.15 → 194.98 / 34.25 / 102.14 ms. Explorer input checkpoint 40 ms on both builds.
