# 12 · Phản biện roadmap và thứ tự thực thi

| Cũ | Phán quyết | Phạm vi, dependency và rollback |
|---|---|---|
| R01 | MUST IMPLEMENT | Giữ mục tiêu, bỏ ý tưởng chỉ thêm button. V01 dùng core, kiểm deadline, trạng thái cuối N03. Tách V04 vì tương thích dữ liệu. Rollback chỉ ngừng entry mới, không đảo ván. |
| R02 | MUST IMPLEMENT | Giữ CAS, rút yêu cầu lưu nhánh tự động. V03 phụ thuộc V02 để có trạng thái xác nhận. Không quay về writer có khả năng mất nháp. |
| R03 | MUST IMPLEMENT một phần | Đảo chiều dependency. V02 làm trước V03, tách V10. REMOVE FROM ROADMAP việc xóa probe ngay. Giữ test đọc record thật kể cả khi quay lui UI. |
| R04 | MUST IMPLEMENT trước phân phối | V06 bỏ sửa 526, vẫn xét graph và quyền. Gói target thiếu SDK là BLOCKED cho kết luận, không chặn làm test fixture. Khi script lỗi phải giữ gate. |
| R05 | SHOULD IMPLEMENT | V05 chạy độc lập. Gate hai ngôn ngữ bắt buộc kể cả khi dùng phương án launcher khác. Không để rollback bỏ kiểm tên Việt. |
| R06 | SHOULD IMPLEMENT phần đo | V07 cần trước beta online. DEFER scheduler mới. Không có rollback dữ liệu vì chưa sửa writer. |
| R07 | OPTIONAL | V08 chỉ thêm đường dẫn khi không có thẻ, không phụ thuộc logic V05. Bỏ CTA được mà không thay grade. |
| R08 | SHOULD IMPLEMENT | V09 formatter typed. Không gộp vào V01 vì dữ liệu khác. Không phải chờ locale harness mới có thể viết test enum. |

## Danh sách thực thi

1. [V01 · Quyền claim và lý do kết thúc](tasks/V01.md) — F01, N03 · MUST IMPLEMENT.
2. [V02 · Tách ACK game khỏi probe](tasks/V02.md) — F03 · MUST IMPLEMENT.
3. [V03 · Cứu nháp và mở lại bản thắng](tasks/V03.md) — F02 · MUST IMPLEMENT.
4. [V10 · Chơi tạm khi không mở được kho](tasks/V10.md) — N02 · MUST IMPLEMENT.
5. [V04 · Kiểm tra claim khả thi trên record local](tasks/V04.md) — N01 · MUST IMPLEMENT.
6. [V06 · Xác minh graph shell theo target](tasks/V06.md) — F05 · MUST IMPLEMENT.
7. [V05 · Cố định locale các test persistent](tasks/V05.md) — F04 · SHOULD IMPLEMENT.
8. [V07 · Đo độ trễ tới hạn của actor](tasks/V07.md) — F06 · SHOULD IMPLEMENT.
9. [V09 · Dịch dữ liệu Review có kiểu](tasks/V09.md) — F08 · SHOULD IMPLEMENT.
10. [V08 · Dẫn đường khi chưa có thẻ](tasks/V08.md) — F07 · OPTIONAL.

Thứ tự tuyến tính cho một người. V01 → V04 và V02 → V03 → V10 là hai chuỗi riêng. Có thể làm helper xuất của V03 trước dialog để mở V10. V05–07 không có dependency code UI mới. Không sửa đồng thời cùng vùng opponents.rs mà không thống nhất fixture. Các phiếu chứa điều kiện nhận, hồi quy, rollback và bằng chứng riêng. Chỉ là kế hoạch audit. Trước khi thực hiện cần phê duyệt, ánh xạ vào task canonical và kiểm tra lại prerequisite theo §12.4.
