# ChessRust v0.0.1 testing guide / Hướng dẫn thử nghiệm

ChessRust is an independent GPL-3.0-or-later chess application. This public test series starts at v0.0.1. Earlier 0.1.0 development builds were never public releases. Use a separate testing profile. No auto-update, account requirement for offline play or public matchmaking service. Do not use real credentials or valuable games in a test profile.

ChessRust là ứng dụng cờ vua độc lập theo GPL-3.0-or-later. v0.0.1 mở đầu loạt thử nghiệm công khai. Hãy dùng hồ sơ thử nghiệm riêng. Chơi ngoại tuyến không cần tài khoản. Không có máy chủ ghép cặp công khai hoặc cập nhật tự động. Không dùng mật khẩu thật hoặc dữ liệu quan trọng.

## Downloads and integrity / Tải và kiểm tra

Compare the downloaded filename and SHA-256 against `SHA256SUMS` and the source commit in `release-manifest.json`. Use `Get-FileHash -Algorithm SHA256 <file>` or `sha256sum -c SHA256SUMS` with the full set. These are integrity checks. They do not establish a trusted publisher, Authenticode signature, APK signature or signed tag. Never disable OS or TLS protections. The manifest is itself covered by SHA256SUMS.

Đối chiếu tên tệp, SHA-256 và mã nguồn trong bản kê. Mã băm chỉ kiểm tra tính toàn vẹn. Không tắt bảo vệ hệ điều hành hoặc TLS. Chỉ tải tệp có trong bản kê.

| Package | Scope / Phạm vi |
| --- | --- |
| web-offline.zip | Browser and PWA, no service after installation / Web và PWA, không cần máy chủ sau cài đặt |
| web-connected.zip | Local TLS test on the exact origin below / Thử nghiệm HTTPS nội bộ, cần cấu hình máy chủ |
| self-host-source.zip | Locked Rust source, PostgreSQL migrations, tests, build scripts / Mã Rust, thiết lập cơ sở dữ liệu và kiểm thử |
| Native | Only if listed in the release manifest. Offline only. No native online service / Chỉ có nếu ghi trong bản kê, chỉ chơi ngoại tuyến |

## Offline Web / Web ngoại tuyến

Extract the offline ZIP. From its directory, serve the site on loopback with Python 3 using `python -m http.server 8080 --bind 127.0.0.1 --directory site`. Visit `http://127.0.0.1:8080/` in current Chromium. For installation use a dedicated secure origin with the correct MIME types including application/wasm and application/manifest+json. Select Settings → install offline copy, wait for confirmation, reload and test with the server stopped. Keep the same browser profile and origin. Opening HTML directly bypasses required PWA behavior. Export backups before clearing browser data or testing upgrades.

Giải nén gói web-offline, chạy lệnh Python ở trên và mở địa chỉ nội bộ trong Chromium. Vào Cài đặt, cài bản ngoại tuyến, đợi xác nhận và tải lại trước khi dừng máy chủ. Không mở trực tiếp tệp HTML. Dùng cùng hồ sơ và địa chỉ. Sao lưu trước khi xóa dữ liệu hoặc nâng cấp.

## Local connected setup / Thiết lập chơi trực tuyến nội bộ

Use only a private loopback lab. The connected ZIP is pinned to `https://127.0.0.1:8443`. It contains static files only. Use a TLS certificate with that IP SAN issued by a CA your test device already trusts. Keep its private key outside the site, source tree and backups shared with testers. The Rust server refuses non-loopback binds. No external-network, internet-service or production claim.

1. Extract the source package. Use rustup with the repository toolchain and PostgreSQL 16 on loopback. Run `cargo build --release --locked -p chess-server`. The executable is under target/release. Keep the default features. The optional lobby-timing feature is for disposable measurements only.
2. Use an empty dedicated database. Provision distinct password-protected migration owner, account runtime and match writer roles. Runtime roles must not own the schema, inherit each other or have superuser, create-role or create-database rights. Use secure local authentication. Set DATABASE_URL privately to the migration owner's PostgreSQL URL. Run `chess-server migrate` with the built executable. This applies migrations 1–4. Stop all writers, drain outstanding games and verify a restorable backup before upgrading any existing test database.
3. Run both grant files as owner in the same database, substituting the actual role names. Example with psql configured for the owner via a protected local service file.

