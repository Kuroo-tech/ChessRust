# Kiểm tra tích hợp

Đối chiếu working tree với baseline kể cả test chưa track. Kiểm tra quyền claim qua Rust, Chromium và actor WSS. PGN chỉ ghi kết quả và nước thực. Bản nhập hỏng bị từ chối. Library vẫn cho sao lưu nguyên dữ liệu cũ. Chạy lại tình huống mất ACK, hủy, thiếu dung lượng, mất quyền, kho mới hơn, thay bản thắng khi đang so sánh và bản tạm AI không tự ghi bù.

Hai lỗi phát hiện khi kiểm tra được sửa ở nguồn. Sau abort đồng bộ, lần ghi generation có thể trả TransactionInactiveError. Lỗi này được phân loại Aborted. Hộp xác nhận đồng bộ có thể ngăn tab kia hoàn tất ghi nên dùng dialog HTML và đọc lại khi xác nhận.

WSS đã bác claim tại chỗ và chấp nhận f6g8 dự định ở ply 7. Bản ghi vẫn 7 ply. Kiểm cả lock, lost ACK, WSS Chess960, Elo, restart, retry và rollback. Phần browser không biến marker thành bằng chứng storage. Không thay lịch FSRS, engine hoặc điểm chính thức.

Các giới hạn gồm kiểm tra ACK cũ khi thay phiên bằng fault injection, trạng thái Uncertain trên UI, file xuất vượt giới hạn đơn, lỗi cấp quyền ở WebView native, nhiều tiến trình redb, crash vật lý và screen reader. Không có tỷ lệ bao phủ suy diễn từ số file được băm.

## Kết quả cuối trên Windows

- [12 lệnh](evidence/lastgates.log) đều exit 0, gồm spec, định dạng, workspace, Clippy và WASM. [Workspace](evidence/lastg6.log) có 91 test qua. [Native store](evidence/lastg7.log) có 7 test qua trong lượt riêng. Kịch bản tải PostgreSQL được gọi riêng vì mặc định ignored.
- [Trunk](evidence/verifiedbuild.log), [purity](evidence/purity5.log), [Arena](evidence/arena7.log), [Task 18](evidence/full18b.log), [board](evidence/vboard.log), [study](evidence/vstudy.log), [review](evidence/review5.log), [layout](evidence/vlayout.log), [PWA](evidence/vinstall.log) đều chạy thành công. Task 18 có cờ rơi sau 60,12 giây thực. Đã chạy lại sau khi hoàn thiện liên kết tài liệu. Chưa chạy lại trọn bộ các script lịch sử Task 1 và 9.
- [Tauri debug](evidence/vshell.log) dùng ID riêng, cửa sổ ẩn và CDP loopback. WebView2 158.0.4370.61 mở lại cùng ID và e4 sau restart với profile sạch, không có ván trong IndexedDB. Phải chỉ định frontendDist của bản dựng thử. Check và Clippy qua, cargo test --lib của shell có 0 test.
- [Đồ thị](evidence/security2.log) và [3 ca kiểm thử](evidence/neg.log) qua theo chính sách hiện tại. Metadata mặc định có 257 và 422 gói ngoài, trùng 153, hợp 526, đều khai báo giấy phép. Chưa thẩm định pháp lý bản phân phối. cargo audit thô trả lỗi. RUSTSEC-2026-0620 hiện diện qua curve25519-dalek 4.1.3, ngoại lệ hiện tại áp dụng vì cấu hình bị ảnh hưởng cần nightly, máy dùng stable 1.100.1. Hai cảnh báo lỗ hổng libsqlite3-sys và rsa nằm ngoài đồ thị production đã xét. Còn cảnh báo ngừng bảo trì paste và chrono.
- [WSS](evidence/wss.log) và [deadline](evidence/load2.log) dùng cơ sở dữ liệu tạm. Không có chứng nhận staging. Đã đối chiếu hash đầu vào và rà các đường thực thi trong [coverage](source-review-coverage.json). Chưa có review độc lập của người thứ hai hoặc kiểm thủ công từng dòng của toàn kho.

Xem [lệnh](evidence/commands.md), [exit đã thu](evidence/exit-codes.json), [artifact](evidence/artifacts.json) và [thay đổi](evidence/changes.json). Log baseline và ca đỏ dùng làm đối chứng, không tính vào số test qua.
