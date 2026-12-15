# Visual design system (`PT-01`)

All visual tokens live in `assets/opponents.css` (`:root` + `@media (prefers-color-scheme)` + `[data-theme="dark"|"light"]`), paired with reusable Leptos UI primitives in `crates/chess-ui/src/ui.rs` and board rendering in `crates/chess-ui/src/board.rs`.

## 1. Color & surface hierarchy

- **Dark theme** (default / high-focus competitive palette):
  - App background: `#121417` (`--bg`), Left sidebar rail: `#17191d` (`--rail-bg`)
  - Elevated surfaces: `#1b1e23` (`--surface`), `#23272f` (`--surface-2`), `#2b303a` (`--surface-3`)
  - Text & borders: Warm ivory primary text `#f3f1ea` (`--text`), muted `#a9b1bd` (`--muted`), hairlines `#2d323b` (`--line`)
- **Light theme**:
  - App background: `#f4f1ea` (`--bg`), Sidebar rail: `#f9f7f2` (`--rail-bg`)
  - Surfaces: `#ffffff` (`--surface`), `#ece7dc` (`--surface-2`), `#e1dacb` (`--surface-3`)
  - Text & borders: Deep ink `#1b1916` (`--text`), muted `#5e5950` (`--muted`), hairlines `#dad3c5` (`--line`)
- **Brand & semantic palette**:
  - Rust-orange brand accent reserved for primary CTAs, active nav highlights, and active focus: `#f27405` (dark) / `#b65300` (light), contrast-checked on dark cards and white/dark buttons (`>= 4.5:1` / WCAG AA targets verified across sample flows).
  - Semantic tokens: Win/Best `#22c55e` (dark) / `#15803d` (light), Danger/Blunder `#ef4444` / `#b91c1c`, Caution/Inaccuracy `#f59e0b` / `#b45309`, Best-move arrow `#3b82f6` (`Blue`) vs Played-move comparison `#eab308` (`Gold`).
  - Board palettes: **Sage** (`#e8ecd6` / `#779556` — ChessRust tournament green-sage) and **Clay** (`#f0d9b5` / `#b58863` — classic warm wood), with distinct high-visibility last-move, check, selection, and premove tints.

## 2. Typography, spacing & interaction states

- **Scale**: System sans stack (`--font-sans`) for crisp native rendering across Windows/Linux/Android with zero remote font requests; monospace tabular numerals (`font-variant-numeric: tabular-nums`) for clocks, coordinates, and evaluations.
- **Scale ramp**: `clamp(1.3rem, 2.2vw, 1.65rem)` workspace titles, `1.02rem` card headings, `0.94rem` body, `0.81rem` helper/metadata, `>= 44px` (`--touch`) touch target minimum on all buttons, board cells, nav links, and chips.
- **Component primitives** (`crates/chess-ui/src/ui.rs` + `assets/opponents.css`):
  - Action hierarchy: `.btn-primary`, `.btn-secondary`, `.btn-ghost`, `.btn-danger`, `.btn-icon`, `.seg-btn`, `.chip-btn` with uniform hover, `:focus-visible` `2px solid var(--focus)` outline, `aria-pressed="true"`, and disabled states.
  - Chess primitives: `.player-strip` (avatar, name, rating/difficulty badge, capture strip, material `+N`, active clock), `.clock-display` / `.clock-critical` / `.clock-low`, two-column `.notation-grid` + `transport_bar`, `.eval-bar-vertical`, `.result-panel`, `.bot-avatar` emblems, empty/loading/error cards.

## 3. Asset origins & licensing

- **Icons & UI Chrome** (`crates/chess-ui/src/ui.rs`): Original inline SVG paths (`24x24` stroke grid, `1.75` stroke width) authored directly in Rust under the repository's `GPL-3.0-or-later` license. Zero third-party icon fonts or external icon packs imported.
- **Bot Emblems** (`crates/chess-ui/src/ui.rs::bot_avatar`): Original parametric inline SVG badges keyed by bot personality (`kite`, `pike`, `shell`, `spark`, etc.) using 6 curated personality colorways. Authored in Rust (`GPL-3.0-or-later`).
- **Chess Pieces** (`crates/chess-ui/src/board.rs`): Preserves both existing original vector piece sets (**Classic** Staunton-style inline SVG silhouettes with shaded outlines and crisp contrast on both Sage and Clay squares, and **Geometric** high-clarity symbols). Both remain selectable in Settings (`PieceSet::Classic` / `PieceSet::Geometric`). Zero external assets fetched or redistributed.
