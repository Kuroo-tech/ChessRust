## English

ChessRust is an independent open-source chess app. This is the first **pre-release** in our new public testing series. Use a separate test profile and back up local data. There is **no public matchmaking server**.

* **Most players** should download `ChessRust-v0.0.1-web-offline.zip`. Play locally without an account, practice against the engine, review games, analyze positions and study in English or Vietnamese. Extract the ZIP, run `python -m http.server 8080 --bind 127.0.0.1 --directory site` there and visit http://127.0.0.1:8080/ in Chromium. Install the offline copy in Settings. Opening HTML directly skips PWA installation.
* **Local multiplayer testers** need both `ChessRust-v0.0.1-web-connected.zip` and `ChessRust-v0.0.1-self-host-source.zip`. The site requires a self-hosted Rust server, PostgreSQL 16 and trusted HTTPS at https://127.0.0.1:8443. Follow the [setup and recovery guide](https://github.com/Kuroo-tech/ChessRust/blob/v0.0.1/docs/testing-release.md). Use two independent browser profiles. Try human matchmaking, cancel a search, share a private invitation and play Standard or Chess960. Reload to reconnect. Server clocks continue during disconnection. A restart with uncertain timing aborts play without an Elo adjustment.
* Check `SHA256SUMS` and `release-manifest.json` before testing. Hashes check integrity. This release has no publisher signature or automatic update path.

**Experimental limits** include variable startup and move acknowledgement times under load. External networks, interactive Linux, physical Android and native online play remain unqualified. No native installers are distributed. The lockfiles retain an RSA advisory outside the checked production graphs and a curve25519-dalek advisory affecting a nightly AVX-512 path outside this stable build. Avoid real credentials or sensitive data.

## Tiếng Việt

ChessRust là ứng dụng cờ vua mã nguồn mở độc lập. Đây là **bản thử nghiệm đầu tiên** trong loạt phát hành công khai mới. Dùng hồ sơ thử riêng và sao lưu dữ liệu. **Chưa có máy chủ ghép cặp công khai.**

* **Chơi ngoại tuyến** với gói `ChessRust-v0.0.1-web-offline.zip`. Không cần tài khoản để chơi trên cùng thiết bị, đấu với máy, xem lại ván, phân tích và học cờ bằng tiếng Việt hoặc tiếng Anh. Giải nén, chạy `python -m http.server 8080 --bind 127.0.0.1 --directory site` rồi mở http://127.0.0.1:8080/ bằng Chromium. Cài bản ngoại tuyến trong Cài đặt. Mở tệp HTML trực tiếp sẽ bỏ qua bước cài PWA.
* **Thử chơi giữa hai người** cần cả `ChessRust-v0.0.1-web-connected.zip` và `ChessRust-v0.0.1-self-host-source.zip`. Làm theo [hướng dẫn thiết lập và khôi phục](https://github.com/Kuroo-tech/ChessRust/blob/v0.0.1/docs/testing-release.md) để tự chạy máy chủ Rust, PostgreSQL 16 và HTTPS đáng tin cậy tại https://127.0.0.1:8443. Dùng hai hồ sơ trình duyệt riêng để tìm hoặc hủy ghép cặp, mời bạn bằng mã riêng và chơi cờ tiêu chuẩn hoặc Chess960. Tải lại để kết nối lại. Đồng hồ vẫn chạy khi mất mạng. Nếu không xác định được thời gian sau khi máy chủ khởi động lại, ván bị hủy và Elo không đổi.
* Kiểm tra `SHA256SUMS` và `release-manifest.json`. Mã băm giúp kiểm tra tính toàn vẹn. Bản này chưa có chữ ký nhà phát hành hay cập nhật tự động.

**Giới hạn thử nghiệm** gồm độ trễ khởi động và xác nhận nước đi khi tải cao. Chưa xác minh mạng ngoài, Linux tương tác, Android thật hoặc chơi trực tuyến trong ứng dụng gốc. Không phát hành bộ cài gốc. Còn cảnh báo RSA ngoài đồ thị phụ thuộc chạy thực tế và curve25519-dalek trên nhánh AVX-512 nightly ngoài cấu hình stable này. Không dùng thông tin đăng nhập thật hoặc dữ liệu nhạy cảm.

## Feedback / Phản hồi

[GitHub Issues](https://github.com/Kuroo-tech/ChessRust/issues) — include ChessRust version, OS, platform, download name, steps, expected and actual results and sanitized logs. Never post passwords, recovery codes, invitations, tokens or private games.

Khi báo lỗi, ghi phiên bản ChessRust, hệ điều hành, nền tảng, gói đã tải, các bước tái hiện, kết quả mong đợi và thực tế, cùng nhật ký đã lọc. Không đăng mật khẩu, mã khôi phục, mã mời, mã phiên hoặc ván riêng tư.
