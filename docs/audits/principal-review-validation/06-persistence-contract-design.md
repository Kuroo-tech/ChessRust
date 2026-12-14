# 06 · Hợp đồng xác nhận lưu

| Đường | Tín hiệu chính xác | Điều không được suy ra |
|---|---|---|
| Analysis #storage | web.rs UI:27,248 gọi probe, đọc/ghi chessrust-task1.bootstrap hoặc read_task1_probe trên task1.redb | Không chứng minh đã mở kho ván, càng không xác nhận move. |
| Web game | GameWrite::commit → web::local_game → ipc::dispatch → Repository → IDB chess_rust_db.repository → transaction complete | put success, navigator.storage.persisted hay sentinel không thay ACK. Abort không phải thành công. |
| Native | local_repository → Repository<Redb> → txn.commit → IPC Response::Committed | Không lấy kết quả từ marker hay từ UI đã vẽ nước. |
| Official | S commit journal và rating, gửi event. Cache receipt xác minh riêng | Không dùng ACK local để thay server hoặc tự tăng Elo. |

Web::IndexedDb::open:389–414 tự có probe sentinel và Capability. strict được yêu cầu, có fallback nếu API từ chối option. Không mô tả đây là bảo đảm fsync. BrowserStorage::open có Memory nhưng đường local_game_request:831–840 gọi thẳng IndexedDb. Chỉ example Task 15 gọi helper đó. Không chuyển mỗi lần ghi sang một Memory mới.

**Bất biến bắt buộc.** Saved chỉ đúng cho bản hiển thị có ACK đúng ID và đúng thế hệ phiên, không còn write chưa xác nhận cho phiên bản mới hơn. Readback khi recovery chỉ chứng minh bản đã đọc. Tick là projection, không cần ACK cho từng frame. Không dùng một số revision để đại diện cả game, record và kho.

Giữ một trạng thái writer theo ván. Dùng các trạng thái sau làm mô hình chứ không tạo thêm sáu boolean.

- Chưa lưu khi chưa có ACK hoặc chơi tạm. Chế độ tạm có banner xuyên route và xuất file.
- Đang lưu khi có head/in-flight. ACK khớp mới pop, còn tail vẫn đang lưu.
- Đã lưu khi hoàn tất đúng phiên. Giữ riêng capability at-risk hoặc durable.
- Lỗi ghi mang nguyên nhân cụ thể. Retry cùng request, không mất queue. Không retry phiên bản mới.
- Xung đột là lỗi cần chọn theo §05. Phục hồi là hành động, không cần một flag recovery_required song song.

Revision hiện dùng để xếp hàng phải mang tên thể hiện dự kiến. Gắn token phiên và thứ tự local với head, kiểm trước pop. Dùng projection từ queue và kết quả write, không tạo global store khác. Khi bắt đầu từ bản đọc lại, khởi tạo ACK từ record đã kiểm chứng. Không cho response Read đóng vai trò ACK Persist dù web::local_game hiện gom cả Record và Committed vào Option. Chưa quan sát dispatch trả sai variant.

Khi từ chối quyền ngay từ bước mở, cho lựa chọn rõ chơi tạm offline. Giữ một phiên RAM cho ván đó, không giả định lưu thành công, không auto-sync khi quyền quay lại. DB mới hơn phải báo phiên bản và từ chối ghi. Quota khuyên xuất trước, chỉ dọn cache tái tạo khi được phép. Lỗi xảy ra giữa ván giữ bản cuối và nháp. Không ngầm chuyển kho chính.
