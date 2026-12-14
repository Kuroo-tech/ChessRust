# Kết quả theo roadmap

| Task | Finding | Thay đổi và giới hạn |
|---|---|---|
| V01 | F01, N03 | Chọn SAN riêng, xác nhận theo context, không tăng ply. Liệt kê đầy đủ lý do kết thúc. Chưa có ảnh mọi lý do hiếm. |
| V02 | F03 | Gỡ marker Analysis, phân biệt phản hồi đọc/ghi, khóa ACK theo phiên và thứ tự. Không có bằng chứng ACK game giả ở baseline. |
| V03 | F02 | So sánh bản lưu và nháp, export ID mới, xác nhận rồi đối chiếu lại. Giữ CAS. Cần kiểm đa tiến trình native. |
| V04 | N01 | Replay claim hiện tại và dự định, chặn nhập bất khả thi, giữ backup và ID của bản cũ. Chưa kiểm hết lịch sử có tham chiếu phụ thuộc. |
| V05 | F04 | Hai locale ở zoom 200% và cài PWA. Chưa chạy Linux Chromium. |
| V06 | F05 | Metadata, graph theo target, đối chiếu tên, phiên bản, nguồn, hash PNG và quyền. Chưa có artifact phân phối để so. |
| V07 | F06 | 180 đợt PostgreSQL thật, 5.820 ván. Lỗi dai dẳng mới đo bằng mô hình. Không đổi scheduler. |
| V08 | F07 | Link Library khi catalog rỗng, không dùng riêng số thẻ đến hạn. Không sinh thẻ hoặc đánh giá FSRS. |
| V09 | F08 | Hai dòng điểm theo góc nhìn, dịch enum bound, mate và bất định, bỏ trường trống. Chưa chụp đủ mọi enum ở cả hai ngôn ngữ. |
| V10 | N02 | Chơi tạm AI và hotseat khi từ chối quyền, banner và xuất ván. Không ghi bù khi quyền trở lại. Chưa xác minh trên thiết bị Android. |

[Quyết định kiến trúc](architecture-decisions.md) và [các giới hạn phát hành](release-readiness.md) giải thích phạm vi. Không thay luật online hoặc tạo giao diện thi đấu online mới.
