# 13 · Gate phát hành đề xuất

Gate cộng dồn. Các nhãn alpha/beta bên dưới là mốc quản lý đề xuất, không sửa canonical DAG. Bản chỉ offline phải ghi development preview và không dùng tên stable cho sản phẩm đầy đủ. Failed Core chặn nhánh phụ thuộc. Thiếu bằng chứng bắt buộc là NOT RUN, không tính pass.

| Mốc | Điều kiện tối thiểu | Chứng cứ và chặn |
|---|---|---|
| Development | Ghi HEAD, diff, prerequisite, profile, gate root của AGENTS.md, spec khi liên quan. Fixture mới phải cho thấy lỗi trước sửa và qua sau sửa. | fmt/check/clippy/test locked, wasm default + web/web-worker, Trunk, purity, graph, log sạch bí mật. Có thể nghiên cứu ca đỏ, không merge như task verified. |
| Alpha nội bộ | Hai biến thể đi đến kết thúc, V01–V04 và V10 qua acceptance, clock và PGN đúng, ván bất biến, không ghi đè hoặc ACK giả. Offline không login. | Cold/warm, abort/quota/permission/version, no-lock, conflict, ngắt worker, backup, import, mở lại, thử cả rejected claim và deadline. Không phát bản có P1 hoặc lỗi dữ liệu chưa xử lý. |
| Beta theo target | Từng target phát phải build, cài, mở, lưu, khôi phục và cập nhật thật. Ma trận §08, EN/VI, accessibility, offline network, PWA cache lỗi. V06 trước phân phối binary. Beta online cần service được phép, khóa, chống trùng, auth, WSS, V07, hai mạng và reconnect. | Artifact riêng, log latency thô, resource caps, lịch sử staging, signature và rollback. Không gọi tính năng live khi chưa được xác minh. V08 tùy chọn. |
| Release candidate | Đóng 24–26, 28, 29 theo DAG, có đủ target tích hợp và dữ liệu current cho Task 30. Kiểm advisory theo phiên bản, IPC và allowlist, privacy/fair-play, recovery, không rò secret, restore không ghi Elo, import/migration có backup. | Build lại từ checkout sạch hai lần, so manifest/hash và giải trình phần không xác định. Test target và WAN trên artifact chuẩn bị phát. Có RPO/RTO và SLO được duyệt, rollback và drill. |
| Stable | Task 30 đã chạy đủ trên commit và artifact cuối, mọi Core qua, không còn P0/P1 hay sai luật, mất dữ liệu, quyền hoặc gate an toàn mở. Qualified bị tắt có lý do và fallback thật. | Chứng cứ từng acceptance ID, CI, hash, quyền phân phối, người phụ trách vận hành và phê duyệt rõ của chủ sở hữu. Không tự ký, tag hoặc deploy. |

Giữ kiểm ngân sách riêng UI 850 KiB, worker 750 KiB, tổng 2 MiB Brotli. Trên fixture scripts/task27-browser.py giữ p95 worker ready ≤1.000 ms, đổi variant tới hai rAF ≤100 ms, ACK hủy ≤150 ms, recreate ≤500 ms. Không dùng mẫu này thay đo native, lag mạng, dispatch clock hoặc màn hình cảm ứng. Số 10 giây trong V07 là giới hạn quan sát của harness. Chốt SLO sản phẩm trước đo.

**Hiện trạng** — Có thể tiếp tục development sau phê duyệt. Alpha theo tiêu chí này còn chặn F01, F02, N01, N02 và xác nhận lưu. Không xác nhận Beta/RC/Stable.
