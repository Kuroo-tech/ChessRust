# Product architecture

## 1. Shell, routing and lifecycle (`PT-02`)

ChessRust runs as a single-binary Leptos CSR WebAssembly application backed by persistent services independent of disposable route views:

- **Persistent services**: `Arena` (`crates/chess-ui/src/opponents/session.rs`), `Settings` (`crates/chess-ui/src/settings.rs`), `Audio` (`crates/chess-ui/src/audio.rs`), `CompatWorker` (`chess-bot`), and IndexedDB storage orchestration (`crates/chess-store/src/web.rs`) live above workspace views.
- **Route-aware workspace switching** (`crates/chess-ui/src/router.rs`, `web.rs`): Hash and pathname routing resolves into discrete `Route` variants (`Home`, `Play`, `PlayLocal`, `Game`, `Review`, `Train`, `Study`, `Explorer`, `Analysis`, `Games`, `Profile`, `Settings`). Only the active route mounts its DOM subtree and reactive subscriptions, eliminating the simultaneous multi-workspace render cost present in baseline `54254dc`.
- **Navigation guards**: Navigating to `Settings`, `Profile`, `Games`, or `Analysis` preserves live game state, clocks, Web Lock coordination (`chessrust/active/<id>`), and IndexedDB recovery intact; mobile shell headers display a quick-return `"Game"` badge when a match is active. An equality guard in `Router::sync` prevents duplicate `popstate` + `hashchange` remounts during programmatic hash navigation.
- **Legacy IndexedDB migration audit**: `chess_store::web::legacy_practice()` was migrated from `rexie` (`0.6.2`) / `idb` (`0.6.5`) to direct typed `web_sys::IdbDatabase` single-object-store transaction requests (`PendingRequest`), matching `IndexedDb::read`. Both clean DB startup (`None` without hang) and populated `"chessrust-task1"` legacy DB migration into `"chess_rust_db"` across page reload were verified in Chromium 160.

## 2. Eight player-intent destinations

| Nav Destination | Route(s) | Primary Purpose | Unreachable / Deferred Online Scope |
|---|---|---|---|
| Home | `#home`, `/` | Resume active/saved game, Play Computer, Local Two Players, Puzzles, Analysis & Study, recent games, local practice progress | No fabricated ELO/online counts/notifications |
| Play | `#play`, `#play/computer`, `#play/local`, `/opponents/<slug>` | Dedicated AI opponent catalog (24 bots) & Local Two Players setup; live `#game` workspace | Play Online & Play a Friend disabled with clear `Offline build` labels |
| Puzzles | `#train`, `#train/<id>`, `#train/mate` | Mate-in-one offline exercises + FSRS spaced-repetition personal puzzle queue | Expanded puzzle catalog (`PT-10`) not started |
| Learn | `#study`, `#study/from/<id>`, `#explorer` | Study notebook library, branching variation trees, and local Opening Explorer | World Explorer disabled pending server telemetry (`PT-07+`) |
| Analysis | `#analysis` | Board-first variation exploration, live scalar/HCE evaluation bar & PV lines, FEN setup | MultiPV / NNUE / cloud engine disabled until qualified |
| Games | `#games`, `#library`, `#review/<id>` | Searchable/filterable game, study, and puzzle archive; Guided Game Review | Official online history filter empty offline (`PT-07+`) |
| Profile | `#profile` | Personal practice totals, opponent encounters, simulated corpus browser | Public leaderboards / official ratings inactive (`PT-09`) |
| Settings | `#settings` | Theme, board palette, piece set, hints/animations, sound/haptics, language, reset | Account/privacy sync (`PT-07`) not started |

## 3. Canonical boundary preservation

- Shared `chess-core` rules engine (Standard + Chess960 castling, promotion, en passant, typed draw claims), `chess_ui::interaction::BoardInteraction` reducer, `chess-bot` scalar/HCE web worker, `chess-store` atomic IndexedDB/`redb`, and server PostgreSQL rating/receipt schemas remain single-source and unaltered.
