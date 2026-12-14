# 13 · Kiến trúc đích

```mermaid
flowchart TD
  View[Play, Study, Review] --> Intent[BoardInteraction và claim intent]
  Intent --> Local[ChessGame local]
  Local --> Pending[Snapshot chờ lưu]
  Pending --> Repo[Repository CAS]
  Repo -->|commit| Saved[Revision đã lưu]
  Repo -->|lỗi tạm| Pending
  Repo -->|revision khác| Conflict[So sánh, giữ nháp]
  Conflict -->|người chơi chọn| Branch[Nhánh riêng không Elo]
  Intent -->|khi đủ gate online| Client[chess-connect]
  Client --> Authority[Server actor và ChessGame]
  Authority --> Ledger[(PostgreSQL và rating events)]
  Ledger --> Receipt[Receipt đã ký]
  Receipt -->|verify| Readonly[Cache chỉ đọc]
  View -->|sau ván hoặc Study hợp lệ| Worker[Worker Rust]
```

Đây là thiết kế đề xuất, chưa có adapter live trong client. Giữ nguyên public API trừ khi task sở hữu cho phép. Mỗi nước có một context gồm game, revision và side. Claim là ý định riêng, không chạy Play trước. Pending và Saved là hai trạng thái khác nhau. Conflict không tự ghi đè hoặc tạo điểm. Khi nhận kết quả online chỉ hiển thị delta đã xác minh. Không phục hồi Elo từ backup.

| Lựa chọn | Chi phí và lợi ích | Quyết định |
|---|---|---|
| Giữ toàn bộ | Chi phí thấp, giữ test hiện tại nhưng người chơi có thể bỏ lỡ quyền hòa và không cứu được nháp. | Chỉ phù hợp baseline. |
| Từng phần | Thêm test tại ranh giới UI/core, trạng thái lưu và graph target. Thay đổi hẹp, giữ dữ liệu và đường rollback. | Chọn. |
| Viết lại UI, event bus chung hoặc đa writer | Có thể giảm một số coupling nhưng cần tái chứng minh replay, auth, clock, focus, offline và migration. Không có benchmark hay giới hạn kỹ thuật bắt buộc. | Hoãn. |

Đặt quyết định về scheduler sau R06. Ưu tiên đo hàng đợi trước khi thêm snapshot cache. Không đưa search vào client online để bù trễ. Cấu trúc đích không đòi thêm crate mới.
