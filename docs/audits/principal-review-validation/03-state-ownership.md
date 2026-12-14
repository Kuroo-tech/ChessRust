# 03 · Ai được quyền thay đổi trạng thái

Gọi L là phiên local Rust chạy trong UI, S là server Rust, W là IndexedDB trên web/PWA, N là redb qua IPC. L và S dùng chung luật nhưng không cùng quyền trên một ván official. Mỗi dòng mô tả vòng đời và đường lỗi.

| Trạng thái | Owner và writer | Reader và bản dẫn xuất | Đồng bộ, kết thúc, lỗi và nền tảng |
|---|---|---|---|
| Vị trí | ChessGame của L hoặc actor S, chỉ apply | Frame, FEN, legal targets, worker | ContextKey + revision, reject stale. W/N chỉ khởi tạo lại bằng replay. |
| Lịch sử | CommittedMove qua commit_move | danh sách SAN, cursor, PGN, DTO | Undo chỉ casual trước khi xong. S có journal PG, W/N final bất biến. Cursor không thay bàn live. |
| Lượt | Position.side_to_move | strip, input, turn guard | Đổi khi đi hợp lệ. Offer, claim, selection không tự chuyển. Cả hai variant. |
| Kết quả | game.finish hoặc board_terminal, S quyết định official | verdict, review, receipt | Chặn lệnh sau terminal. Kết thúc trước lưu có thể còn Unsaved. Uncertain không điểm. |
| Quyền hòa | validate_claim dựa vị trí và history | UI hiện tự lọc, bot và S gửi action | Tính lại theo revision ở submit. Không cache quyền lâu hơn vị trí. Analysis không kết thúc ván. |
| Clock | ClockState L hoặc S với anchor monotonic | now, view, DOM, deadline | Tick chỉ trình bày và đề nghị Flag. Khôi phục local paused. S đứt continuity thì abort unrated, không tính thời gian OS cũ. |
| Analysis | Cây study và node chọn, hoặc FEN riêng | PV, graph, bản ghi nguồn | Branch gắn nguồn, hủy generation cũ. Không ghi ngược ván. W/N lưu study riêng. |
| Ván lưu | Repository, transaction backend W/N | recovery list, Library, backup | persist theo expected và generation, finalize thay active bằng final nguyên tử. Conflict phải đọc lại. |
| Tình trạng lưu | Backend xác nhận, Arena trình bày | saving, save_error, nhãn probe riêng | Queue hiện dự đoán revision. Không đồng nhất committed với opened hay hồ sơ durability. Xem §06. |
| Tài khoản | PG, auth handler S | session và account view | Cookie/session qua kiểm origin và liveness, revocation đóng kênh. UI online chưa gắn, offline không cần account. |
| Phòng/trận | S reserve, ready, active projection và PG | participant, snapshot, broadcast | Epoch, transaction, game revision và seq. Mất ACK dùng command ID. Chưa có phòng công khai hoàn chỉnh trong client. |
| Kết nối | Từng socket S và transport của client tương ứng | heartbeat, subscription, stale UI dự kiến | protocol.rs:322–399 kiểm session khi hoạt động. Disconnect không dừng clock. Chưa có state machine client ship. |
| Elo | S tính từ snapshot, ghi cả hai account cùng transaction | receipt đã ký, read-only cache | lock một trận, event duy nhất, xác minh nguồn. Không phục hồi Elo từ backup W/N, không áp dụng delta local. |

## Sơ đồ hiện tại

```mermaid
flowchart LR
 Intent --> Core[ChessGame.apply]
 Core --> View[Live và history]
 Core --> Queue[GameWrite và expected kế]
 Queue --> CAS[Repository]
 CAS --> W[IDB complete]
 CAS --> N[redb commit]
 W --> Ack
 N --> Ack
 Ack --> Pop[pop và tiếp tục]
 CAS --> Error[save_error]
 Error --> Retry[Retry cùng head]
 Retry --> CAS
 Probe[task1 marker] --> Analysis[Local storage]
 WS[WSS session] --> Actor[Actor và ChessGame]
 Actor --> PG[transaction PG]
 PG --> Events[ACK broadcast receipt]
```

**Bất biến cần giữ.** Một command được chấp nhận tối đa một lần. Không đổi turn khi mới chọn nước. Không dùng cursor hoặc worker reply cũ làm live. Tách game revision, revision của record lưu và generation toàn kho. Checkpoint có thể tăng revision lưu mà không tăng game revision. Final record mang revision domain, không suy ra bằng revision kho + 1. Chỉ ACK cùng ID và lần ghi mới mở trạng thái Saved. Lỗi ghi không đảo kết quả domain và không cấp quyền ghi đè.

Điểm đọc để kiểm chứng gồm interaction.rs:17–107, game.rs:381–510,675–879, opponents.rs:319–370,617–779,1217–1260, repository.rs:361–410,532–606, match_service.rs:283–336,449–543, match_rating.rs:102–137 và receipt/transcript.rs:183–326. Chưa chứng minh mọi interleaving, đặc biệt hai process native.
