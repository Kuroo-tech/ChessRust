# Task 16/30 — Design system, responsive board and accessibility
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [1](tasks_1.md), [3](tasks_3.md), [4](tasks_4.md), [15](tasks_15.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [11-runtime-distribution.md](../CONTRACTS/11-runtime-distribution.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Shared Rust board renderer and compact app shell, stable orientation and canonical coordinates, light/dark/system, two board palettes and licensed pieces, responsive desktop side panel and mobile strips/safe area, no horizontal overflow or disabled zoom.
- Both avatars/opposed clocks and capture/material strips, selection/last/check/targets, layered overlays no pointer interference, focus/keyboard/ARIA/reduced motion, touch sizes. Animation only presentation, correct special Chess960 cases.
- Actual browser screenshot/interaction matrix 320..1440 px, landscape, 200% zoom, contrast and keyboard; Android device at package gate. Settings persisted; no second online UI board or remote avatar tracking.
- Record design tokens and visual baseline per §7.5; inspect screenshot matrix at 320/360/390/768/1024/1440, light/dark, landscape and keyboard/zoom. Correct clipped or crowded controls and inconsistent hierarchy before acceptance.

## 3. Acceptance groups
- **16-A** — Correct board geometry/colors/orientation and special animation.
- **16-B** — Responsive viewports/zoom/no overflow, touch/keyboard/focus.
- **16-C** — Theme/assets/contrast/non-color cues, opposed player strips.
- **16-D** — Actual browser E2E, screenshots and performance baseline.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_16/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
