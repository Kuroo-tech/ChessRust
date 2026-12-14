# 00 · Phán quyết kiểm chứng tại 9cdfe74

**Giữ kiến trúc, sửa theo đường thực thi, chưa stable.** Trong tám finding cũ, năm được xác nhận, ba chỉ đúng một phần. Không có thay đổi HEAD giải thích sự khác biệt. Với F05, chính phép so sánh cũ đã dùng sai tập dữ liệu. Với F03, cần tách nhãn Analysis khỏi ACK ván. Với F06, dữ liệu hiện tại chưa đủ để đổi scheduler.

| Quyết định | Căn cứ quyết định |
|---|---|
| Làm V01 trước | Cả hai biến thể không cho người chơi claim trước nước đi. Server cho phép, ACK giữ 7 ply. |
| Dùng lại CAS, sửa phục hồi | 4/4 lần đua chỉ một bản thắng. Sau khi tab thắng đóng, retry bản cũ vẫn lỗi. |
| Tách tình trạng kho và lần ghi | Phiên bản không tương thích và từ chối quyền cùng hiện Unsaved. Chỉ trường hợp sau phù hợp đề nghị chơi tạm. |
| Kiểm tra lý do claim trên DTO | Harness Rust đổi duy nhất lý do thành 50 nước trên lịch sử 7 ply vẫn được chấp nhận. Không có bằng chứng làm thay đổi Elo. |
| Bảo vệ đường phát hành | 526 phiên bản trong metadata là đúng. Phân loại theo profile native và kiểm locale vẫn cần sửa. |

Phát hiện bổ sung N01 về DTO, N02 về chơi khi kho bị từ chối và N03 về lý do kết thúc. Ưu tiên dựa vào ảnh hưởng và cơ hội phục hồi. Không dùng tổng điểm để mở gate. Kiểm tra mới gồm 47 test core, 7 test native store, Chromium, PWA, server debug và PostgreSQL cô lập. Đây là validation có chọn lọc. Không tuyên bố build sạch lại mọi target.
