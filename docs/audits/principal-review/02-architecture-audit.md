# 02 · Kiến trúc đang chạy

```mermaid
flowchart LR
  Browser --> UI[Leptos WASM]
  Tauri --> UI
  UI --> Core
  UI --> Bot[bot selector và review]
  Bot --> Core
  UI --> Store
  Store --> Core
  Store --> IDB[IndexedDB]
  Store --> IPC[Tauri local_repository]
  IPC --> Redb
  UI -->|DTO| Worker[compat worker]
  Worker --> Bot
  WSS[Test client qua TLS] --> Server[Axum]
  Server --> Core
  Server --> Store
  Server --> PG[(PostgreSQL)]
  Connect[chess-connect chưa có adapter]
```

Mũi tên gồm dependency và đường gọi runtime. Store phía server dùng chung kiểu dữ liệu, không biến IndexedDB thành nguồn Elo. [Tree host](evidence/tree.log) và [graph web](evidence/graph.log) không cho thấy chu trình crate hay server trong UI. Workspace loại shell, resolve riêng lock. Build đúng target quan trọng vì host web mặc định bỏ code cfg wasm32.

Position và ChessGame sở hữu luật, revision, lịch sử và clock. BoardInteraction tạo ý định, Arena kiểm context, gửi command và ghi snapshot. Việc xuống IndexedDB bất đồng bộ nên giữa nước đã được domain chấp nhận và bản đã durable có khoảng trễ. F02 cho thấy thiếu trạng thái xử lý xung đột trong khoảng đó. Lease điều phối cùng origin, CAS vẫn phải giữ.

Server tách auth, wire, actor, game, rating. match_service.rs:228–270 lấy advisory lock, tạo epoch, phục hồi phiên. Admission khóa ngắn, gắn thời gian cùng thao tác enqueue. Mailbox 24 và broadcast 32 giới hạn từng actor. Ghi transaction trước broadcast. Đổi sang đa tiến trình sẽ phải chứng minh lại thứ tự, fencing và đồng hồ. Giữ một writer cho tới khi có tải đo được.

Điểm ghép lớn nhất là opponents.rs, vừa điều phối AI, clock, lưu, profile vừa dựng view. Rút phần xử lý conflict khi thực hiện R02, giữ reducer duy nhất. Web dùng chess-bot cho matchmaking và Review (local_review.rs:402), search chạy worker. Không đưa thêm engine vào main thread. chess-connect/src/lib.rs chỉ một dòng mô tả. Chưa có căn cứ tạo transport thứ hai hay loại crate dự kiến cho online.
