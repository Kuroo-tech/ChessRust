# UX-09 · Availability verified locally, live play blocked

[Receipt](result.json) · [state matrix](../../docs/design/states.md) · [blockers B-05 and downstream](../repository_stabilization/blockers.md) · [mobile](journey/availability-vi-VN-320.png) · [desktop](journey/availability-en-US-1440.png).

- **A pass** Prior navigation and profile checks remain valid. No accepted Task 24 receipt or consented pilot. The offline build renders a disabled native control, localized reason and separate working local actions. journey9 checks its accessible name, disabled state, description and absence of an intro or game after a click. Accountless hotseat then starts with zero offline requests.
- **B NOT RUN** No qualified ranked bot roster or authorized service. The matrix requires one account Elo, an authoritative reservation, an exclusive lock, confirmed clocks and verified atomic receipts. There is no live queue or ranked fallback.
- **C NOT RUN** Documented race, expiry, stale snapshot, reconnect, duplicate and pending receipt cases require Tasks 24–26. No simulated availability or public deployment.
- **D partial, live NOT RUN** Local PWA isolation, private cache exclusions, browser egress and offline play ran. Cross-network and staging checks remain unavailable. No new transport, secrets, data collection, external assets or identity changes.

Revert only the design and disabled entry if necessary. Do not enable the control as a rollback. Task 24-C remains the next online gate. UX-10 offline work is independent.

Installed set 1163831 → 1164073 B Brotli. PWA local p95 offline / paint / cancellation 179.41 / 34.62 / 103.08 → 191.715 / 34.81 / 102.005 ms.
