# 11 · Quyết định đơn giản hóa

| Quyết định | Phạm vi | Lý do và điều kiện |
|---|---|---|
| KEEP | ChessGame, typed castling, BoardInteraction, worker, one Elo | Đã có đối chiếu perft, UI, replay và PostgreSQL. |
| IMPROVE | Claim, Train, Review | F01, F07, F08 lấp khoảng trống UI bằng dữ liệu sẵn có. |
| SIMPLIFY | Chỉ báo Local storage | F03 bỏ nguồn trạng thái giả sau khi thay consumer. |
| CONSOLIDATE | Launcher persistent context của hai suite | F04 chia sẻ cấu hình locale và cleanup, giữ assertion chuyên biệt. |
| REFACTOR | Chỉ phần xử lý lưu và xung đột của Arena | F02 cần biểu diễn retry tạm thời và revision conflict riêng. Không tách view chỉ vì 1.533 dòng. |
| REPLACE | Chưa có ứng viên toàn subsystem | Không chứng minh lợi ích thay Leptos, redb, cozy-chess hay search. |
| REMOVE | Chưa có xóa an toàn tức thì | Probe chỉ là ứng viên rút khỏi production sau migration test. |
| DEFER | NNUE, multi-thread, phân tán writer | Chờ baseline ghép cặp và qualification. |
| INVESTIGATE | Replay, wakeup, clone checkpoint | F06 và §03, §04, §07. Chưa đủ chứng cứ thêm cache. |

## Phụ thuộc cần tháo đúng thứ tự

**F03.** web.rs:27,248 → chess-store/src/web.rs:7–43 → IndexedDB thử hoặc native_invoke. Shell src-tauri/src/lib.rs:17,50–59, build.rs:3 và capabilities/task1-local.json cho phép read_task1_probe. scripts/task1-browser.py:42, task9-browser.py:144, task27-browser.py:207,350,359 và task1-purity.py:30–35 dựa vào marker hoặc quyền. Thay assertion bằng đọc lại record thật và kiểm tra lỗi trước. Giữ helper test native cho process_kill.rs và task11_profiles.rs. Kiểm PWA, Windows, Linux, Android và không xóa task1.redb của người dùng. Lỗi chuyển tiếp có thể làm smoke xanh giả hoặc shell mất quyền.

**F04.** task16-browser.py:246 và task27-browser.py:180 khởi tạo persistent profile khác nhau. Giữ extension zoom, certificate pin và channel install riêng, chỉ dùng chung lựa chọn locale và đóng profile. ux-layout.py và web.yml gọi các suite này. Regression quan trọng là vô tình bỏ kiểm tra accessible name hoặc không cài PWA thực. Đối chứng Windows trước, sau đó Linux CI. Không thêm thư viện runtime.

**F02.** Không hợp nhất generation toàn kho với revision của ván. GameWrite, checkpoint_now, save, recover và finalize phụ thuộc phân biệt đó. Không gộp bản cuối bất biến và nhánh phân tích. Khi nhánh chưa lưu bị kẹt, ưu tiên bảo toàn dữ liệu trước giảm số kiểu.
