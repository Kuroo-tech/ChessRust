# Offline Web preview

Run `trunk build --release --locked --dist target/offline-dist`, then run
`C:\Projects\chessrust-venv\Scripts\python.exe scripts/package-pwa.py target/offline-dist target/offline/site`
from the repository root (with Trunk 0.22.2 per `rust-toolchain.toml` and `.github/workflows/web.yml`). Use a fresh output directory for each changed
release. Only the packaged directory belongs on a dedicated static HTTPS
origin. No deployment is performed. Keep deployment, test and native
origins separate. Never serve uploads or arbitrary scripts there.

## Host configuration

Serve the packaged files at the origin root, with no redirects, cookies,
content rewriting or personalized responses. Use the exact MIME map in
`scripts/package-pwa.py`, including `application/wasm`. Map only / and
/opponents/<slug> navigations to the shell. Other app routes use fragments.
Serve /sw.js and the shell with Cache-Control no-store. The test host uses
no-store for all files and explicit Cache Storage for installed assets.
The release is published as one snapshot. Its worker pins every static
file by path, length, type and SHA-256. Keep the previous snapshot.

Use these headers, including on the shell fallback and workers.

```http
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Embedder-Policy: require-corp
X-Content-Type-Options: nosniff
Content-Security-Policy: default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self'; manifest-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'
```

The style exception supports dynamic board styling. Script permissions
cover same-origin generated bindings and WASM compilation. Credentialless
is also tested. Without isolation the scalar worker still runs. No
cross-origin API access is necessary. Browser-managed worker script checks
can occur on navigation even if the application never requests an update.

## Installation and recovery

On the first connected visit, choose **Install offline or check for updates**
below Settings. Wait for **Offline copy installed** before disconnecting.
Use the browser's app install command for a launcher. Keep a portable
Library backup outside browser storage. Eviction or clearing site data
can remove both the installation and local records.

A failed update leaves the current generation active. Finish games, transfers
and grading in each window, then close all tabs to activate a waiting update.
No page is forcibly refreshed. To roll back, restore the previous complete
snapshot on the same approved origin, check for updates and close all tabs.
The previous generation can be reused after hash verification. These builds
share a database schema. Never roll a client back across incompatible
storage versions. A missing or corrupted installed asset fails closed.
If necessary, unregister the service worker and remove only the preview
caches before reinstalling online. Preserve IndexedDB and backups.

For Windows verification run `scripts/task27-gates.ps1` with each group
`preflight`, `host`, `web`, `browser`, `pwa` and `installed` in that order.
Use a clean checkout. The shell check generates untracked Tauri metadata.
The Chromium fixtures use a disposable TLS key pinned only in their
isolated test profiles. No certificate is installed on the host.
