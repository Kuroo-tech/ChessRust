# 11 · Quyết định kiến trúc

**Giữ mô hình module hiện hành.** Không có bằng chứng cần viết lại. Tập trung vào ba điểm có thể kiểm bằng test.

1. **Quyết định luật thuộc core.** Dùng một predicate cho UI preview, reducer và kiểm tra khả năng claim trên DTO local. Không di chuyển quyền quyết định trận official khỏi S. Corpus có witness được kiểm chính xác, DTO cũ chỉ có thể chứng minh khả năng. Không chuyển guard này thành nguồn quyết định Elo.
2. **Cam kết dữ liệu thuộc backend.** Tách capability, revision domain, record revision, generation và write token. Giữ order, idempotency, lease và CAS. Chỉ thêm trạng thái local khi phải biểu diễn lựa chọn thật của người chơi. Không biến conflict thành retry vô hạn. Bản nháp tách khỏi record thắng và hồ sơ.
3. **Phạm vi runtime phải chứng minh theo artifact.** Tách thông tin chẩn đoán, fixture và báo cáo phân phối. Kết quả cargo metadata, lock inventory và reachability trả lời ba câu hỏi khác nhau. Chưa đổi scheduler, không thêm dịch vụ, không thay framework.

```mermaid
flowchart LR
 Input --> Choice[Move hoặc Claim]
 Choice --> Domain[ChessGame kiểm lại]
 Domain --> Pending[LocalGame và GameWrite]
 Pending --> Commit[CAS và transaction]
 Commit -->|đúng token| ACK[Đã lưu revision tương ứng]
 Commit -->|xung đột| Compare[Đọc đối chiếu]
 Compare -->|vẫn hợp lệ, một lần| Commit
 Compare -->|khác nhánh| Preserve[Xuất nháp hoặc nạp lại có xác nhận]
 Pending -->|chọn phiên tạm| Temp[Chỉ RAM và xuất]
 S[Server actor] --> PG[Commit official]
 PG --> Signed[Receipt chỉ đọc]
```

Sơ đồ là đích đề xuất. Với chế độ tạm chọn trước ván thì không đưa write vào durable queue. V01 và V04 chia sẻ truy vấn, khác rủi ro phát hành. V02 thay nhãn trước khi rút probe. V03 và V10 dùng chung export nhưng khác lifecycle. Rút IPC legacy, ghi witness vào schema mới, snapshot server và đa writer đều hoãn tới khi có migration, bằng chứng và phê duyệt riêng.
