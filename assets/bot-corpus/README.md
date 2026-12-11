# Simulated AI games

The version 1 manifest and game records are original ChessRust engine self-play, released under CC0-1.0. See [the CC0 legal text](https://creativecommons.org/publicdomain/zero/1.0/legalcode). The assets contain only fictional bot identities and generated chess games. They contain no external game collections or clock and calendar metadata.

From the repository root, run `bash scripts/task12-generate.sh target/corpus-v1` to reproduce the three release files with the pinned toolchain. Compare the generated files byte for byte with `v1/`. The manifest records the exact authoring source hash, compiler, search limits, seed and generation order. Each bot snapshot pins the roster, policy, engine and evaluator versions and its seed. The empty anchor field records practice-only status. Each record carries a canonical PGN, typed result and termination, indexed Chess960 start where applicable, and replayable move transcript. The reader validates the index and pack hashes before exposing statistics and decodes individual records on demand.

Publish a new version in a separate directory. Keep a published version available to replay its existing references, or persist the selected game using `Corpus::pin_study_source` alongside its analysis tree before retiring the asset. The snapshot restores against the original game hash independently of the current corpus. The full Study persistence UI belongs to its owning task.

The authoring example is dev-only. Browsing a game performs local replay. In-app extra generation is disabled because cancel, thermal controls and active-rated gating have no qualified runtime path in this slice.
