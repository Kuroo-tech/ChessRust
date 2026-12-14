# 05 · Trải nghiệm và thiết kế

## Từ mở ứng dụng đến ôn lại ván

Đã mở Trunk thật trên Chromium bằng Playwright, click, drag, chạm mô phỏng, keyboard, đi hết ván, review, phục hồi và kiểm tra ảnh. Không có người tham gia nghiên cứu. Kết luận thẩm mỹ là đánh giá của người kiểm toán. Không dùng Chess.com hoặc Lichess làm mẫu đối chứng.

| Điểm chạm | Quan sát | Quyết định |
|---|---|---|
| [Desktop](evidence/views/light-1440.png) | Sidebar cố định về thị giác, ba đầu vào cùng hàng, một nút màu chính. Avatar dễ phân biệt theo nhóm nhưng nhiều hình lặp. Bên dưới là thống kê, lịch sử mô phỏng và Analysis nối dài. | Giữ hành động chính. Cho lịch sử và công cụ phân tích có tiêu đề theo mục đích, không thêm một hàng tab. |
| [Tablet](evidence/views/dark-768.png) và [mobile](evidence/views/dark-390.png) | Thanh dưới bốn đích và More, grid bot giảm từ bốn xuống hai cột. Thiết lập dọc có thể chạm. [Ngang](evidence/views/light-844.png) ít chỗ dưới header. | Mobile có thiết kế riêng. Kiểm thêm bàn phím ảo, safe area và tay cầm trên máy thật. |
| [Trong ván](evidence/views/hot.png) | Hai strip đối diện, ô 46,25 px tại rộng 390, đồng hồ active nổi rõ. Tọa độ nhỏ, chuỗi Black lặp ở tên và mô tả. Công cụ tô màu ở ngay dưới bàn trước action ván. | Giữ Zen, đồng hồ, tọa độ và bàn sage. Thử gói tùy chọn màu khi đang ở Move, không ẩn chế độ vẽ hiện hành. |
| [Phong cấp](evidence/views/modal.png) | Focus rõ, 4 lựa chọn cùng Cancel. Escape trả focus. Shift override đã chạy. | Bảo vệ native dialog, không đổi thành menu hover. |
| [Ply 7](evidence/views/claim7.png) | Nước được đánh số theo ply như danh sách nút riêng, khoảng cách số và nút kế bên hẹp. Thiếu claim dự định. | Sửa F01 trước. Thử cặp Trắng/Đen theo số lượt, giữ ply ID, thứ tự đọc và trở lại live. |
| [Review](evidence/views/vi.png) → [Train](evidence/views/trainer-390.png) | Có PV, độ sâu, nút lưu bài nhưng Exact và None chen vào tiếng Việt. Màn Train đầu tiên lặp ba thông báo trống. | R08 tách best/played, R07 hướng dẫn tạo bài. |
| [Study](evidence/views/study-320.png) | Title, Variant, FEN và PGN cùng hiện. Dễ tiếp cận với người biết notation, nhiều lựa chọn cho người mới. | Thử phân nhánh bắt đầu mới hoặc nhập. Giữ validation và ghi chú unrated. |

## Bảy quyết định thiết kế

1. Chơi → kết thúc → Review đã liền mạch ở offline. Chuyển từ học sang tự tạo bài và từ lỗi lưu sang phục hồi còn rời rạc. Online ghi rõ unavailable.
2. Rook kết hợp hình mã, màu cam đất, nền giấy và avatar hình học tạo nhận diện riêng. Phần form và bảng chi tiết khá giống công cụ quản trị. Không thể suy ra tác giả hoặc AI từ hình thức.
3. Trong ván Zen giúp tập trung. Ưu tiên đường về live và trạng thái chưa lưu kể cả khi ẩn chrome.
4. Âm thanh theo thao tác, tùy chọn rung, highlight và premove cho phản hồi chức năng. Chưa đo mức hứng thú hoặc phân tâm, chưa xác nhận rung vật lý hay toàn bộ transition khi reduced-motion.
5. [Layout EN](evidence/layoutEN.log) và [preferences](evidence/prefs.log) kiểm touch, pen, zoom 200%, focus, flip, light/dark và lưu cài đặt. Tỷ lệ tối thiểu mẫu light/sage là 5,29 cho text và 3,29 cho nontext. Chưa kiểm mọi hover, disabled, screen reader hay chứng nhận WCAG.
6. Thiết kế lại trạng thái xung đột và quyền claim. Tách thông tin đọc nhanh của Review khỏi thông số chuyên sâu.
7. Giữ board reducer, promotion, Zen, nhãn AI và unrated, truy cập không đăng nhập.

Tiếp tục Precision Minimalism với token hiện có ở assets/opponents.css:1–20. Dùng cam cho hành động chính và focus, đỏ cho mất dữ liệu hoặc thời gian, thêm chữ hoặc biểu tượng ngoài màu. System UI cho văn bản, chữ số đồng độ rộng cho clock. Đề xuất nhịp 4/8/12/16/24 px, mục tiêu chạm 44 px cho nút, ngoại lệ ô bàn nhỏ có phương án keyboard và chọn nước. Chuyển động ngắn theo nước đã xác nhận, reduced-motion dùng highlight tĩnh. Đánh giá bằng tỷ lệ hoàn thành claim, phục hồi đúng nhánh và thời gian tạo thẻ đầu tiên.
