# Task 24 • Local queue and private rooms

17 December 2026. Verified locally for the human lobby in the Rust server on disposable PostgreSQL 16.16 and two browser sessions. Only the admission and live game scope of PT-08 is qualified here. The [PT-08 record](../product-transformation/pt08/report.md) and result.json contain measurements, failures, commands, hashes and exclusions. No public capacity or later milestone is certified.

| Group | Local observations | Log identifiers |
|---|---|---|
| 24-A | Independent cookie sessions, compatible rule selection, widening bands, concurrent cancellation versus reservation, expiry, abort and requeue. No substitution when alone. | mpfinal, mpadverse, mptest3 |
| 24-B | Authenticated, expiring single-use invitations. Rejected stranger, incompatible terms, self-join, reuse and revoked capabilities. Duplicate concurrent join converged. Ranked Chess960 used the same durable match and Elo path. | mpfinal, mp23f |
| 24-C | Rejected ranked computer and pool override before reservation. Casual games wrote no rating events. Account and writer permissions and rollback checked on real PostgreSQL. | mp23f, mp22f, mpfinal |
| 24-D | Shared active seat exclusion, five-game pair cap, operator signal, 150 and 350 point bands, bounded admission under competing traffic, disconnected flag, timer lag and database timings. | mpfinal, mptraceidle, mpadverse, mpdeadline, mpdeadline2 |

## Evidence boundary

Task 22 and 23 results retain their original hashes. The historical audit covers the complete 17-task chain and its 68 groups. The host gate consumes the workspace and the specification gate reads every canonical input. The conservative scope therefore includes all non-evidence tracked and nonignored source except the presentation README. Original evidence is compared against its own snapshot. The new spec, graph, workflow, version, DTO, browser and server changes require supplemental tests. See the linked PT-08 impact analysis. The source commit recorded in result.json precedes the evidence-only commit.

Keep the default service on loopback. The timing feature is a disposable probe. Persistent database faults and simultaneous expiry bursts remain operational risks. No competitive integrity guarantee against outside assistance. No new proprietary assets, private APIs, telemetry, privileged bridge, credentials in URLs or online access in the default offline profile.

To roll back, stop admissions, finish or explicitly record disrupted games, preserve all user data and back up PostgreSQL and key material separately. Serve the previous offline build at its original origin. Rebuild the previous server only against a compatible restored test database. Never downgrade populated storage, overwrite receipts, republish an old artifact name or move a tag.
