# UX-03 · Responsive navigation and workspace priority

[Commands and source](result.json) · [route map](../../docs/design/responsive-layout.md) · [before](../ux_02/after/light-320.png) · [after](after/light-320.png) · [desktop](after/dark-1440.png) · [short landscape](layout/landscape-dark.png) · [zoom](layout/zoom-200.png).

The branch starts at 30ebe2d. The shell preserves the mounted practice game and Rust route handlers. No extra runtime library, service, IPC, persisted preference field or rating write. Only navigation and the display reset select the new English or Vietnamese labels from the browser. Full language selection and translation of existing workspaces remain open. Settings is directly accessible in the header. Offline play remains the default, with no fake online action.

## Gate observations

- **A.** ux3viewd and layout3d cover six widths and short landscape, explicit and system themes, reduced motion, keyboard focus, pen, touch, board geometry, clock clipping and 200% browser zoom. Compare the header at 320 px and the sidebar at 1440 px. Android system navigation, virtual keyboards and physical safe areas remain Task 29 work.
- **B.** Library, Trainer and Study share the existing main region and now come before setup when selected. Review precedes the finished game. Setup remains reachable below the board. [Before tapping through Library](previous/library-320.png) and [the same route after](current/library-320.png). Journey logs measure automation, not human usability. The baseline needed one tap and further scrolling. At the paint checkpoint the destination was at y=1750 on 320 px and y=724 at desktop width. The new route takes one tap and scrolls to the focused workspace. No participant error rate was measured.
- **C.** nav3d exercises the real browser history entry, Escape, Back, focus and active game identity. See profile3d, arena3d, review3d and study3d for cursor, clock, route and recovery. Early testing found Back left the native popover open. The menu now uses a temporary entry at the same URL. A separate early Task 27 exit 1 at Study creation led to a guard against moving focus away from a child already accepting input. The original fixture is unchanged.
- **D.** See ux3pwad, ux3installedd, ux3bytesd, board3d and contrast3d. Task 27 uses 30 samples per timing, 60 frame intervals and local TLS. PWA install, offline re-entry, rollback and backup use a disposable profile. The Windows shell check used TAURI_CONFIG pointing to the current distribution. Remote CI, Linux, Android and Windows package qualification NOT RUN. Do not infer public availability.

## Timing investigation

An intermediate build failed Task 27 during concurrent work at 173.94 ms cancellation p95. The next build with the menu history fix measured 103.82 ms. The idle check used the original Task 9 cancel_samples fixture, three fresh contexts and 30 samples each. Baseline UX-02 measured 104.1 ms and the pre-localization UX-03 build measured 100.6 ms. These data do not isolate the cause of the earlier miss. Raw samples and the earlier failures are retained separately from the final build. No thresholds changed.

Rollback by reverting the shell change and repackaging a complete site. No storage rewrite or cache purge. Close open menus before updating and retain the active-game update guard.

## Local result

UI Brotli 836228 → 841041 bytes. Combined WASM 1107032 → 1111845 bytes. Compressed CSS 4908 → 5732 bytes. Complete install 1147064 → 1152798 bytes. Cached offline worker p95 211.49 → 199.91 ms, input to second frame 34.56 → 34.95 ms and cancel acknowledgment 107.08 → 103.42 ms. Installed standalone cold boot measured 310.11 ms. No speedup claim.

One 320 px Library tap took 359 ms end to end including Playwright actionability, compared with 1532 ms in the old fixture. Both are single observations. The final tray and sidebar tests covered both languages. Old workspace text remains English. At 320 px the Library, Train and Study panels all began at y=12. The first arena invocation on this build found a dangling link in a temporary draft under target. Keeping the draft outside the Markdown scan and running the unchanged suite resolved it. The earlier intermediate PWA runs ux3pwa and ux3pwab are diagnostic only. Final gates use the d suffix, except shell3 and the e retries. The original timing scripts ran without threshold edits.
