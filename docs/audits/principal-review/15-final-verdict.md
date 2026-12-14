# 15 · Kết luận

**Cần cải tiến có chọn lọc.** Giữ nền tảng và sửa các ranh giới đã chứng minh có vấn đề. Chưa đủ lý do viết lại một subsystem hoặc kiến trúc sâu.

1. **Trình độ** — Offline preview có chiều sâu, sử dụng được trên Chromium. Server có bằng chứng tích hợp cục bộ. Chưa là sản phẩm online hoàn chỉnh.
2. **Lợi thế** — Core thống nhất Standard/960, worker độc lập, chơi offline không đăng nhập, Elo giao dịch và replay có thể kiểm tra. Xem test, arena2, pwa2 và db23.
3. **Điểm yếu** — F01 quyền claim bị thiếu. F02 xung đột không có lối ra. F03 chỉ báo kho không phản ánh game. Các target native còn thiếu qualification.
4. **Nợ** — Đáng quan tâm ở glue và quy trình kiểm định. Đã có test dựa trên marker thử nghiệm. Chưa có bằng chứng kiến trúc lõi xuống cấp trên diện rộng.
5. **5–10 năm** — Có thể tiếp tục nếu giữ luật tập trung, đo tải, quản lý migration và kiểm gate theo artifact. Chưa thể bảo đảm độ bền bằng một lần audit.
6. **Phải giữ** — Typed Move, revision, fallback bất định không Elo, clock server, CAS, lưu ván cuối bất biến, annotation tách thao tác đi, offline độc lập.
7. **Nên đơn giản hóa** — Thay probe bằng đọc kho thật và thống nhất cấu hình browser test. Không xóa kho cũ hoặc lịch sử evidence.
8. **Cần thiết kế lại** — Trạng thái conflict, claim trước nước đi và đường tạo bài đầu tiên. Giữ bố cục bàn cờ.
9. **Để xuất sắc** — Hoàn tất hành trình công khai, đảm bảo dễ học, ngôn ngữ rõ, kết quả đáng tin, cài và phục hồi trên máy thật, contributor mới chạy lại được.
10. **Chỉ chọn năm thay đổi** — R01 claim, R02 bảo toàn nháp, R03 xác nhận kho thật, R04 kiểm kê phân phối và R05 locale xác định. R06 là đo bắt buộc trước mở rộng tải, chưa phải yêu cầu thay scheduler.
11. **Trước stable** — Hai P1 đóng bằng regression, đủ DAG và fingerprint, service staging được phép, thử WAN, reconnect, auth, fair-play, receipt, khôi phục DB, audit dependency và quyền phân phối, cài/update/rollback từng target, gate purity, egress và toàn bộ Task 30. Cần chủ sở hữu phê duyệt phát hành.
12. **Bước kế** — Tạo regression dựa trên ply 7 và xung đột hai tab rồi thực hiện R01/R02 trong đợt triển khai được phép. Rà lại prerequisite trước Task 24. Không mở task canonical trong audit.
