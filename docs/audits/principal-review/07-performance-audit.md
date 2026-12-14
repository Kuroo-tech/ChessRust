# 07 · Hiệu năng đo trên một máy

Windows 11 Pro, i5-12450H, RAM 34.046.550.016 byte, Chromium 160.0.8195.19, Trunk 0.22.2, UI size và worker release, loopback. Các tiến trình build/test có chạy chồng nhau. Đây là số đo quan sát trên máy phát triển, không có A/B, CI thống kê hay chứng nhận thiết bị yếu.

| [Artifact](evidence/bundle.log) | raw B | gzip 9 B | Brotli 11 B |
|---|---:|---:|---:|
| UI WASM | 4.400.096 | 1.243.456 | 863.078 |
| Worker WASM | 6.475.676 | 625.525 | 270.804 |
| WASM cộng | 10.875.772 | 1.868.981 | 1.133.882 |
| Gói PWA | 11.018.666 | 1.914.473 | 1.175.471 |

UI còn 7.322 B dưới 850 KiB, worker còn 497.196 B dưới 750 KiB. Tổng còn 963.270 B dưới 2 MiB theo §11.3. Budget từng file ở task1-bundles.mjs vẫn áp dụng. Đo delta trước khi thêm transport. Raw install không đại diện cho bộ nhớ runtime.

| Chỉ tiêu | p50 ms | p95 ms | Phương pháp |
|---|---:|---:|---|
| Worker ready online cục bộ | 359,70 | 421,33 | 30 reload có cache |
| Worker ready offline | 308,53 | 456,06 | 30 reload, listener ngắt |
| Đổi variant | 33,58 | 34,58 | 30 lần change tới 2 rAF |
| ACK hủy | 26,71 | 125,37 | 30 cancel |
| Terminate | 0,105 | 0,23 | cùng suite |
| Recreate | 87,65 | 281,37 | cùng suite |
| WSS command → ACK | 12,00 | 16,10 | 132 mẫu debug PostgreSQL cục bộ, p99 17,86 |

[Raw PWA](evidence/pwa2.log), [DB](evidence/db23.log). 0/60 khoảng frame vượt 25 ms trong đổi variant. [Probe](evidence/probe.log) 5 context mới cùng browser 344–406 ms kể cả chờ assertion, 8 select nước tới hai rAF 31–47 ms. [Arena](evidence/arena2.log) một mẫu hai click đến quan sát move 230,8 ms gồm Playwright. Ba phép đo khác nhau, không lấy làm latency ngón tay tới photon. [PWA đã cài](evidence/installEN.log) một cold launch offline 661,23 ms.

Một search partial 4.000 node, depth 3, 6 ms. Quá ngắn để nội suy NPS bền vững. CDP PWA có 1.894 node DOM, TaskDuration 1,746431 s, JS heap 3.626.316 B. Hotseat mẫu CPU task 1.624,8 ms, heap 4.926.108 B. Hai context không dùng để suy ra tăng trưởng. Chưa đo RSS, WASM linear memory dài hạn, pin, nhiệt, native footprint cài thật, truy vấn DB tách biệt hay WAN.

Ưu tiên đo replay F06 và clone Review bằng fixture dài cùng build, sau đó trace idle ở Play/Train và hủy liên tiếp. Chưa xác lập bottleneck CPU. Không đánh đổi kiểm tra replay lấy latency trung bình.
