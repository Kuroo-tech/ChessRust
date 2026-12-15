# ChessRust product transformation

Baseline commit `54254dc` (`HEAD` before rebuild; server rating pools at `9cb291c`, initial transformation pass at `accd0a7`). The [numbered contracts](../../docs.md) govern behavior. Historical receipts and prior evidence in [evidence/product-transformation](../../evidence/product-transformation/report.md) retain their original meaning; rebuild qualification artifacts live in [evidence/product-transformation/rebuild](../../evidence/product-transformation/rebuild/report.md).

## Documentation index

- [Reference study and gap matrix](research.md)
- [Product architecture](product-architecture.md)
- [Visual design system](design-system.md)
- [Interaction design](interaction-design.md)
- [Implementation roadmap (PT-01 to PT-11)](implementation-roadmap.md)
- [Rating and migration runbook](migration-strategy.md)
- [Performance engineering](performance.md)
- [Qualification and test matrix](qualification.md)
- [Agent handover](handover.md)

Current completed scope covers slices **PT-01 through PT-06B**: design system, responsive app shell and router, dedicated Home, Computer & Local Two Players setups, board-first gameplay workspace, end-of-game panel, guided Game Review, Analysis board, supporting workspaces consistency, performance recovery, and responsive/accessibility qualification. Remaining slices **PT-07 through PT-11** (online client auth, human matchmaking queue & friends, verified standings, expanded puzzle catalog, Daily chess lifecycle) remain planned and are not marked complete.
