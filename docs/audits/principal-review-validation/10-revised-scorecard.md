# 10 · Đánh giá lại scorecard

**Không chứng nhận lại 70/93 như điểm chất lượng tổng hợp.** Phép cộng cũ đúng, tiêu chí quy đổi lỗi thành số điểm chưa có rubric lặp lại. Cùng lỗi đã ảnh hưởng nhiều dòng, phần chưa chạy khác nhau giữa các hệ. Thay cột quyết định bằng kết luận theo chứng cứ. Không cộng hoặc trừ điểm tùy ý.

| Tiêu chí | Cũ | Kết quả áp dụng tại HEAD | Độ chắc |
|---|---:|---|---|
| Rust | 10/12 | Giữ nhận định nền tảng tốt, thiếu validation lý do DTO N01 | Cao ở ca thử |
| Kiến trúc | 9/12 | Hướng dependency hợp lý, chỉnh authority ở adapter V02–03 | Khá |
| Frontend | 8/10 | Chưa đạt claim và recovery, không quy lỗi locale cho rendering | Cao |
| UX | 10/15 | Chưa đạt luồng lỗi, nguyên nhân kết thúc, nhãn Review. Sở thích thị giác không tính lỗi | Khá |
| Luật | 10/12 | Core và server qua ca mục tiêu. UI và đọc record chưa đạt | Cao |
| Performance | 8/10 | Bundle cũ đúng hash, tải dài Not Verified | Vừa |
| Security/reliability | 7/10 | CAS và ACK qua ca thử. Quyền lưu, graph native và staging còn mở | Vừa |
| Đa nền tảng | NV/7 | Not Verified, xem 09 | Thấp |
| QA | 4/6 | Suite phát hiện lỗi thật, test persistent chưa độc lập OS | Cao |
| Bảo trì | 4/6 | Rút lý do trừ vì 526. Giữ lo ngại fixture và IPC | Khá |

Tổng mới trên 100 là **Not Verified**. Muốn so sánh các đợt, đăng ký trước ma trận theo task, tiêu chí pass/fail, mức điểm cho mỗi phần hoàn thành và cách xử lý NV. Không dùng một lần đo để bù gate đỏ.
