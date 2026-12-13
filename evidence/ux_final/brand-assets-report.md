# Brand Assets & Packaging Qualification Report (`UX-FINAL`)

> **Public Rights & Trademark Notice:** Public trademark search, domain/brand-name clearance, and external IP/rights clearance for **ChessRust** and all brand marks remain **explicitly outstanding** and are an owner release prerequisite prior to any public distribution or deployment.

## 1. Pure Vector Master & Export Audit (`scripts/brand.py --check` + `scripts/ux-icons.py`)

Verified all 34 tracked assets under `assets/branding/` against `assets/branding/manifest.json` SHA-256 digests and inspected rendered proofs directly (`proof.png`, `gray.png`, `app-512.png`, `maskable-512.png`, `favicon-32.png`, `favicon-16.png`):

- **Primary Mark & Lockup Geometry**: `chessrust-mark.svg`, `app.svg`, `favicon.svg`, `maskable.svg`, `lettering.svg`, `mark-{light,dark,mono-ink,mono-ivory}.svg`, and `lockup-{light,dark,mono-ink,mono-ivory}.svg` contain pure vector SVG `<path>`/`<rect>` geometry with rounded joins, integer/clean viewBoxes, and explicit contrast variants.
- **No Raster Crop Provenance Defect**: Zero raster crops from exploratory concept images (`docs/design/references/`) are used as production logos, PWA icons, or desktop icons. `docs/design/references/` holds only reference material outside runtime bundles.
- **16 px and 32 px Favicon Legibility**: Visually inspected `favicon-16.png` and `favicon-32.png` (and `favicon.svg`); simplified rook/turret silhouette maintains crisp crenellations and inner contrast down to `16x16` without hairline subpixel muddying.
- **Monochrome & Light/Dark Compatibility**: Verified `mark-mono-ink.svg` / `lockup-mono-ink.svg` on light surfaces and `mark-mono-ivory.svg` / `lockup-mono-ivory.svg` on dark surfaces; Android adaptive monochrome layer provided at `assets/branding/android/drawable/chessrust.xml` with `mipmap-anydpi-v26/ic_launcher.xml` and `values/colors.xml`.
- **PWA Manifest & Offline Caching**: `scripts/package-pwa.py` embeds content-hashed `app-192.png`, `app-512.png`, `maskable-192.png`, and `maskable-512.png` into both the generated `.webmanifest` and `sw.js` precache manifest (`scripts/ux-icons.py` and `scripts/task27-browser.py installed` verified zero missing/uncached assets offline).

## 2. Desktop / Linux AppImage `F-14` Icon Defect Investigation

Historical `F-14` observed during prior native exploration was caused by `tauri-bundler`'s `linuxdeploy.rs` AppImage bundler failing when configured desktop icon files were missing exact square RGBA PNG dimensions (`32x32`, `128x128`, `256x256`).

Verified current state in `assets/branding/`:
- Exact square RGBA PNG exports are generated and hash-verified via `scripts/brand.py --check`: `app-16.png`, `app-24.png`, `app-32.png`, `app-48.png`, `app-64.png`, `app-128.png`, `app-256.png`, `app-512.png`, plus Windows multi-size `chessrust.ico`.
- All checked `app-*.png` files match exact `W == H` square dimensions and RGBA color format expected by `tauri-bundler`.
- **Important Qualification Boundary**: In `src-tauri/tauri.conf.json` on `feature/ux-10-qualification`, `bundle.active` remains `false` (by design prior to Task 29 packaging; `UX-10` scopes CI/compile checks only). Actual interactive AppImage/NSIS/MSI/AAB bundling and installation runs remain unexecuted here and belong to **Task 29** (on `task/29-native-qualification`).

## 3. Asset Provenance & Licensing

- First-party ChessRust SVG/PNG/ICO brand assets are original vector deliverables tracked in `assets/branding/` under repository terms, pending formal public trademark clearance before public release.
- Local third-party crate/tool licenses and hygiene remain enforced by `.github/workflows/security.yml` and [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md).
