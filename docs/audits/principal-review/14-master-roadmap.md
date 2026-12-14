# 14 · Thứ tự triển khai đề xuất

ID R thuộc audit, không cấp quyền mở task canonical. P là mức ảnh hưởng, R là trình tự theo phụ thuộc. S dự kiến một thay đổi cục bộ, M qua nhiều module, L cần ma trận hồi quy hoặc thay đổi flow có dữ liệu. Mỗi PR giữ nguyên hợp đồng, khóa và schema trừ quyết định riêng được phép.

| Giai đoạn | Phiếu | Phụ thuộc | Mức |
|---|---|---|---|
| Luật | [R01 · Đòi hòa trước nước đi bị thiếu ở giao diện người chơi](tasks/R01.md) | Độc lập | P1 |
| Bảo toàn ván | [R02 · Thử lại bản lưu cũ không giải quyết xung đột revision](tasks/R02.md) | Độc lập | P1 |
| Tín hiệu lưu | [R03 · Chỉ báo lưu trữ đo kho thử nghiệm](tasks/R03.md) | R02 để dùng trạng thái lưu thống nhất | P2 |
| Phát hành | [R04 · Đồ thị kiểm tra phụ thuộc thiếu shell và số liệu notices lệch](tasks/R04.md) | Độc lập | P2 |
| Độ ổn định test | [R05 · Test persistent context phụ thuộc ngôn ngữ máy](tasks/R05.md) | Độc lập, chạy trước khi chốt R03 | P2 |
| Khả năng chịu tải | [R06 · Timer xử lý tuần tự và nạp lại toàn bộ journal](tasks/R06.md) | Độc lập, trước mở rộng online | P2 |
| Học tập | [R07 · Train trống thiếu đường tạo thẻ đầu tiên](tasks/R07.md) | R05 cho kiểm thử song ngữ | P3 |
| Diễn giải | [R08 · Diễn giải Review](tasks/R08.md) | R05, độc lập R07 | P3 |

R05 có thể đi trước R03 vì kiểm thử locale là đầu vào nghiệm thu. R04, R05 và phần đo R06 có thể chạy độc lập. Trước khi làm R01–03, lưu baseline đối chứng trước sửa. Ưu tiên đóng P1 rồi mới mở rộng tính năng. Sau R06 chỉ cấp ngân sách tối ưu nếu đo thấy vấn đề. R07 có thể giao riêng cho UX sau khi flow lưu đáng tin.

Sau các sửa chữa, kiểm tra lại DAG và fingerprint theo §12.4. Xét Task 24 nếu đủ prerequisite, sau đó các task 25–26 theo manifest. Task 29 là nhánh riêng. Chỉ nhập nhánh qua 28 và 30 khi đủ điều kiện. Không dùng các phiếu này thay 120 acceptance ID.
