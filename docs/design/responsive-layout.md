# Navigation and layout

## PHẦN II  /  05

Kiến trúc thông tin và responsive

Một app shell, một board renderer, nhiều workspace theo mục đích. Không biến ứng dụng thành bảng điều khiển kỹ thuật.

| Không gian | Thứ bậc và hành vi |
| --- | --- |
| Play | Tiếp tục ván đang chơi → Play AI (Practice/AI Ranked) → Play Online → Play a Friend → Local Two Players. Chỉ một CTA chính theo ngữ cảnh. Standard/Chess960, thời gian và điều kiện rated rõ trước Start. |
| Opponents | Tìm đối thủ AI, hồ sơ, yêu thích, rival, recent games và Challenge; nhãn AI, nguồn dữ liệu. Không tạo màn hình matchmaking người thật giả. |
| Library / Review | Library quản lý ván, filters, import/export/backup; Review mở đúng game_id. Dùng cùng route/state khi quay lại, không nhân đôi lịch sử. |
| Train | Due/New/Review ahead, puzzle, giải thích, Again/Hard/Good/Easy. Không biến điểm luyện tập thành Elo. |
| Study / Explorer | Study workspace và Opening Explorer local trong cùng nhóm, biến và notes riêng. World Explorer disabled có lý do nếu chưa đủ điều kiện. |
| Friend / Settings | Friend từ Play và mục phụ; Settings grouped theo hiển thị, board, audio, tương tác, data/privacy, app/version/rights; không thêm tab trùng. |

## Layout theo thiết bị

| Viewport | Bố cục và ưu tiên |
| --- | --- |
| 320–599 px | Header logo mark + tiêu đề ngắn; bottom nav gọn (Play, Library, Train, Study, Thêm), Opponents/Friend/Settings trong sheet hoặc CTA ngữ cảnh; safe-area; board vuông, strip đối thủ trên, người chơi dưới, action row; notation/eval/analysis trong sheet hoặc phần cuộn duy nhất. |
| 600–1023 px | Tablet/landscape: rail hoặc compact nav; board + side panel khi chiều cao/chiều rộng thực đủ; nếu thiếu, chuyển layout mobile. Không cố ép panel cạnh board. |
| ≥1024 px | Sidebar gọn có icon/label, board chính centered và giới hạn theo viewport height; panel phải 280–420 px theo nội dung; player strips sát board. Notation/Review tabs có scroll nội bộ khi cần; không cuộn toàn page chỉ để đánh. |
| Short landscape / zoom | Dựa container available height; board có kích thước hợp lý, clock và thoát Zen còn thấy; preserve cursor/route/focus trên resize/rotate. Không chặn browser zoom; 200% reflow, không horizontal page overflow. |

Định nghĩa board-first  Từ ván đang chơi hoặc Review, bàn cờ, đồng hồ/trạng thái và thao tác tiếp theo luôn có ưu tiên thị giác. Sheet/modal không che thao tác quan trọng một cách mặc định. Không ép board sticky nếu làm mất không gian ở 320px hoặc keyboard/IME.

## Shell implementation map

The shell owns presentation and focus only. The shared board, practice lease and worker stay mounted. Hash routes remain compatible with saved links. A selected workspace precedes setup in the layout. Never recreate the game to scroll it into view.

| Entry | Destination | Guard or return behavior |
| --- | --- | --- |
| Play | #opponents, /opponents/{slug} | Keep live board and clock before setup. Profile and corpus navigation retain existing browser state. |
| Library | #library, #review/{id} | Preserve the finished ID. A review remains subject to the game's authority guard. |
| Train | #train, #train/{id} | While a game is active, keep it visible and explain why training must wait. |
| Study | #study, #study/{id}, #study/position, #explorer | Preserve editing focus inside child routes. Archived games enter through the existing Study game flow. |
| More | Position analysis, Opening Explorer, Opponents | A temporary browser history entry lets Back dismiss the popover without remounting the route. Escape restores focus. |
| Settings | #settings | A direct link keeps display controls within one action on small touch screens. |

At 1024 px and above use a labeled sidebar when height permits. Compact tablets use a top row. Below 800 px the five navigation actions sit above the safe inset. Short landscape keeps navigation in document flow so it cannot obscure the board. Zen removes the shell. No destination implies live matchmaking. Browser controls and real-device navigation have separate qualification gates.
