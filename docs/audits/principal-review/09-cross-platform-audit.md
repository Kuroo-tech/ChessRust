# 09 · Ma trận nền tảng

| Target | Kiểm trực tiếp trong audit | Chưa xác minh |
|---|---|---|
| Windows x64 MSVC | host Rust, redb native 7 test, server PostgreSQL 16.16. Tauri fmt, check all targets, Clippy, lib test chạy **0 test**. | Không mở cửa sổ Tauri vào app-data hiện hữu. Chưa có gói cài biệt lập, update, WebView2 tương tác, recovery qua crash shell. |
| Web Chromium Windows | Trunk release, production worker, touch mô phỏng, keyboard, pen, zoom, IDB, offline gameplay. | Firefox, browser khác, IME, screen reader, máy yếu. |
| PWA Windows Chromium | TLS local, install thật vào registry profile tạm, cold launch khi ngắt listener, standalone true, rollback và offline. [Đối chứng EN](evidence/installEN.log). | Locale mặc định không qua assertion tiếng Anh. Chưa chứng nhận mọi locale và update trên thiết bị. |
| Linux x64 | Đọc native.yml và ci.yml, cơ chế permission 0700 ở src-tauri/src/lib.rs. | NOT RUN. Máy Windows không có target Linux cài đặt. Không dùng CI cũ làm bằng chứng hiện hành. |
| Android arm64 và emulator x64 | Branding và thiết kế responsive, shell có entry mobile. | NOT RUN. Không có target Rust tương ứng trong rustup, chưa có build được xác minh, touch vật lý, storage lifecycle, suspend, pin. |

src-tauri/tauri.conf.json dùng tên Feasibility, bundle.active=false. Native và web chia sẻ client nhưng khác transport lưu. Chưa chạy package/installer để tránh chạm profile và ký ngoài phạm vi. Lỗi shell.log do build song song, [shell2](evidence/shell2.log) qua sau Trunk. Không có Apple trong ma trận.
