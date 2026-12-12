# Task 22 evidence

**Status `verified-local`.** Task 23 is next on the online branch.

## Source and prerequisites

Windows `work` started clean at `41569e087163e393a598e3a559450ccf7e5133361969486aec2893f25d044dc5` with `core.autocrlf=false`. The [historical audit](logs/audit.log.gz) validated accepted Tasks 1, 5 and 15 and their prerequisite closure, including retained reports, artifacts, specification and scope. It also checked the complete offline milestone. The specifications match the offline milestone. Later offline changes to historical core and storage scopes are listed in the [impact log](logs/impact.log.gz). Current [focused tests](logs/prerequisite-smoke.log.gz) exercised core policy and both chess variants plus native repository behavior.

- Specification SHA-256 `4bc504a4639d0a391940bd240197727458434c6a3ee7e9a179d63f981c17c9cf`
- Scope SHA-256 `0cd75668d4644a05636f36cf7c411902bdce113cb71501897aca37d2aa2c5b3a`
- Source tree SHA-256 `a75379df57fc7c277d3a93a6278578eb674b6087ccdde60ad8c43cb3547eb9a7`
- Task diff SHA-256 `59a6acd1a894d851e42c6d013a57c04552c7da56ac773a91feb4a2563f4be09e`

The recorded scope includes the prerequisite closure, canonical inputs, lockfile, runtime tests and target graph inputs. Task 22 changes the server, its independent SQL migrations and server dependencies. Client source, native shell source, and canonical specs retain their original bytes.

## Acceptance

- **22-A pass**. PostgreSQL migrated twice, runtime role readiness passed, and each new account had one 1200 rating with zero games and revision. [postgres](logs/postgres.log.gz)
- **22-B pass**. HTTPS exercised signup, login, case collision, credentials, one-use recovery under concurrency, logout, revoke, deletion, Origin, CSRF, rate limits, and participant-only reads. [postgres](logs/postgres.log.gz)
- **22-C pass**. Actual Chromium and native HTTPS/WSS sessions exercised cookie and bearer isolation, handshake, heartbeat, revocation, bounded frames and strict Rust command admission. [postgres](logs/postgres.log.gz) [graph](logs/graph.log.gz)
- **22-D pass**. PostgreSQL rollback, restart, backup and restore passed. Production offline Chromium workflows and Windows/WASM target checks preserved accountless play and the measured bundle budget. [postgres](logs/postgres.log.gz) [graph](logs/graph.log.gz) [purity](logs/purity.log.gz) [bundle](logs/bundle.log.gz) [study](logs/study.log.gz) [arena](logs/arena.log.gz) [board](logs/board.log.gz) [windows-shell](logs/windows-shell.log.gz)

## Environment and artifact

The real PostgreSQL 16.16 tests use a unique disposable Windows cluster, an owner and a restricted login role. The installed PostgreSQL service answered readiness and required credentials. The integration suite used its own isolated cluster. The native HTTPS/WSS driver verifies its temporary TLS certificate. Chromium uses a pin for that fixture identity. The account and resource checks use synthetic data. Authoritative snapshot and receipt publication and ranked transactions are Task 23 scope.

The Windows shell check and explicit production UI and worker checks ran separately. The release browser artifact was built with Trunk. [Commands and SHA-256 inventory](result.json)

- **offline-milestone**. WASM total 10,765,876 raw, 1,826,158 gzip and 1,103,606 Brotli bytes.
- **task22-production**. WASM total 10,765,876 raw, 1,826,158 gzip and 1,103,606 Brotli bytes.

The first offline arena run timed out waiting for cross-tab recovery. The retry ran the same test against the same bundle. [First attempt](logs/arena-first-attempt.log.gz) · [Final run](logs/arena.log.gz)

## Privacy, purity and rollback

The runtime PostgreSQL role cannot update rating or write authoritative game data. The offline client graph excludes the server, SQLx, Argon2 and ring. PostgreSQL and TLS are infrastructure boundaries. Auth and database orchestration execute in Rust. No third-party content or user data was added. The runbook describes session expiry, account tombstones, backup handling and later release qualifications. [Operations](../../docs/task-22-server.md) · [Purity inventory](../../docs/purity-exceptions.md)

The RustSec lockfile scan found three advisories. The SQLx optional SQLite and RSA paths are outside the selected graphs, and this stable build excludes the affected Curve25519 backend. [Reachability review](logs/advisories.log.gz)

Stop the service and retain the database before reverting code. Restore a verified backup into an independent database and reconcile deletions and sessions. Revert the schema only in a disposable or explicitly authorized database.
