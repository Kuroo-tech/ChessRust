# 04 · Frontend

Leptos 0.8.23 CSR, Rust WASM qua Trunk, CSS assets/opponents.css, web-sys và glue generated. index.html:8–14 tách UI size và compat worker. JS service worker xử lý cache. Đổi framework sẽ phải viết lại focus, pointer capture, lifecycle worker, IPC và storage với rủi ro lớn, chưa có đo đạc ủng hộ.

web.rs mount giữ signal cho FEN, variant, trạng thái worker và arena. Hashchange, popstate và history điều phối route và More, listener có cleanup. [Navigation](evidence/nav.log) kiểm focus, Back và viewport. Các section chia một document nên cần phân biệt route đang hiển thị và quyền thao tác. web.rs:50,101,164,194 chặn kết quả và yêu cầu trong ván active. [Arena](evidence/arena2.log) xác minh hotseat không gọi search qua nút phân tích.

Board dùng memo thay vì tái tạo toàn bộ trạng thái cho mỗi pointer. Capture, blur, cancel, touch và keyboard qua [interaction](evidence/gestures.log). Timer 50 ms ở opponents.rs:923 cập nhật now trước kiểm trạng thái tại 319–347. Clock memo ở 1282. Đây là nguồn wakeup cần đo khi idle, không có bằng chứng 64 ô đều render mỗi tick. Nếu giảm tần suất chỉ thay phần trình bày, vẫn dùng deadline monotonic.

UI báo loading và error bằng status, worker unavailable có hotseat. F03 là lỗi ngữ nghĩa trạng thái. F02 thiếu hướng khôi phục. Không dùng lại thông báo probe cho save. Không kết luận memory leak hay layout shift từ ảnh. Cần trace mutations và heap/WASM qua nhiều lần đổi route. CSS quản lý nhiều module trong cùng tệp, chưa có bằng chứng trùng selector gây regression để tách toàn bộ.
