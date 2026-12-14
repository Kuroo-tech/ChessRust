# Tái hiện tại root

Dùng PowerShell với venv chứa Playwright, jsonschema và websockets. Xem lastgates.log để biết lệnh workspace, số thứ tự log và exit. Các đường dẫn target/pr là scratch, không phân phối binary.

```powershell
trunk build --release --locked --dist target/pr/verified-dist
python -B scripts/package-pwa.py target/pr/verified-dist target/pr/verified/site
node scripts/task1-bundles.mjs target/pr/verified/site
python -B scripts/task1-purity.py --dist target/pr/verified-dist
python -B scripts/principal-browser.py target/pr/verified-dist target/pr/verified-screens
python -B scripts/task18-browser.py target/pr/verified-dist target/pr/verified-screens
python -B scripts/ux-review.py target/pr/verified-dist target/pr/verified-screens
python -B scripts/ux-layout.py target/pr/verified-dist target/pr/vlayout
python -B scripts/task21-browser.py target/pr/verified-dist target/pr/vstudy
python -B scripts/milestone-browser.py board target/pr/verified-dist target/pr/vboard
python -B scripts/task27-browser.py target/pr/verified/site installed
python -B scripts/task27-browser.py target/pr/verified/site
python -B scripts/test_production_graph.py
python -B scripts/production_graph.py
cargo build --locked -p chess-server
python -B docs/audits/principal-review-validation/evidence/server.py target/debug/chess-server.exe 'C:/Program Files/PostgreSQL/16/bin' 'C:/Program Files/Git/usr/bin/openssl.exe'
python -B scripts/deadline-load.py target/debug/chess-server.exe 'C:/Program Files/PostgreSQL/16/bin' 30
```

Baseline cũng dùng Trunk, dist target/pr/base, copy thành before-dist để fixture update tìm đúng tên, package vào before/site. Dùng paired.py để so sánh sau khi đã dựng cả hai bản. Dùng cargo-audit 0.23.0 với hai lockfile và bước Python của security.yml. Advisory DB 9af89d8dc6de67777f9d58b78106c8add835ea2b, 1641 mục.

Windows dùng TAURI_CONFIG trỏ build.frontendDist đến ../target/pr/verified-dist. Build debug thử có identifier riêng dev.chessrust.principaltest20261214b, cửa sổ main visible=false. Mỗi lần thử dùng identifier mới và hai profile WebView mới. Chạy shelltest.py chỉ với binary thử. Dùng cargo check và clippy --all-targets, cargo test --lib với --manifest-path src-tauri/Cargo.toml --locked. Clippy thêm -- -D warnings.
