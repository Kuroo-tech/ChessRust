# Task 23 evidence

**Status verified-local.** Task 24 is next on the online branch.

## Source and prerequisites

Windows work started clean at 5459ae1 with core.autocrlf=false. The audit checked the prerequisite reports and hashes, reconstructed historical fingerprints and listed current source impact. The specification matches Task 22. The native smoke exercised core, bot and storage crates. The installed PostgreSQL 16 listener answered on loopback. The TLS harness ran its own disposable PostgreSQL 16.16 cluster. [Historical audit](logs/audit.log.gz) · [Native smoke](logs/prerequisite-smoke.log.gz)

- Git base 5459ae1ae7104e94492c6dad0afe30aa0ae3b5887afd268cbece6ec1a1b4aacc
- Source tree SHA-256 3bb074b429cf88d9970f3bdc7de927c0445dce6dd228d7ac876f8dba8ecd2ee7
- Change SHA-256 685cbd22a4b479ddb465b84fedb1a262665a22ba1c65bcc918b997e8717f7801
- Specification SHA-256 4bc504a4639d0a391940bd240197727458434c6a3ee7e9a179d63f981c17c9cf
- Scope SHA-256 3fd7a5bfb81454b9193640f5d774a2b8fa2b7a2cf5d53f9a38944e952e5b2d1b

## Acceptance

- **23-A pass**. Standard and Chess960 enforced move legality, ready state, increment, deadline tie and disconnected flagging. [tests](logs/tests.log.gz) · [match-postgres](logs/match-postgres.log.gz)
- **23-B pass**. Public, friend and isolated AI anchor matches updated one account ledger across variants and presets. Concurrent reservations shared a lock. Failure on the second rating write rolled back both accounts. [tests](logs/tests.log.gz) · [match-postgres](logs/match-postgres.log.gz)
- **23-C pass**. Independent verification accepted the signature and rejected a forged one. Lost ACKs recovered the committed sequence, bounded replay and contiguous pages. Malformed or imported inputs cannot score. [tests](logs/tests.log.gz) · [match-postgres](logs/match-postgres.log.gz) · [spec](logs/spec.log.gz)
- **23-D pass**. A database connection outage allowed an exact retry. Restart aborted an uncertain clock without Elo. An audited correction retained the signed receipt. Production Chromium and Windows shell checks passed. [match-postgres](logs/match-postgres.log.gz) · [postgres](logs/postgres.log.gz) · [graph](logs/graph.log.gz) · [bundle](logs/bundle.log.gz) · [purity](logs/purity.log.gz) · [study](logs/study.log.gz) · [arena](logs/arena.log.gz) · [board](logs/board.log.gz) · [windows-shell](logs/windows-shell.log.gz)

## Runtime and bundle measurements

- **production-wasm**. 10,765,876 bytes raw, 1,826,158 gzip and 1,103,606 Brotli. Primary UI Brotli 832,802 bytes.
- **loopback-command-to-ACK**. 132 samples with p50 3.46 ms, p95 4.42 ms and p99 7.83 ms.

The loopback latency sample covers one played game. Cross-network qualification, saturated bot-pool timing, and rated AI calibration belong to later tasks. The disposable AI anchor fixture exercised transactional authority with synthetic identities. The shipped roster stays practice-only.

The foundation smoke initially exposed a Windows connection close during the oversized test frame send. The harness now checks the same allowed close codes at send and receive. [Foundation regression](logs/postgres.log.gz)

## Authority and operations

The loopback server CLI reserves operator-selected pairs using a separate match database role. Both authenticated human seats must send Ready. The actor timestamps bounded mailbox admission, prioritizes flagging at the deadline and publishes after PostgreSQL commit. A database epoch fences writers. After losing continuity the server aborts at the last committed clock checkpoint.

Apply match-grants.psql alongside the account runtime grants and set CHESSRUST_MATCH_DATABASE_URL to the writer connection. Set CHESSRUST_RECEIPT_SEED to a base64url-encoded Ed25519 seed through operator secret configuration. The authenticated receipt-key endpoint publishes the public key. The operator correction command takes its database credentials and reads the reason, original game, account, expected revision and desired rating from stdin. A correction adds an audited revision while the original receipt retains its signature and bytes.

PostgreSQL and TLS remain infrastructure boundaries. The client bundle introduces no third-party assets or egress paths. The private receipt seed stays outside the repository and the client artifact. [Purity inventory](../../docs/purity-exceptions.md)

Stop match authority and retain the database and receipt trust roots. Restore a verified private backup into a separate database before switching service. The reverse migration requires an empty match history.

[Commands, exit codes and artifact hashes](result.json)