```sh
psql -X -v runtime=chessrust_runtime -f crates/chess-server/migrations/runtime-grants.psql
psql -X -v writer=chessrust_writer -f crates/chess-server/migrations/match-grants.psql
```

4. Remove owner credentials from the runtime environment. Inject the following settings privately. Angle brackets describe inputs that must be provided locally.

```text
DATABASE_URL=<runtime PostgreSQL URL>
CHESSRUST_MATCH_DATABASE_URL=<writer URL for the same database>
CHESSRUST_RECEIPT_SEED=<32 cryptographically random bytes encoded as unpadded base64url>
CHESSRUST_LISTEN=127.0.0.1:8443
CHESSRUST_ORIGIN=https://127.0.0.1:8443
CHESSRUST_TLS_CERT=<absolute certificate chain PEM path>
CHESSRUST_TLS_KEY=<absolute private key PEM path>
CHESSRUST_SITE=<absolute path to the extracted connected site directory>
```

5. Run `chess-server serve`. Verify /ready over trusted HTTPS. Open two separate browser profiles. From Profile open Account, register separate test handles and save the recovery codes privately. Use Play Online with matching rules. Choose Find a game or Play a Friend. For a friend, privately share the one-use code and exact settings. Both accept within 60 seconds. Guests play casual only. Try reload, a draw and resignation. A dropped connection does not stop the clock. A server restart with uncertain clock continuity aborts without Elo.
6. Keep the receipt seed stable and protected separately. Quiesce writers before backup. Use `pg_dump -Fc` and rehearse `pg_restore --exit-on-error` to a fresh isolated database with the same roles. Verify grants, /ready, saved games and receipts before switching. Never roll a populated schema backward or restore a browser backup into official ratings. Keep old databases and browser profiles until recovery is confirmed.

For another authorized loopback origin rebuild the static package using Python 3.11+, Trunk 0.22.2 and the locked checkout. Match the TLS certificate and CHESSRUST_ORIGIN exactly. Example for the default lab origin follows.

```sh
trunk build --release --locked --dist target/local-dist
trunk build account.html --release --locked --dist target/local-account
trunk build online.html --release --locked --dist target/local-online
python scripts/package-pwa.py target/local-dist target/local/site --account target/local-account --multiplayer target/local-online --origin https://127.0.0.1:8443
node scripts/task1-bundles.mjs --profile=connected target/local/site
```

Chỉ chạy trên máy thử nghiệm nội bộ với PostgreSQL 16, TLS đáng tin cậy và ba vai trò riêng như trên. Dùng đúng địa chỉ đã ghim. Bảo mật khóa, mã khôi phục, chuỗi kết nối và mã phòng. Dùng hai hồ sơ trình duyệt riêng. Chọn cùng luật chơi, chia sẻ mã riêng và xác nhận trong 60 giây. Khách chỉ chơi không tính Elo. Đồng hồ vẫn chạy khi mất mạng. Khi khởi động lại máy chủ mà thời gian không còn đáng tin, ván bị hủy và không tính Elo. Sao lưu và kiểm tra khôi phục trên cơ sở dữ liệu riêng trước khi nâng cấp.

## Limitations / Giới hạn

Interactive Linux desktop and physical Android tests remain outstanding. No native authentication, native multiplayer, trusted installer signatures, public infrastructure or active internet testing is claimed. External assistance cannot be ruled out. The lockfile retains the RSA advisory outside production reachability. Review the curve25519-dalek AVX-512 advisory before changing stable compiler or target flags. Startup and acknowledgement tails vary under load. See the associated qualification report for measured scope.

Chưa xác minh đầy đủ Linux tương tác, thiết bị Android thật, mạng ngoài hoặc kết nối trực tuyến trong ứng dụng gốc. Còn cảnh báo phụ thuộc RSA và curve25519-dalek. Độ trễ có thể tăng khi máy bận.

Report issues at [GitHub Issues](https://github.com/Kuroo-tech/ChessRust/issues). Include version, OS, artifact, steps, expected and observed behavior and sanitized logs only. Khi báo lỗi, ghi phiên bản, hệ điều hành, gói cài đặt, các bước tái hiện, kết quả mong đợi và thực tế. Never include credentials, session or invitation tokens, recovery codes or private game data. Không đăng thông tin đăng nhập, mã phiên, mã phòng, mã khôi phục hoặc ván riêng tư.
