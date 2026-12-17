## English

**Testing pre-release.** Play offline without an account. Settings shows the testing version. This update fixes the leaked replay expression, restores Next in both languages, aligns online results with the offline board, and clarifies Review retries and Analysis lines. The connected browser package is restricted to a private local HTTPS test. There is no public server or native multiplayer.

- **Windows x64** — Use `ChessRust-v0.0.2-windows-x64-setup.exe` only if listed in the published manifest. The offline installer is unsigned and requires WebView2. On Windows 11 close the previous testing version, install under the same user and open ChessRust Testing. Stop if blocked by the OS. Never disable security checks.
- **Linux and Android** — Withheld pending interactive desktop and physical ARM64 qualification. An owner-only Android testing signature does not establish production trust.
- **Web** — Choose `web-offline.zip` for offline installation in Chromium. The connected ZIP needs the separate self-host source, PostgreSQL 16 and trusted TLS at https://127.0.0.1:8443. See the [installation and backup guide](https://github.com/Kuroo-tech/ChessRust/blob/v0.0.2/docs/testing-release.md). The source archive includes native dependency notices.
- Verify each file with `SHA256SUMS` and `release-manifest.json`. Export a local backup in Games before updating or removing. Use synthetic data. An unfinished game may be lost on process death. [Report issues](https://github.com/Kuroo-tech/ChessRust/issues) with OS, version, file hash, steps and sanitized observations.

Startup and server response tails vary under contention. Multiplayer WASM is in the Warning band. The lockfiles retain inactive RSA and SQLite findings and a curve25519-dalek advisory affecting a backend outside this pinned stable build. No automatic updates, external-network qualification or full release claims.

## Tiếng Việt

**Bản thử nghiệm.** Có thể chơi ngoại tuyến mà không cần tài khoản. Xem phiên bản trong Cài đặt. Bản này sửa lỗi hiển thị mã Rust và nút Tiếp khi xem lại ván trực tuyến, đồng bộ phần kết quả, làm rõ hướng dẫn thử lại và các biến phân tích. Chưa có máy chủ công khai. Ứng dụng gốc chỉ chơi ngoại tuyến.

- **Windows x64** — Chỉ dùng bộ cài EXE nếu có trong bản kê công khai. Bộ cài thử nghiệm chưa ký, cần WebView2. Trên Windows 11, đóng bản cũ, cài bằng cùng tài khoản rồi mở ChessRust Testing. Nếu hệ điều hành chặn, hãy dừng lại. Không tắt cơ chế bảo vệ.
- **Linux và Android** — Chưa phát hành công khai. Cần kiểm thử trên máy Linux có giao diện đồ họa và thiết bị ARM64 thật. Chữ ký Android chỉ dùng để thử nghiệm riêng.
- **Web** — Dùng gói web-offline để cài trong Chromium. Gói web-connected cần mã nguồn máy chủ, PostgreSQL 16 và HTTPS nội bộ có chứng chỉ tin cậy. Đọc [hướng dẫn cài đặt và sao lưu](https://github.com/Kuroo-tech/ChessRust/blob/v0.0.2/docs/testing-release.md).
- Đối chiếu mã SHA-256 với bản kê. Sao lưu dữ liệu từ kho ván cờ trước khi nâng cấp hoặc gỡ. Không dùng dữ liệu nhạy cảm. Ván chưa lưu có thể mất khi ứng dụng bị đóng đột ngột. Khi [báo lỗi](https://github.com/Kuroo-tech/ChessRust/issues), ghi hệ điều hành, phiên bản, mã băm, cách tái hiện và kết quả đã ẩn dữ liệu riêng.

Máy bận có thể làm tăng thời gian khởi động và phản hồi. Gói WASM nhiều người chơi ở mức cảnh báo. Các cảnh báo phụ thuộc RSA, SQLite và curve25519-dalek vẫn được theo dõi. Không có cập nhật tự động. Chưa kiểm thử qua Internet.
