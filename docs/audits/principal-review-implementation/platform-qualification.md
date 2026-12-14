# Kiểm chứng nền tảng

| Đích | Đã chạy | Chưa xác minh |
|---|---|---|
| Web Windows | Chromium 160.0.8195.19, Trunk production, Web Workers, IndexedDB, touch giả lập, zoom và hai locale | Thiết bị cảm ứng thật, screen reader, máy yếu |
| PWA Windows | HTTPS loopback, cài và mở standalone ngoại tuyến với hai locale, kiểm tra ID và e4, cache và rollback | Phân phối qua hạ tầng thật, mất điện khi đang ghi |
| Windows x64 | Tauri debug với ID thử riêng, WebView2, mở lại bằng profile mới, redb, kiểm IPC | Chưa có gói cài, nâng cấp, đo footprint bản release hoặc kiểm tra toàn bộ ma trận lỗi native |
| Linux x64 | Đồ thị Cargo cho shell và server | Máy này chỉ có Windows MSVC và WASM. Chưa dựng ứng dụng, cài và mở bằng WebKitGTK |
| Android | Đồ thị arm64 và x86_64 | Thiếu adb, Rust target và thiết bị kiểm thử. Chưa có APK, đo touch, vòng đời và storage thực |
| Server | WSS, PostgreSQL 16.16 tạm, Task 23, kiểm deadline ở cấp actor | Linux runtime, staging, mạng diện rộng, vận hành và dự phòng |

Để lặp lại kiểm tra host dùng các lệnh trong [sổ lệnh](evidence/commands.md). Trên Linux cài bộ thư viện WebKitGTK theo workflow Native, chạy check, clippy, test shell với target x86_64-unknown-linux-gnu, build và chạy dưới hồ sơ sạch. Trên Android cài SDK, NDK và Rust target, dùng quy trình Task 29 trên emulator và thiết bị arm64.

Trước khi công nhận một target cần ghi hash artifact, cài mới, mở offline, chơi cả hai biến thể, kiểm đồng hồ, khóa phiên, export và restore, từ chối quyền, kill/relaunch sau ACK, cập nhật và rollback giữ dữ liệu. Ghi latency, RAM, dung lượng, accessibility và egress theo target. Chỉ ký khi được phép.
