# 05 · Phục hồi và tranh chấp ghi

GameLease::acquire trả Ok(None) nếu navigator.locks vắng. Callback ifAvailable không nhận được lock dẫn tới lỗi acquire. Cả lỗi API khác cũng có thể bị UI diễn giải là cửa sổ khác. Lease gắn origin, không phải kiểm soát ghi đa process. [Đối chứng](evidence/recovery.log) có locks hoạt động, đóng tab rồi lấy lại được ở paused.

| Ca đã kiểm | Quan sát và kết luận |
|---|---|
| Một tab | Ghi bình thường. Abort transaction và ném QuotaExceededError tại put giữ bản 0 ply, retry lên 1. Lỗi tiêm không tương đương làm đầy đĩa. |
| Hai editor thiếu locks | B resume và e5. Đóng B. A c5 vẫn conflict hai lần. Mở lại thấy e4 e5. Chỉ nháp A có nguy cơ mất. |
| Đua thật trong hai tab Chromium | BroadcastChannel phối hợp c5 và Resume cùng revision, bốn lần một thành công một conflict. Không chứng minh mọi lịch xen kẽ. [Log](evidence/fault.log). |
| Permission và version | Hai trường hợp chặn move sau retry, chỉ permission/unavailable phù hợp chơi tạm. |
| Đóng ứng dụng | Đóng/reload sau ACK khôi phục paused. beforeunload:888–898 không bảo đảm flush async. Chưa chạy kill trong lúc ghi, restart toàn browser với ván mở hay power loss. |

**Tại sao kẹt.** opponents.rs:674–724 dùng revision kế làm expected lần tiếp và clone head để giữ nếu fail. Khi sai, front không bị pop. Retry không đổi precondition. Tick dừng khi Conflict, guard chặn action, recovery_list lọc cùng ID. Close tab thắng không đảo revision. Repository::persist trả Ok nếu bản giống hệt, kiểm expected, continuity, final tồn tại và generation. finalize_local kiểm riêng idempotency và matches_final. Không phải mọi Conflict đều do tab khác. Cập nhật hồ sơ hoặc study có thể làm generation đổi, cần test đua riêng.

**Giải pháp tối thiểu.** Giữ giao dịch và CAS. Khi conflict, giữ nguyên queue, khóa input và hủy worker, đọc snapshot nhất quán chỉ cho ID active và final. Nếu API hiện tại đọc hai key riêng thì dùng generation trước/sau có giới hạn, thất bại thì giữ nháp. Nếu record đúng bằng head, dùng lại commit idempotent. Nếu active còn đúng expected, chưa final và continuity hợp lệ, cho thử nguyên request một lần. Lại conflict thì dừng. Nếu khác, không rebasing, không thay revision đích, không đảo lịch sử. Hiện bản kho và nháp với lượt cuối, số ply, người chơi. Cho tải nháp trước, hoặc xác nhận rõ việc bỏ phần chưa lưu để nạp bản kho đã đọc lại. Nếu không có bản phù hợp hoặc đọc lỗi, giữ nguyên nháp và cho xuất. Không tự bỏ khóa trước khi xử lý xong.

Xuất snapshot mới nhất hợp lệ, không chỉ head khi có nhiều lệnh đang chờ. Dùng ExportBundle::build trên snapshot tách riêng với ID local mới, đồng bộ id và game_id, kiểm validate/restore_paused hoặc from_dto, không chép receipt, profile hay tăng số ván. Không tự merge_import_copies vì backup/copy.rs:25–46 chỉ xử lý xung đột Kind::Game, không bao quát ActiveGame. File phải thử import lại trên kho sạch trước khi nhận. Nếu dữ liệu không thể encode, vẫn giữ nháp và thông báo. Tải xuống không đồng nghĩa Saved.

Native dùng chung guard và revision nhưng redb::commit:139–185 đặt Immediate, so generation trong transaction. Chưa xác minh OS cho phép hai tiến trình mở cùng file. Thử hai handle với thư mục riêng, nếu bị từ chối ở open thì kiểm lỗi và lần mở sau. Không khẳng định cùng hiện tượng trên Linux/Android.
