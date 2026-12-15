# Pool cutover

[Contract 4](../../CONTRACTS/04-unified-elo.md) defines rating policy. Keep the formula and provisional window for continuity. The neutral prior avoids manufacturing performance in an unplayed category. No representative comparison supports a Glicko-2 change.

1. Stop admissions, finish or adjudicate pending games, close writers and take a verified PostgreSQL backup. Keep historical public verification pins. Never copy private keys into evidence.
2. Run the migration owner’s migrate command. Version 3 refuses outstanding rated locks. Old account fields remain historical. NULL ledger pools identify legacy events and corrections. Existing receipts keep their exact bytes. Reapply runtime and match grants, including the revocation of the old account update grants.
3. Require readiness at schema version 3. Server reservations lock accounts by UUID, then the selected pool. A newly encountered pair gets default rows. Game and both pool events commit with the receipt. Corrections derive their category from the event and consume only that revision. Duplicate requests must return the same outcome.
4. Compare legacy rows and receipts, sample /v2/account and /v2/account/ratings/legacy, then run the two-user and recovery tests on a disposable clone. Old development profile clients need updating for the array response. The v1 receipt schema remains readable. Policy v2 binds the category inside the signed policy identifier.
5. Before new history, the isolated down migration is reversible after draining locks. The server revert command removes the entire schema and belongs only in disposable tests. With new events, stop writes and forward-fix or restore a verified backup with reconciliation. Never discard accepted matches.
