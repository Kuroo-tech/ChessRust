# 07 · So sánh phương án Rust và frontend

Các so sánh dưới đây là dự báo thiết kế. Không có delta WASM sau sửa vì chưa triển khai. Mỗi lựa chọn giữ stack Rust, không thêm dependency hoặc service. Kiểm §11.3 bằng artifact thật vì baseline UI chỉ dư 7.322 B Brotli. Nếu vượt, phải điều tra trước khi nhập. Không nới ngưỡng vì phần worker còn trống.

| ID | Chi phí giữ nguyên | Phương án thay thế và lý do loại | Lựa chọn, ownership, rủi ro và phép thử |
|---|---|---|---|
| V01 | Mất quyền hòa, verdict mơ hồ | Clone game rồi thử mọi move mỗi tick tốn bộ nhớ và tách thời điểm kiểm. Rule viết JS/Rust UI bị drift. | Query typed trong core khi đổi lựa chọn, giữ context cục bộ, apply xác minh lại. Thêm surface Rust hẹp cần review. Test deadline và hai variant. |
| V02 | Marker làm hiểu sai | Store toàn cục mới trùng nguồn trạng thái. Poll readback mỗi move tốn IPC và vẫn có race. | Dựa commit hiện có, token và thứ tự O(1), test ACK cũ. Thay #storage consumer trước, không đòi migration. |
| V03 | Retry livelock thủ công | Last-write-wins phá CAS. Tự merge hai nước đối nghịch sai luật. Event sourcing lại toàn bộ làm tăng chi phí. | Đọc lại giới hạn, xuất bản tách riêng theo yêu cầu. Bộ nhớ theo nháp khi export. Test round-trip và CAS trên W/N. |
| V04 | Nhận dữ liệu có reason vô lý | Đòi witness mới cho mọi record v1 làm vỡ compatibility. Chỉ kiểm current sẽ loại nhầm claim ply 7. | Kiểm tồn tại bằng predicate sẵn có, short circuit. Đo batch import và bảo vệ record cũ. Không chứng minh ý định lịch sử. |
| V05 | Gate đổi theo locale máy | Dùng selector CSS duy nhất sẽ bỏ kiểm accessible name. | Cấu hình context và oracle ngôn ngữ tách biệt. Chỉ tốn thời gian test, không đổi production. |
| V06 | Không chứng minh ngoại lệ trên native | Đếm lock để kết luận shipped sai mẫu số. Nâng dependency hàng loạt tăng rủi ro. | Metadata và graph target có version, thêm test âm. Không tăng runtime. Chưa chấm Linux/Android nếu thiếu SDK. |
| V07 | Không biết trần tải | Shard actor hay cache journal ngay sẽ tăng state, replay risk và chi phí RAM. | Benchmark cô lập trước. Không đổi kiến trúc nếu chưa vượt mục tiêu đã đăng ký. |
| V08 | Người mới phải đoán | Thẻ mẫu tự sinh làm thay đổi lịch học. | CTA theo catalog, không đọc DB thêm, không đổi event log. Test loading, empty và exhausted. |
| V09 | Lộ Debug | Replace chuỗi sau format dễ sai dấu và mất thông tin. | Match enum exhaustive, nhãn ngắn EN/VI, không clone report. So golden cả POV. |
| V10 | Chặn cả hotseat khi thiếu quyền | Chọn Memory mới theo từng request sẽ mất trạng thái. Tự lưu khi quyền trở lại gây conflict. | Duy trì một LocalGame tạm, chỉ xuất khi yêu cầu, tách kiểu session khỏi writer. Kiểm RAM và đường thoát trên WebView. |

Phạm vi thay đổi nhỏ nhất có giá trị là một đường dọc cho mỗi lỗi. Thiết kế không chuyển thẩm quyền luật cho UI, không làm abstract trait mới cho hai adapter đang dùng chung Backend. Tách việc rút quyền IPC legacy thành quyết định sau khi đã kiểm hết consumer, không gắn nó với sửa nhãn. Các phương án cần thay API công khai, schema hoặc hợp đồng phải qua quyết định riêng trước khi code.
