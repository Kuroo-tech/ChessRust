# 09 · Qualification theo target

M = chạy mới, C = bằng chứng cũ đúng source/profile trong phạm vi mô tả, T = một phần, — = chưa xác minh, NA = không áp dụng. C không phải chứng nhận release. Máy Windows 11 x64 i5-12450H, Chromium 160.0.8195.19, PostgreSQL 16.16.

| Target | Build | Cài | Mở | Chức năng | Lưu | Hiệu năng | Release |
|---|---|---|---|---|---|---|---|
| Windows Tauri | C check/lint, chưa package | — | — | — | T M redb 7 test | — | Chưa |
| Linux x64 | — | — | — | — | — | — | Chưa |
| Android arm64 | — | — | — | — | — | — | Chưa |
| Web Windows | C Trunk, hash M | NA | M | T M | T M IDB | T C | Chưa |
| PWA Windows | C package, hash M | M en-US | M offline | T C | T C marker và suite | T M một mẫu | Chưa |
| Server Windows | C debug | NA | M | T M WSS | M PG fixture | T M loopback | Chưa |

PWA installEN ghi standalone true, một lần 275,33 ms, không so tốc độ với lần cũ. Install mặc định dừng ở text Việt trước lệnh cài app. Không suy ra cài app tiếng Việt thất bại. Native lib cũ chạy 0 test. Bản Tauri cấu hình feasibility, bundle chưa bật. Chưa có gói và profile desktop riêng được kiểm chứng. Không dùng app-data hiện hữu. Không có target Linux/Android trong baseline rustup. Không có thiết bị thật hoặc staging thuộc phạm vi lần này.

## Kế hoạch để đóng từng ô

- Windows x64 trên tài khoản thử sạch, build package Task 29, đối chiếu hash WebView2 và quyền, cài, cold start khi offline 30 lần, tạo cả hai variant, kill trước/sau ACK, mở lại và so ID, thử mở hai process, upgrade rồi rollback giữ dữ liệu. Xác minh IPC, không rơi sang IDB.
- Linux x64 trên runner Linux và desktop WebKitGTK thật. Chạy test Unix native/tests.rs, process kill, volume quota riêng, quyền thư mục, nâng gói và mở lại offline. Ghi distro, compositor, phiên bản WebKit, RSS và p95. Không lấy kết quả WSL thay gói desktop.
- Android x86_64 emulator trước, sau đó arm64 thật. Ghi API, ABI, WebView, dung lượng trống. Kiểm cài bằng cơ chế được phép, airplane mode, xoay, Back, background, kill tiến trình, update giữ record, touch promotion, bàn phím, TalkBack, nhiệt và pin. Không tự ký.
- Web/PWA kiểm browser được hỗ trợ, hai locale, clean và warmed, cài/đóng hết tab, mở offline không listener, khôi phục game thật, cache thế hệ lỗi, rollback, quota, test thiếu locks và PWA cùng origin. Lưu trace không chứa credential.
- Server Linux và staging được duyệt cần người chơi trên hai mạng, revoke, partition, khôi phục backup, tải V07, retry trễ, correction và fair-play. Ghi bằng chứng ứng với từng build, không đổi trạng thái cũ khi thiếu SDK.

Mỗi lần phải có artifact, SHA, OS/runtime, lệnh, exit, log trước/sau, mẫu đo thô, video hoặc ảnh thao tác, rollback và kết luận theo cột. Linux, Android, desktop, profile khác và staging vẫn là blocker cho full release.
