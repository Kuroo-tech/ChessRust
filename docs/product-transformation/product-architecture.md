# Journeys and implementation order

1. P01–03 establish baseline, revise §4 and Tasks 5, 22–23, migrate and exercise two accounts. Verify pool selection, signing and restart before queue work.
2. P04–05 use the [existing design system](../design/design-system.md) and [interaction rules](../design/interaction-design.md). Keep Play, saved games, practice, study, analysis and settings reachable on a narrow screen. Use the Rust router for direct links. Home should prioritize a resumable game over starting a new one. Do not show unfinished online destinations.
3. P06–07 keep local computer and shared-board play independent of Tasks 24–26. Task 24 needs server foundation and match authority. Verify two human reservations, cancellation, fairness and privacy before exposing Online or Friends. Task 25 owns Daily recovery. Keep one global lock.
4. P08–09 preserve the separate completed-game review and editable analysis contexts. Use existing Study and Explorer for opening lines. Starter puzzles must work offline before the first saved game. Existing FSRS schedules require explicit grading.
5. P10 uses real local archive data and authorized per-pool reads. Public profile and leaderboard work requires verified eligibility, opt-in and moderation. Never aggregate a score across pools.
6. P11–14 rerun device, performance, accessibility, PWA and security checks after integration. Tasks 28–30 retain staging and physical-device gates. No release authorization is implied.
