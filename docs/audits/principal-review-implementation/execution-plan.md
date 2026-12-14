# Phạm vi và thứ tự

Bắt đầu ở `feature/ux-10-qualification`, trùng baseline, không có thay đổi tracked. Giữ nguyên hai thư mục audit, `src-tauri/gen` và `src-tauri/permissions` có sẵn. Đối chiếu SHA-256 của 120 mục audit và 106 mục validation. [Sổ đầu vào](evidence/prerequisites.json) giữ danh tính gốc của evidence cũ. Các phạm vi có thay đổi phải kiểm lại. Không dùng điểm hiệu năng hoặc kết quả cũ làm kết quả của bản này.

1. Dựng Trunk, chạy workspace và ghi fixture gốc. [play.log](evidence/play.log) tái hiện thiếu quyền ở ply 7, retry không thoát xung đột và marker vẫn báo committed khi giao dịch game lỗi. [red.log](evidence/red.log) ghi test DTO thất bại trước sửa.
2. V01 mở truy vấn luật để V04 dùng ngay khi còn lịch sử replay. Xử lý cặp này liền nhau để khóa hành vi chung. V02 tách tín hiệu lưu, V03 thêm phục hồi, V10 dùng lại bản sao riêng. V05 xác định locale trước khi chốt kiểm thử V08 và V09.
3. V06 kiểm graph độc lập với shell build. V07 cần PostgreSQL dùng một lần và actor Task 23. Chạy riêng với dữ liệu tổng hợp. Chốt gate theo [§13](../principal-review-validation/13-release-gates.md).
4. Kiểm lại diff, đồ thị, Rust, browser, WSS, WebView và các trường hợp âm. Việc phát hành theo target còn phụ thuộc các điều kiện trong [platform-qualification.md](platform-qualification.md).
