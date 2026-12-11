# Structural contracts — Draft 2020-12

These schemas are canonical wire/envelope and evidence shapes, not generated Rust implementation or proof of security. `task-manifest` has an additional semantic DAG/uniqueness check; `task-result` must match actual task IDs, accepted dependency hashes and real evidence (including mandatory status checks). Online event payloads use exact discriminated schemas. Backup records have a type-specific structural definition, required `record_version: 1`, and exact receipt/envelope/chunk schemas; rich domain data definitions are structural minima until Task 15 expands them from the canonical typed Rust DTOs. A structural minimum is not authorization to accept extra runtime fields. All implemented record types MUST have closed nested schemas (additionalProperties: false or equivalent typed tagged unions) and strict Rust deserialization before import/acceptance. No arbitrary dynamic map, ignored unknown field, duplicate key, unsafe nested object, or runtime network schema resolution. Benchmark configuration remains typed by its owning workload. The game wire schema covers game commands/events; authentication, queue and room control-plane DTOs are scoped to Task 22/24 and must not accept client Elo or results. All schema names and field casing are canonical; any change updates both schema and contract/tests together.

Canonical signatures: Ed25519, base64url without padding, 32-byte public keys, 64-byte signatures. For peer envelope, signing bytes are UTF-8 `ChessRust/peer-envelope/v1` followed by one NUL byte followed by RFC 8785 JCS serialization of the complete object excluding `signature`. For server receipt, use `ChessRust/server-receipt/v1` + NUL + JCS object excluding `signature`. Validate strict canonical serialization, duplicate-key rejection, safe integer ranges, UTC timestamps, key trust, expiration/replay and domain separation, known version and exact semantic payload. Hashes are lowercase SHA-256 hex. `uci` is canonical variant-aware coordinate encoding (Chess960 castle uses king-to-rook-origin); semantic legality, history, sequence, variant, score, timer, rating revision and membership must be checked in Rust. Do not infer authority from a valid schema or signature alone. Server receipt cache is history-only; only server DB transaction changes official rating. For a rated receipt, require one event vs bot and two vs human, complementary outcomes, exact pre/post revisions/counts/formula and canonical transcript; unrated/disputed/aborted/unresolved receipt has no rating events. The authoritative server pins policy version and bot anchor in the match record.

Backup manifest/parts: part hash covers exact part bytes (for a `single` wrapper, JCS UTF-8 part object); verify byte lengths, part ordering/count/uniqueness, IDs/cross-references, total staging caps and replay before activate. No private keys or tokens in plain backup, no rating restore. Worker deadlines are local monotonic adapter values, not wire clock claims; position key includes variant/history. Unknown versions reject. A schema's `$id` is a stable identifier, not a runtime network URL.

Validate with Draft 2020-12 tooling and semantic Rust tests; include valid, malformed, missing, unknown, oversized, duplicate and forged vectors; schema validation is not runtime implementation.

## DTO and schema synchronization

`spec_id: chessrust` identifies this baseline. Schema/protocol/algorithm versions are independently versioned for compatibility. Every `$id` is a local registry key, never a URL to fetch. Task 1 installs a schema validator with a closed local registry; `tools/check_spec.py` checks the specification and synthetic positive/negative examples (not implementation evidence). For each wire/backup DTO, use a single Rust type definition plus deterministic schema generation (for example a verified compatible schemars configuration) or a parity harness against a deliberately handwritten canonical schema. Serde tagging/renaming/default/unknown-field behavior, nullability, range and safe integer rules must match. No silently ignored fields; reject duplicate JSON keys before canonicalization and validate sizes before allocation. For backup definitions that intentionally start as structural minima, Task 15 must replace every implemented record definition with a fully specified closed generated schema, including nested data, and exercise every record kind with valid/invalid/unknown-field round trips. Peer and receipt types reuse exact schemas by local `$ref`. Task 25 must finalize peer session/envelope payload compatibility before its acceptance. Compare generated schema or schema/DTO acceptance corpus in CI; contract/schema/DTO updates atomic. Task 23/24 must implement the exact online event/command shapes and actual replay/clock/membership semantics; a conforming structure never proves authority. No arbitrary `Value` in domain DTOs. A `record_chunk` is bounded bytes for a typed owner record, not an opaque alternate record; reassemble with total cap and validate the full typed owner before activation.

The Task 15 client backup schema embeds the closed local game, active snapshot,
variation tree and trainer representations. Nullable fields are present as
explicit JSON nulls. Local DTOs keep the existing Rust spelling for game
variants and move provenance. Server receipts retain the signed wire spelling.
UTC review timestamps are represented as whole seconds in the trainer DTO.
Reserved peer records remain structurally documented and are rejected by the
Task 15 importer.

A portable server history record contains an exact match receipt and its
transcript. The transcript digest is SHA-256 over UTF-8
`ChessRust/server-transcript/v1`, one NUL byte, and RFC 8785 JCS of the typed
transcript object. The object binds the game ID, the committed start payload,
the contiguous move payloads in ply order, the committed finish payload, the
optional realtime control values and the optional pinned bot anchor. The start, move, clock and finish shapes retain the
online schema definitions. Connection notifications, acknowledgments and
snapshot pages are derived from the committed data and are outside this digest.
A rated bot transcript must match an application-pinned historical anchor.
Receipt and transcript are always validated together for local history.

A portable Review checkpoint stores the complete replay path, engine and
analysis versions, evidence for completed plies, puzzle provenance and charged
work on the interrupted ply. Moves inside checkpoint evidence use typed
ordinary, promotion and king-to-rook castling forms. Resume reconstructs legal
position and repetition history from the game and ordered path.
