# 08 · Thiết kế tương tác có thể nghiệm thu

Đã xem lại 33 ảnh gốc ở dạng [bảng 1](evidence/sheet0.png), [bảng 2](evidence/sheet12.png), [bảng 3](evidence/sheet24.png), kiểm ảnh chi tiết và chạy lại bản build. Tập ảnh gồm 14 landing, 12 Library/Train/Study và 7 tình huống. Bảng thu nhỏ không dùng để đo contrast. Ảnh mới gồm [Review](evidence/vi.png), [permission](evidence/permission.png), [kết thúc](evidence/standard-five.png).

**Phân loại.** F01/F02/N02 là hành động không thể hoàn tất. F03 là tín hiệu nghiệp vụ. F08/N03 là ngôn ngữ thiếu nghĩa. F07 là yếu điểm khám phá, chưa có tỷ lệ bỏ cuộc. F04 là test, không phải bằng chứng lỗi accessibility. Nhận xét về avatar lặp, nền giấy, khoảng cách và cảm giác “AI” là sở thích hoặc giả thuyết. Không có bằng chứng buộc thay branding hay redesign. Chưa đánh giá đầy đủ screen reader, thiết bị thật, rung hoặc độ mệt thị giác.

| Hiện tại → mục tiêu | Trạng thái chi tiết | Cách kiểm |
|---|---|---|
| Chọn nước là đi ngay → action claim riêng | Dialog radio “Thế hiện tại” hoặc “Sau nước dự định”. Chọn SAN, hiển thị kết quả kiểm tra, xác nhận “Đòi hòa với Ng8”. Đồng hồ vẫn thấy. Claim sai báo lý do và cho chọn lại. Stale đóng và đọc thông báo. | Tab theo thứ tự, Enter trên select không submit, Escape trả focus. Chạm một lần chỉ chọn. Không ẩn nút Hủy khi bàn phím ảo mở. |
| Retry lặp → so bản | Hai dòng “Bản trên thiết bị” và “Bản chưa lưu” kèm số ply, nước cuối, bên đi. Ưu tiên Xuất bản nháp, sau đó Mở bản đã lưu. Chỉ bỏ thay đổi sau xác nhận riêng. | Không dùng màu làm dấu duy nhất. Escape giữ nháp và hiện lối mở lại. Cập nhật khi bản đích đổi. |
| Committed → xác nhận theo ván | “Đang lưu”, “Đã lưu trên thiết bị”, “Chưa lưu” và hành động phù hợp. Khi chỉ có RAM, cảnh báo “Chỉ trong phiên này. Đóng cửa sổ sẽ mất ván chưa xuất.” | Giữ trạng thái trong Zen và khi quay lại. Không đọc aria-live mỗi tick. Không báo đã lưu sau tải file. |
| Lỗi version chung → báo phiên bản | Chỉ dẫn mở bằng bản tương thích, không thử ghi tiếp. Permission cho thử lại hoặc chơi tạm. Quota cho xuất và thử lại sau giải phóng chỗ. | Lỗi không bị che bởi toast thành công, focus vào hành động an toàn, không kích hoạt xóa. |
| Hòa chung → nguyên nhân | “Hòa do lặp thế năm lần”, “Hòa theo luật 75 nước”, “Chưa phân xử khi hết giờ”. Giữ nhãn unrated, trạng thái lưu và link Review theo khả năng đọc record. | Thử mate, pat, dead, aborted, uncertain và claim. Không diễn giải uncertain là hòa. |
| Train trống → tìm bài | “Lưu bài tập từ một nước đủ điều kiện trong Phân tích ván.” Một link Library. Nếu có thẻ tương lai, giữ lịch và Review ahead. | Không grade tự động. Đóng Library trở về đúng vị trí. |
| Exact và None → hai dòng có nhãn | “Tốt nhất” và “Đã đi”, chú thích bên, dấu, điểm, cận và mate nếu có. Không biến unknown thành 0. | So cùng checkpoint EN/VI. Không phụ thuộc xanh/vàng để nhận diện. |

Ma trận nhận cho từng thay đổi UI gồm 320×640, 390×844, 768×1024, 844×390 và 1440×900, hai theme, hai ngôn ngữ, zoom 200%, reduced motion và focus hữu hình. Không scroll ngang tài liệu, không che nút cuối sau bottom bar. Mục tiêu chạm 44 px cho action, ngoại lệ ô cờ có keyboard và select. Giữ bàn, hai strip, Zen, promotion, nút quay lại, màu thương hiệu và font hệ thống. Kiểm bằng browser thật, cây AX, ảnh và thử trình đọc màn hình trước beta.
