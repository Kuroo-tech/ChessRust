# Gate phát hành

| Mốc | Kết luận | Điều kiện còn thiếu |
|---|---|---|
| Development | Đủ tiếp tục phát triển cục bộ | Kiểm tra lại trên commit có DCO và CI trước merge. |
| Alpha | Chưa xác nhận | Chưa đủ ma trận lỗi liên quan tới redb, bản cũ có đồ thị phụ thuộc, stale ACK khác phiên và đường xuất lỗi. |
| Beta | Chưa xác nhận | Cài, cập nhật, trợ năng và thiết bị thật theo từng target. Online cần staging được phép, hai mạng và SLO đã duyệt. |
| RC | Chưa đạt | Các nhánh 24–26, 28, 29 và đầu vào Task 30 chưa có đủ bằng chứng. Cần đối chiếu binary, giấy phép, quyền IPC, khôi phục và vận hành. |
| Stable | Chưa đạt | Chưa chạy đủ Task 30, tái dựng độc lập, CI trên commit cuối và phê duyệt phát hành. |

Không dùng số lượng task hoặc điểm tổng hợp để thay tiêu chí. Không triển khai dịch vụ, tạo tag hay ký gói.
