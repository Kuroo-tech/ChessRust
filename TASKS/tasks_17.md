# Task 17/30 — Board interaction, configurable arrows and premove
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [3](tasks_3.md), [5](tasks_5.md), [16](tasks_16.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [03-chess-rules.md](../CONTRACTS/03-chess-rules.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- One Rust Pointer Events reducer: click-to-move/drag-drop, capture pointer, threshold, cancel/blur/lostcapture and drop outside, suppress synthesized click; same command path, no mutation from preview, accessible selection/keyboard.
- Right drag arrow/right-click square, explicit Draw tool or modifier enables left-drag annotation, touch Draw mode, colors, toggle/clear and persist only explicit saved study annotation; orientation-independent marks, no accidental move or engine suggestion, bounded overlays.
- Single speculative premove with expected piece/game/revision/variant and explicit promotion; revalidate after accepted opponent move, real elapsed/increment once, cancel invalid/check/capture/flag/disconnect/recovery, no zero-time shortcut. Online sends only normal validated intent to authority; no correspondence premove. Test castling Chess960 and all special moves.

## 3. Acceptance groups
- **17-A** — Actual mouse/touch/keyboard input and drag/click no double commit.
- **17-B** — Arrow/mark bindings, flip/zoom, left draw mode no move conflict.
- **17-C** — Premove legal/invalid/flag/EP/castle/promotion/revision/disconnect cases.
- **17-D** — Shared reducer parity and real E2E, no local authority bypass.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_17/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
