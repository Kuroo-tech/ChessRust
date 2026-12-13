# Play, motion, Review and Study

## PHẦN II  /  06

Play, bàn cờ và tương tác

Cảm giác chơi cờ thật đến từ hai đối thủ, nhịp đồng hồ, độ chính xác và phản hồi rõ ràng — không phải số hiệu ứng.

## Từ chọn ván đến kết thúc

- Setup: chọn AI practice / ranked đủ điều kiện / online / friend / local two-player; chọn variant, time preset, color; hiển thị “Không tính Elo” hoặc điều kiện rated. AI intro cancelable 250–800 ms theo contract; online queue chỉ trạng thái từ server.

- Play: opponent strip trên, your strip dưới mặc định. Avatar local, tên, AI/Friend/You, color, Elo đã xác nhận hoặc practice anchor/estimated, clock, active/low/disconnected, captures và material signed (P=1, N/B=3, R=5, Q=9). Flip đổi presentation, không đổi clock/FEN/ply. Profile mở sheet không pause ván.

- Toolbar: Flip, Zen, Draw nếu bật, move history/return live; overflow menu draw offer/resign/abort tùy trạng thái, không gợi ý engine trong live ranked/human. Zen giữ clock, status, exit. Modal promotion 4 lựa chọn, focus restore; auto-queen có override.

- Kết thúc: kết quả thật, reason, rating delta chỉ receipt hợp lệ hoặc pending/unrated; Review mở đúng ID, rematch ID mới, Save/Retry nếu lỗi. Route guard không mất ván, timer không bị animation đóng băng.

## Input và playback

| Tương tác | Quy tắc không được phá |
| --- | --- |
| Click / tap / drag | Cùng BoardInteraction reducer; drag preview không commit, threshold mouse ~4/touch ~8 px, pointer capture/cancel, suppress synthetic click; invalid move revert và feedback; castling Chess960, EP, promotion đúng typed move. |
| Keyboard / focus | Roving focus, arrow/Enter/Space, Escape cancel, F flip; không chặn IME/input. Chỉ announce state đáng kể, không mỗi tick. Đồng hồ giữ tabular figures và chính sách <10s tenths. |
| Annotation | Desktop right-click mark/right drag arrow; left click trở về Move/clear theo setting và contract, modifier/Draw explicit. Mobile Vẽ toggle, tắt clear live marks nếu chọn; lưu Study/Review bằng Save node. Giới hạn 64 marks; canonical square, không raw SVG. |
| Premove | Một intent; replace/cancel; revalidate sau đối thủ commit/ack, không credit time. Clear on disconnect, undo, route/game change, stale/flagged/illegal. Không multi-queue hoặc 100ms giả; không premove trong Review/Study/Train/correspondence. |
| Animation | Nội suy hiển thị sau canonical commit; castling hai path, EP đúng capture square, promotion đúng arrival; resize/flip/interrupt kết thúc an toàn; reduced-motion immediate; replay giữ cursor, không thay record. |

Nguồn quy tắc: CONTRACTS/03, /04, /07 §7.2–7.4; baseline docs/task-16-design.md và evidence Tasks 16–18.

## PHẦN II  /  07

Review và Study: học qua nước đi

Một người chơi cần hiểu điều vừa xảy ra trước khi nhìn thấy thống kê. Sự tự tin của UI phải đúng với sự tự tin của engine.

## Review workspace

- Đầu trang: kết quả ván, 2 người chơi, variant/time, coverage. Khu vực chính: board + move list đồng bộ graph White perspective. Khi chọn một ply, làm nổi nước đã đánh, class + mô tả ngắn; “Vì sao?” mở evidence, không bịa tactical explanation.

- Panel contextual: played/best, signed score đúng perspective, mate marker M±n/typed outcome, PV có nút Preview/Stop/Quay lại. Preview chạy từng nước hợp lệ từ đúng root, không thay cursor chính/record/rating; user có thể tạm dừng, tua, reduced-motion. Hiện rõ đây là line engine, không phải nước thực tế.

- Quick/Standard/Deep theo budget canonical, actual nodes/depth, progress từ ply hoàn tất, cancel/retry/resume theo checkpoint. Partial có nhãn coverage; unavailable khi chưa đủ confidence. Không fake %; không reset board khi đổi preset; chặn stale result bằng game_id/path/config/generation.

