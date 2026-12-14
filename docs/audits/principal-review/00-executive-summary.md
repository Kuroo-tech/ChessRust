# 00 · Quyết định đầu tư

**Giữ lõi Rust và kiến trúc hiện tại. Cải tiến có chọn lọc. Chưa phát hành stable.** Bản offline đã chơi được cả hai biến thể, khôi phục ván, phân tích và luyện tập thực. Backend đã ghi Elo và ký receipt trên PostgreSQL cô lập. UI phân phối vẫn là offline preview. Một người mới chưa thể đi từ giao diện đến trận xếp hạng công khai.

Ưu tiên tiếp theo là bảo toàn quyền đòi hòa và bản nháp khi xung đột. Ca đặc biệt đáng chú ý nằm ngay ở ranh giới giữa domain và sản phẩm. Test core đòi hòa thành công ở ply 7. Trên bản web cùng vị trí, nút chỉ xuất hiện sau khi đã chuyển lượt. Đầu tư thêm vào engine sẽ không khắc phục chênh lệch này.

| ID | Mức | Kết luận và bằng chứng chính |
|---|---|---|
| F01 | P1 | Đòi hòa trước nước đi bị thiếu ở giao diện người chơi · [probe.log](evidence/probe.log) |
| F02 | P1 | Thử lại bản lưu cũ không giải quyết xung đột revision · [probe.py](evidence/probe.py) |
| F03 | P2 | Chỉ báo lưu trữ đo kho thử nghiệm · [storage.py](evidence/storage.py) |
| F04 | P2 | Test persistent context phụ thuộc ngôn ngữ máy · [install.log](evidence/install.log) |
| F05 | P2 | Đồ thị kiểm tra phụ thuộc thiếu shell và số liệu notices lệch · [counts.log](evidence/counts.log) |
| F06 | P2 | Timer xử lý tuần tự và nạp lại toàn bộ journal · [db23.log](evidence/db23.log) |
| F07 | P3 | Train trống thiếu đường tạo thẻ đầu tiên · [views/trainer-390.png](evidence/views/trainer-390.png) |
| F08 | P3 | Review tiếng Việt hiện Exact và None · [ảnh chi tiết](evidence/views/vi.png) |

P1 ảnh hưởng kết quả hoặc khả năng tiếp tục chơi. P2 ảnh hưởng độ tin cậy, khả năng xác minh hoặc có nguy cơ vận hành cần đo. P3 gây ma sát. Không có bằng chứng P0 trong các ca đã kiểm. F06 chưa phải sự cố hiệu năng đã đo. Xem [hồ sơ chi tiết](findings.json), [thứ tự sửa](14-master-roadmap.md) và [giới hạn điểm](12-quality-scorecard.md).
