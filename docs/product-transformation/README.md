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

PT-01 through PT-06B established the offline experience. PT-07 and PT-08 added independently loaded account and multiplayer routes in the connected browser build, qualified over loopback only. The [v0.0.2 audit](../../evidence/product-transformation/ui-hardening/report.md) covers the replay fix, usability and offline packaging. See [distribution status](../testing-release.md) and [public releases](https://github.com/Kuroo-tech/ChessRust/releases). PT-09 through PT-11 have not started.