| Nhãn dữ liệu | Cách trình bày |
| --- | --- |
| Best / Accurate | Tốt nhất / Chính xác; green-ish semantic + symbol và text. Class lấy từ canonical v1, không suy từ cp chênh thô. |
| Inaccuracy / Mistake / Blunder | Thiếu chính xác / Sai lầm / Sai lầm nghiêm trọng; warning → danger, text + shape; không làm nhục người chơi. |
| Unknown / partial | Chưa đủ bằng chứng / Một phần. Coverage per side; ChessRust Accuracy phiên bản v1, không gọi là accuracy nền tảng khác. |
| Great / Brilliant | Xuất sắc / Tuyệt diệu là badge Qualified bổ sung, không thay class. Hiện đang disabled (Task 13/20); không hiển thị badge thật hay âm thanh thắng khi chưa qualified. |

## Study và thử biến

Nút “Thử biến” mở analysis copy tại node đang chọn; drag/tap nước hợp lệ bất kỳ để rẽ nhánh, undo branch, rename/comment, mark, compare MultiPV, save annotated PGN hoặc return mainline. Variation Tree theo ply/indent và branch disclosure, không sửa archived GameRecord, graph/accuracy mainline hoặc Elo. Custom FEN chỉ qua flow import/validation hiện hữu; không cho đặt quân bất hợp lệ bằng drag trong board bình thường. Study notes/tag và save revision; stale analysis không ghi lên node khác.

Nguồn: CONTRACTS/06, /09; evidence Tasks 13, 20, 21. Great/Brilliant bị vô hiệu hóa vì fixture chưa đủ tổng quát, không phải vì UI thiếu icon.

## Shared board implementation

| Event | Visual response | Invariant |
| --- | --- | --- |
| Select or focus | Rounded selection, square two-tone keyboard frame | Keep the same canonical square across flip. |
| Destination | Quiet dot with contrasting halo, capture ring, check dashes, paired last-move bars | Keep target and overlay layers transparent to input. |
| Draw or preview | Solid manual arrow, broken preview line, dashed source and double premove target | Keep the 64-mark limit and one revalidated intent. |
| Promote | Native modal, four choices and cancel. Escape returns focus to the destination. | Clock continues. No move on cancellation. Shift at release or Shift+Enter requests a choice. Touch users can turn off auto-queen before moving. |
| Low time | Bold warning label alongside existing text and tenths | Clock authority and cue timing stay in the existing implementation. |
| Motion | 180 ms travel and typed special-move transitions | Stop interpolation on resize or flip. Reduced motion is immediate. |

Auto-queen is opt-in for the mounted board, including its premove chooser. Remounting starts with explicit choice. The default portable preference record has no auto-queen field. Do not overload another preference. The same reducer admits the chosen piece and checks the current context before it reaches the game.

## Reading a completed Review

Read the mover’s score and White’s graph separately. Blue marks the best line and gold the played move. The larger graph point follows the selected report. A hollow point means the engine reported mate. The comparison panel exposes bounds and mate verification. Gaps do not imply equality.

| English | Vietnamese | v1 display meaning |
| --- | --- | --- |
| Best | Tốt nhất | Same move or smallest loss band |
| Accurate | Chính xác | Next band |
| Inaccuracy | Thiếu chính xác | Small error |
| Mistake | Sai lầm | Larger error |
| Blunder | Sai lầm nghiêm trọng | Highest loss band |
| Unknown | Chưa phân loại | Evidence is insufficient. Show the reason and omit loss. |

The [v1 model](../../crates/chess-bot/src/review/model.rs) owns the thresholds. Loss is a dimensionless model difference at the same root. Never read it as calibrated odds. Play advances one legal move every 900 ms on explicit request. Pause preserves the position. Stop returns to the comparison root. Selecting another report or loading another checkpoint invalidates playback. A saved variation requires a separate action. Reduced motion suppresses transitions and manual stepping stays available.

## Study position and history

| Mode | Board and navigation | Writes |
| --- | --- | --- |
| Reviewing | Show the position before the selected archived move. Path and children describe that root. | Inspect only until Explore. |
| Playing a line | Step through legal moves from the comparison root. Keep graph and archived cursor at the report. | No automatic save. |
| Editing | Root, six recent ancestors, current SAN and collapsible continuations. Keyboard jumps return focus to the stable heading. | Legal moves edit the analysis copy. Save notes and marks explicitly. Confirm deletion and retain undo. |
| Local Explorer | Show source, position, variant and outcome counts. Keep partial and empty states distinct. | Index only local data. Cancel and rebuild derived data. No remote World source. |
