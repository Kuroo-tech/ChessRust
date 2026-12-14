# 12 · Bảng điểm độc lập

**70/93 điểm đã đánh giá. Tổng trên 100 là Not Verified.** Bảy điểm đa nền tảng còn mở, không quy đổi thành 0 hay nhân tỷ lệ. Đây là nhận định kỹ thuật theo trọng số người yêu cầu, không phải ước lượng xác suất hay gate stable. Điểm dựa trên mức đáp ứng đã thấy, trừ khi có hạn chế cụ thể. Confidence là độ chắc của đánh giá trong phạm vi.

| Hạng mục | Điểm / trọng số | Tin cậy | Cơ sở, lý do trừ và cách nâng |
|---|---:|---|---|
| Rust | 10/12 | cao | Host và WASM Clippy qua, typed error và lifetime callback rõ. Clone checkpoint trong render và sở hữu queue còn phức tạp. Đo fixture dài và cô lập state lưu. |
| Kiến trúc | 9/12 | cao | graph.log, db23 cho thấy phân quyền tốt. F02–03 lộ hai nguồn trạng thái và ranh giới commit. Sửa flow và chứng minh qua reload. |
| Frontend | 8/10 | khá | gestures, board và nav qua. Input claim chưa đủ, trạng thái lỗi thiếu lối ra. Cần parity UI/core và recovery. |
| UI/UX | 10/15 | khá | 33 ảnh và hành trình thật, Zen và focus tốt. F01, F02, F07, F08. Kiểm lại bằng người chơi mới, screen reader và máy thật. |
| Luật cờ | 10/12 | cao trong fixture | test và db23 qua hai variant, fallback thận trọng. Quyền claim chưa đến được người chơi, thế hiếm chưa exhaustive. Thêm fixture xuyên UI và replay. |
| Hiệu năng | 8/10 | vừa | pwa2 và bundle đạt ngưỡng mẫu. UI gần trần riêng, F06 chưa có tải dài. Đo memory và deadline thật. |
| Security và reliability | 7/10 | vừa | db22, db23 và rollback tốt. F02–03, F05. Cần ma trận reachability đầy đủ, recovery và staging. |
| Đa nền tảng | Not Verified / 7 | thấp | PWA Windows thực, shelltest 0 test. Cần native Windows/Linux và Android thật. |
| QA | 4/6 | cao | 90 test workspace và nhiều suite độc lập. F04, artifact không còn đủ và thiếu test claim UI. Đóng bằng gate tái lập. |
| Bảo trì và mã mở | 4/6 | vừa | Có ADR, CI, license và template. F05, probe lịch sử và setup phụ thuộc máy. Đối chiếu notices tự động và thử checkout sạch. |

Không cộng điểm vì có nhiều tệp evidence. Cùng một lỗi có thể ảnh hưởng hai tiêu chí khác nhau, ví dụ quyền theo luật và khả năng khám phá thao tác. Ưu tiên sửa theo nguy cơ, không theo số điểm có thể lấy lại.
