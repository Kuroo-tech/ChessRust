# Accessibility & Localization Qualification Report (`UX-FINAL`)

> **Qualification scope statement:** This report records automated DOM/style audits and structured Chromium manual/scripted interaction checks performed on the offline Web/PWA build. **It is NOT an independent third-party WCAG 2.2 AA certification**; formal accessibility certification, human screen-reader user studies, physical mobile touch/stylus testing, and native OS accessibility testing (Windows/Linux/Android) remain outside the offline web scope.

## 1. Automated WCAG 2.2 AA Target Audit (`ux_visual_audit.py` + `ux-layout.py` + `ux-preferences.py`)

Measured across all primary routes (`#opponents`, `#practice-game`, `#local-review`, `#analysis`, `#study`, `#explorer`, `#library`, `#train`, `#settings`), both themes (`light` / `sage`, `dark` / `clay`), and viewports (`320 / 360 / 390 / 768 / 1024 / 1440` CSS px, `844x390` landscape, `1280x600` short desktop, and `640x360` 200% zoom):

| Criterion | Verified Metric | Outcome | Source Evidence |
|---|---|---|---|
| **Reflow (1.4.10)** | `document.documentElement.scrollWidth <= clientWidth` at `320px`, landscape, and `200%` tab zoom | `0` horizontal overflows across all checked routes & widths | `ux_visual_audit.py`, `ux-layout.py` (`en-US` exit 0) |
| **Non-clipping** | Bounding-box viewport & container clipping checks | `0` clipped elements | `ux_visual_audit.py` |
| **Target Size Minimum (2.5.8)** | `44x44px` minimum interactive target (`--touch: 2.75rem`); fixed `main a` (`23px -> 44px`), Review action links, Study action buttons | `0` sub-`44px` interactive targets across audited routes | `assets/opponents.css` (`min-block-size: var(--touch)`), `ux_visual_audit.py` |
| **Contrast (1.4.3 / 1.4.11)** | Computed foreground vs effective alpha-blended background luminance | `0` contrast failures; `light/sage` min `5.29:1` text / `3.29:1` non-text; `dark/clay` min `5.36:1` text / `3.62:1` non-text | `ux_layout.py`, `ux-preferences.py`, `ux_visual_audit.py` |
| **Keyboard & Focus (2.1.1 / 2.4.7)** | Roving `tabindex` on 8x8 board grid, `Escape` closes quick profile sheet & promotion modal and returns focus to destination square, `#local-review` / `#study` / `#library` / `#trainer` focus management on hash navigation | Pass | `ux-navigation.py`, `ux-board.py`, `ux-study.py` |
| **Reduced Motion (2.3.3)** | `animation-duration: 0s` verified on piece `.travel` under `prefers-reduced-motion: reduce` and explicit reduced-motion preference | Pass | `ux-motion.py`, `ux-preferences.py` |
| **Screen Reader Semantics (4.1.2)** | Dynamic `<html lang>` (`en` / `vi`) synced on mount via `sync_html_lang()`, ARIA live regions (`#search-status`, `#review-status`, `#study-status`, `#trainer-status`), accessible names & `aria-label` on localized controls & chess grid squares | Pass in Chromium AX tree | `ux-preferences.py`, `ux-availability.py`, `ux-review.py`, `ux_visual_audit.py` |
| **Non-color-only feedback (1.4.1)** | Chess square selection, last-move, check, pre-move (`dashed`/`double` borders), capture badges (`+N`), and move classifications carry explicit text labels, badges, and shapes alongside color | Pass | Visual inspection + `ux-review.py` + `ux-motion.py` |
| **Safe-area & Touch/Pen** | Viewport `env(safe-area-inset-*)` padding rules preserved in `assets/opponents.css`; emulated touch + pointer events verified | Pass | `ux-layout.py`, `ux-board.py` |

## 2. English / Vietnamese (`en` / `vi`) Localization Completeness

### Defects Found & Fixed During Independent Audit
Prior to this audit (`98d0d9a`), `DisplayLanguage` existed in `crates/chess-ui/src/settings.rs` only for top-level navigation and partial settings. Many `<option>` labels, dynamic status/error strings, profile metrics, and `aria-label` attributes remained hardcoded in English, and `<html lang>` remained statically `"en"` even under `vi-VN`.

Fixed across all 14 `crates/chess-ui/src/*.rs` UI modules:
- `settings.rs`: Added `sync_html_lang()` called on `Settings::mount()` (`<html lang="vi">` under `vi*`, `"en"` otherwise), plus localized theme/palette/motion/notation/sound options & status notices (keeping internal ASCII `value` attributes unchanged for persistence compatibility).
- `web.rs`, `audio.rs`, `update.rs`, `board.rs`: Localized analysis controls, sound status notices, PWA update prompt/button labels, board annotation tools/colors, promotion modal & hints, and `<svg>`/`grid` ARIA descriptions (`"a8: Đen Xe"` etc.).
- `opponents.rs`, `personal_stats.rs`, `history.rs`: Localized bot profile badges, tier descriptions, time-control filters, W/D/L summaries, rating receipts, and quick profile sheets.
- `local_review.rs`, `study.rs`, `study_workspace.rs`, `explorer.rs`, `library.rs`, `trainer.rs`: Localized review classification labels, PV controls, variation tree actions, study bookmark/comment controls, explorer headers/filters, library transfer/filter controls, and trainer reveal/grade/recovery controls.
- Verified that `DisplayLanguage::English` preserves exact canonical English labels so existing contract tests remain unmodified and green, while supplementary UX scripts (`scripts/ux-preferences.py`, `scripts/ux-review.py`) verify Vietnamese `vi-VN` assertions cleanly.

## 3. Unresolved Accessibility / Localization Scope

- Formal third-party WCAG 2.2 AA certification has **not** been performed.
- Native Tauri/Android accessibility (TalkBack, UIA/AT-SPI focus traversal) remains deferred to Task 29.
- Browser-hosted `launch_persistent_context` tests in `scripts/task16-browser.py` (`zoom`) and `scripts/task27-browser.py` (`installed_app`) assert English strings and therefore depend on an `en-US` system locale unless overridden (e.g., Ubuntu CI `en-US` or `locale="en-US"` on non-English workstations).

## 4. Visual Evidence

- [Home in Vietnamese (`vi-VN`, 1440px)](screenshots/desktop/vi-home-1440.png)
- [200% Browser Zoom Home](screenshots/desktop/zoom-200-home.png)
- [200% Browser Zoom Game Controls](screenshots/desktop/zoom-200-controls.png)
- [Settings Light (1440px)](screenshots/desktop/settings-light-1440.png) · [Settings Dark (1440px)](screenshots/desktop/settings-dark-1440.png)
