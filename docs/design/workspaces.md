# Opponents, Library, Train and Settings

## PHẦN II  /  08

Vũ trụ AI, Library, Train và Settings

Sản phẩm có chiều sâu nhờ dữ liệu đúng nguồn và đường đi tiếp theo rõ ràng; giữ offline-first và không bắt đăng ký.

## Opponents và hồ sơ AI

Roster tối thiểu 24 bot stable theo contract. Avatar local + tên + AI label; style/repertoire hoặc estimated anchor có nguồn, W/D/L thực, head-to-head, recent games, favorite, Challenge/Rematch. Tách simulated corpus khỏi ván cá nhân. A → replay A/B → B → replay B/C → C → Challenge: giữ scroll/filter/cursor/orientation/focus, stack tối đa 32, pagination 20, LRU 100. Không fake người online/ngày tháng/điểm Elo. 90% |Δ|≤100; 10% 100<|Δ|≤200 khi đủ pool; fallback/widen minh bạch; offline dùng last confirmed hoặc target 1200, không Elo local.

## Library và dữ liệu cá nhân

List/table desktop và compact rows mobile: kết quả, đối thủ, variant, time, nguồn, ngày nếu có, Review trạng thái. Search/filter/sort/pagination; empty state có CTA chơi/import, không tạo card giả. Import PGN/FEN preview, valid/invalid/conflict, explicit confirm/cancel; raw PGN nguyên bản, annotated export riêng. Backup portable local, conflict preview, merge/restore có xác nhận; lỗi persistence hiện retry/unsaved, không xóa dữ liệu. Personal stats có denominator, source, sample size, one confirmed Elo trend chỉ từ ledger cache.

## Train (FSRS) và Opening Explorer

- Trainer: Due today, New, Review ahead opt-in; card puzzle board-first, hint/try again, giải thích + best line; Again/Hard/Good/Easy có preview lịch; undo qua correction event, không xóa log. Tiến độ luyện tập độc lập Elo/Review Accuracy, không ép streak.

- Explorer: nguồn local, variant + initial position, count W/D/L/unfinished, sample size và denominator; personal default excludes corpus/import, filter rõ. Index progress/cancel/rebuild/partial; book weights tách counts; không gửi FEN ra mạng. World Explorer và tournament chỉ hiện capability state hợp lệ, không giả dữ liệu.

## Settings và tùy chỉnh

Nhóm Display (light/dark/system, language EN/VI, board palette/pieces, coordinate, reduced motion), Gameplay (legal targets, last move/check, auto-queen, premove, flip, draw bindings), Sound/haptic, Data/Privacy (backup, import, local storage status), About (build/source/licenses). Persist display_preferences và Repository hiện hữu; thay đổi theme preview ngay, lỗi save giữ session và cho retry; reset setting không reset games. Chỉ hiện chức năng theo capability thực.

Nguồn: CONTRACTS/04, /07, /08, /09; evidence Tasks 11–12, 14–15, 19–21.
