# ChessRust design guide

**Precision Minimalism** gives the board priority over chrome. Use this guide for presentation and the [numbered contracts](../../docs.md) for behavior. Read the [execution rules](../../AGENTS.md) and [UX roadmap](implementation-roadmap.md) before editing. Evidence lives separately. The 13 December 2026 snapshot below describes the original review. Use current receipts for decisions.

![Owner-supplied art direction](references/brand-concept.png)

- [Mark and typography](brand-identity.md)
- [Semantic tokens and controls](design-system.md)
- [Navigation and layout](responsive-layout.md)
- [Play, motion, Review and Study](interaction-design.md)
- [Opponents, Library, Train and Settings](workspaces.md)
- [Online states, accessibility and budgets](states.md)
- [Source map](sources.md)

HỆ NHẬN DIỆN  /  PRODUCT DESIGN CONTRACT  /  KẾ HOẠCH CODEx

ChessRust

Đặc tả thương hiệu và trải nghiệm sản phẩm

Precision Minimalism  ·  Một bàn cờ, một trải nghiệm, một bản sắc.

Hình 01. Brand board đã tạo: định hướng nghệ thuật, không phải ảnh chụp bản build hoặc bộ SVG production. Các mã màu và quy tắc ở phần II mới là tiêu chuẩn triển khai.

Mục tiêu  Đưa ChessRust từ giao diện chức năng đã được kiểm chứng đến một sản phẩm cờ vua có nhận diện độc lập, dễ nhớ, board-first, đồng nhất Web/PWA, Windows, Linux và Android; bảo toàn toàn bộ canonical specification và 30 task hiện hành.

13/12/2026  - Tài liệu thiết kế đề xuất cho chủ dự án và Codex  •  10 task UX có tiêu chí nghiệm thu riêng

## PHẦN I  /  01

Điểm xuất phát và phạm vi

Đọc hiện trạng trước khi thay đổi. Không coi kết quả kiểm thử lịch sử là kết quả build mới.

Repository quan sát: Kuroo-tech/ChessRust, nhánh main và work cùng HEAD 74f1d9fa548b… (đọc ngày 13/12/2026); còn nhánh task/29-native-qualification. Báo cáo stabilization mô tả trạng thái trước lần đồng bộ, nên tên nhánh WIP trong báo cáo là lịch sử. Không sửa repo trong tài liệu này. [R1–R3]

Công nghệ hiện tại: Rust-first: Leptos CSR 0.8.23 + Trunk, chess-ui, chess-core, chess-bot, chess-store, chess-connect, chess-server và Tauri 2. CSS hiện tại assets/opponents.css dùng light evergreen/dark forest, Sage/Clay và system UI. index.html có favicon data:,; cấu hình Tauri trên main vẫn mang tên Feasibility và bundle tắt. Đây là cơ sở để chuẩn hóa nhận diện, không phải kết luận về ảnh UI runtime. [R4]

| Hạng mục | Bằng chứng hiện hành / giới hạn |
| --- | --- |
| 16–18 | Task 16 thiết kế/accessibility; 17 input/annotation/premove; 18 offline gameplay đều verified-local. Giữ board renderer, state machine, clock, record và settings đã kiểm chứng. |
| 13, 20, 21 | Accepted-with-disabled-capabilities: Core Review v1, Variation, FSRS, Library, Study, Opening Explorer. Great/Brilliant, WDL v2, Syzygy và World Explorer chưa được qualified. |
| 22–23, 27 | Server foundation/authoritative match đã kiểm chứng scoped; PWA offline được chấp nhận, scalar/HCE fallback; standalone đã được kiểm chứng trong stabilization. Không đồng nghĩa dịch vụ public đang live. |
| 24–26, 29, 28, 30 | 24-C chưa có qualified anchors/human pilot; 25/26 phụ thuộc 24; native 29 bị chặn bởi F-14 icon, physical Android, interactive Linux, Windows VHDX/offline/signing. 28/30 chưa đủ prerequisites. |

Phản hồi định hướng cần chuyển thành yêu cầu

Các nhận xét UI trước đây: nhiều panel ngang cấp, thiếu điểm nhấn; bàn cờ mất khi cuộn mobile, thanh điều hướng chật; thiếu player-bar giàu ngữ cảnh, Review thiên số liệu kỹ thuật, muốn thấy lý do/đường đi tốt và cảm giác nước đi hay; phân tích muốn kéo quân thử biến; muốn AI có hồ sơ, đối thủ và tái đấu tự nhiên. Đây là yêu cầu thiết kế và giả thuyết cần tái kiểm chứng trên HEAD hiện tại, không gán là lỗi còn tồn tại nếu chưa tái hiện.

Quy tắc ưu tiên  Canonical CONTRACTS/07 §7.5 và §7.3 thắng mọi ý tưởng cũ: một premove mặc định, thời gian thực, không chuỗi 5 nước/100 ms giả; kéo quân thử biến hợp lệ trong Study/Review, không sửa lịch sử thật. Không Apple, không UI framework song song, không phá frozen spec.

Nguồn: [R1–R7], [R10–R13].
