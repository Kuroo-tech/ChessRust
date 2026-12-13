# ChessRust · Design integration and qualification

UX-01 through UX-08 passed their scoped local Web checks. UX-09 is design-only with a disabled online control. UX-10 passed its Web and installed PWA checks. Native and live qualification remain open. No release authorization or online qualification. Start with the [design guide](../../docs/design/README.md), [dependency map](../../docs/design/implementation-roadmap.md), [audit](../ux_01/report.md) and [commit and file inventory](changes.txt). This inventory covers the stack before this summary. The source receipts include tree hashes, commands, exits, elapsed time, fixture outputs, artifact checksums and evidence dependencies. Canonical receipts and the frozen specification remain unchanged.

## Implementation status

| Task | Source | Local status | Scope |
| --- | --- | --- | --- |
| [UX-01](../ux_01/report.md) | e2ea27a | verified-local | development Web/PWA and native asset inputs |
| [UX-02](../ux_02/report.md) | b21d12c | verified-local | local display preferences and component presentation |
| [UX-03](../ux_03/report.md) | 5417865 | verified-local | Web navigation and workspace layout |
| [UX-04](../ux_04/report.md) | 532b689 | verified-local | Web board and input |
| [UX-05](../ux_05/report.md) | 95a7db1 | verified-local | offline arena and discovery |
| [UX-06](../ux_06/report.md) | 5ebc6f0 | verified-local | offline review |
| [UX-07](../ux_07/report.md) | 71b343f | verified-local | offline study |
| [UX-08](../ux_08/report.md) | 24a8b8d | verified-local | offline library and training |
| [UX-09](../ux_09/report.md) | b20bd47 | blocked | offline availability and online design only |
| [UX-10](../ux_10/report.md) | e4c7f9d | implemented-unverified | offline Web and PWA verification, native and live qualification pending |

## Measurements

Brotli bytes and desktop Chromium p95 milliseconds. Same Windows host and production fixtures. The installed column includes the full cache set. See each receipt for raw and gzip data. Scheduling and concurrent browser load vary. Use the results to check budgets, not to infer a speedup. See [the navigation investigation](../ux_03/report.md) for a development run over the cancellation limit.

| Build | UI | All WASM | Installed | Offline | Paint | Cancel |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 74f1d9f | 835569 | 1106373 | 1126658 | 180.875 | 34.59 | 106.785 |
| UX-01 | 835171 | 1105975 | 1145587 | 177.345 | 34.945 | 97.62 |
| UX-02 | 836228 | 1107032 | 1147064 | 211.49 | 34.56 | 107.075 |
| UX-03 | 841041 | 1111845 | 1152798 | 199.91 | 34.95 | 103.425 |
| UX-04 | 844184 | 1114988 | 1156167 | 183.63 | 34.495 | 98.195 |
| UX-05 | 844175 | 1114979 | 1156261 | 248.29 | 34.23 | 115.51 |
| UX-06 | 847431 | 1118235 | 1159569 | 189.01 | 34.355 | 99.15 |
| UX-07 | 849535 | 1120339 | 1161719 | 194.98 | 34.25 | 102.14 |
| UX-08 | 851522 | 1122326 | 1163831 | 179.41 | 34.62 | 103.08 |
| UX-09 | 851739 | 1122543 | 1164073 | 191.715 | 34.81 | 102.005 |
| UX-10 | 851739 | 1122543 | 1164073 | 211.005 | 34.115 | 91.61 |

## Visual record

| Surface | Original | Updated |
| --- | --- | --- |
| Narrow | [320 px](../ux_01/before/light-320.png) | [320 px](../ux_10/after/light-320.png) |
| Desktop | [1440 px](../ux_01/before/dark-1440.png) | [1440 px](../ux_10/after/dark-1440.png) |
| Promotion | [Inline](../ux_04/before/promotion.png) | [Dialog](../ux_04/motion/promotion.png) |
| Player profile | [Overlap found](../ux_05/occluded.png) | [Both clocks visible](../ux_05/profile/mobile-live-profile.png) |
| Review | [Technical summary](../ux_06/before/review-1440.png) | [Loss and playback](../ux_06/review/review-1440.png) |

The [asset inventory](../../assets/branding/manifest.json) covers the original vector geometry, lettering, contrast variants, favicon, square and maskable exports, ICO and adaptive icon inputs. [Proof sheet](../ux_01/proof.png) and [grayscale](../ux_01/gray.png). The embedded references remain documentation only. Confirm name, artwork and redistribution rights before public use.

## Architecture and limitations

Rust and Leptos still own interaction, board state, clock, history, storage and worker orchestration. Changes reuse existing preferences and records. CSS owns layout and visual tokens. No new runtime dependency, remote font, service, telemetry, local Elo or independent board. EN/VI coverage is partial. Existing Sage and Clay palettes remain compatible. Auto-queen is opt-in per board. No end-to-end screen reader or human usability study. Browser pen and touch automation cannot establish physical device behavior.

Frozen AGENTS.md and docs.md are in the canonical fingerprint. A [scoped agent guide](../../docs/AGENTS.md) links the design system. Other links are in README, CONTRIBUTING, workflow and the Task 16 design guide. A canonical link needs an authorized specification revision. The native branch and unrelated generated Tauri files remain separate.

## Regression results

[Qualification details](../ux_10/report.md) include offline boot and update recovery, input methods, accessibility findings, local PostgreSQL, security checks and exclusions. One visible change was moving the selected workspace and live board before setup in the view. The original Library target landed at y=1750 on a 320 px screen. [After navigation](../ux_03/current/library-320.png) it appeared at y=12 with focus. Profile overlays now preserve both clocks. Branch playback leaves stored rows unchanged. Interrupted imports retain previous records. See [recovery evidence](../ux_08/report.md) for 10 transaction faults, 20 grade corrections and quota exhaustion.

Two concurrent Task 22 runs timed out on different WebSocket handshakes. The unchanged isolated retry and the Task 23 suite passed against disposable PostgreSQL 16.16. Recheck the intermittent timeout in independent CI. These local tests do not authorize an online launch.

## Next gates

Complete independent CI and owner review before merging. Resolve Task 29 native integration, offline startup and physical device blockers. Task 24-C needs real calibration evidence and an authorized pilot. Tasks 25 and 26, security qualification and release remain gated by the canonical DAG. Keep Great, Brilliant, advanced WDL, tablebases, unqualified acceleration, remote Explorer and ranked play unavailable. Preserve scalar offline play. No public deployment, signing, upload, tag or push was performed.
