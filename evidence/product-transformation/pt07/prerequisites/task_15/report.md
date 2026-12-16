# Task 15 prerequisite regression on 88d4501

15-A · Same contract suite actual IndexedDB and redb, transaction/CAS/duplicate/kill. Historical retained proof plus scoped regression runs ptnative ptstore ptportable ptrepo and shared gates. See impact analysis.

15-B · Single/multipart portable restore, valid server receipts history-only, conflicts/invalid schema no mutation. Historical retained proof plus scoped regression runs ptnative ptstore ptportable ptrepo and shared gates. See impact analysis.

15-C · Quota/disk-full/eviction/recovery visible, 1000+ records preserved. Historical retained proof plus scoped regression runs ptnative ptstore ptportable ptrepo and shared gates. See impact analysis.

15-D · Migration rollback, optional OPFS fallback, native IPC limits; Android physical gate later. Historical retained proof plus scoped regression runs ptnative ptstore ptportable ptrepo and shared gates. See impact analysis.

See the [shared checks](../checks.txt), [scope comparison](../impact.json) and [current record](result.json). Original records remain unchanged. The qualification boundary is the dependency consumed by PT-07. No package or public service qualification is implied.
