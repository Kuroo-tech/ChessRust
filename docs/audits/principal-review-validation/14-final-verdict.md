# 14 · Trả lời cuối cùng

1. **Audit trước đáng tin đến đâu?** Có giá trị ở các ca cụ thể và định hướng. Hash khớp, nhiều ca tái lập. Không dùng 88 excerpt hoặc 70/93 để tuyên bố kiểm hết sản phẩm.
2. **Xác nhận** F01, F02, F04, F07 và F08. F03, F05, F06 chỉ đúng một phần.
3. **Bác bỏ hoặc hạ mức** — F05 sai khi nghi số 526, vẫn P2 cho graph. F03 không chứng minh ACK giả, P2 xuống P3. F02 P1 xuống P2 do bản thắng còn nguyên và có điều kiện thiếu locks. F06 P2 xuống P3 vì chưa quan sát backlog làm sai deadline. Không finding nào biến mất do đổi source.
4. **Bỏ sót** — N01 lý do claim bất khả thi qua DTO local. N02 đường gameplay bị chặn khi kho từ chối quyền. N03 lý do tự hòa không đến người chơi.
5. **Ba ưu tiên có chung root cause?** Có cùng rủi ro khi UI diễn giải quyền, nhưng cơ chế khác nhau. F01 thiếu intent, F02 giữ precondition lỗi thời, F03 dùng tín hiệu kho khác. Một global store không giải quyết cả ba.
6. **Đổi ở đâu?** Biên core–UI, ACK và phục hồi trong Arena, kiểm replay bản ghi, cấu hình test và graph phát hành.
7. **Giữ gì?** ChessGame, typed castle, reducer, WASM worker, immutable final, CAS, transaction, lock và một Elo. Tránh viết lại đường đã có đối chứng.
8. **Roadmap** — V01, V02, V03, V10, V04, V06, V05, V07, V09 và V08 theo [phân loại](12-final-implementation-roadmap.md).
9. **Đầu tiên** — V01, tái hiện ply 7 trước khi sửa. V02 là đầu chuỗi dữ liệu.
10. **Điều kiện triển khai** — Phê duyệt rõ scope, xác định task chủ quản, kiểm diff và prerequisite, thống nhất thay đổi API nếu cần, lưu baseline và test âm. Chưa có phê duyệt cho implementation.
11. **Stable** — Toàn bộ [gate](13-release-gates.md), gồm thiết bị thật, online được phép, khả năng phục hồi, an toàn, CI và Task 30.
12. **Bền vững hơn không?** Có cơ sở kỳ vọng vì bớt nguồn diễn giải song song, giữ giao dịch hiện có và hoãn thay đổi lớn. Chỉ xác nhận lợi ích sau regression, thử người dùng và đo artifact.

**VALIDATION COMPLETE — AWAITING IMPLEMENTATION APPROVAL**
