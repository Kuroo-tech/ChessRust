# ChessRust · Kiểm chứng audit và phản biện thiết kế

14/12/2026 · 9cdfe74 · **VALIDATION COMPLETE — AWAITING IMPLEMENTATION APPROVAL**

[Quyết định](14-final-verdict.md) · [Tám finding cũ và ba phát hiện mới](findings-validated.json) · [Coverage đối chiếu](coverage-validated.json) · [Mười phiếu triển khai](12-final-implementation-roadmap.md)

- [00 · Tóm tắt](00-validation-summary.md)
- [01 · Phạm vi](01-original-audit-coverage.md)
- [02 · Kiểm chứng từng finding](02-findings-validation.md)
- [03 · Quyền sở hữu trạng thái](03-state-ownership.md)
- [04 · Luật và thao tác đòi hòa](04-chess-correctness-design.md)
- [05 · Xung đột và phục hồi](05-persistence-conflict-design.md)
- [06 · Xác nhận lưu](06-persistence-contract-design.md)
- [07 · So sánh giải pháp](07-rust-frontend-solution-review.md)
- [08 · Tương tác và tiêu chí hình ảnh](08-ui-ux-solution-design.md)
- [09 · Nền tảng](09-platform-qualification.md)
- [10 · Xét lại điểm số](10-revised-scorecard.md)
- [11 · Quyết định kiến trúc](11-final-architecture-decisions.md)
- [12 · Roadmap](12-final-implementation-roadmap.md)
- [13 · Điều kiện phát hành](13-release-gates.md)
- [14 · Phán quyết](14-final-verdict.md)

## Tái lập và giới hạn

- [Tracker](evidence/tracker.md), [runs](evidence/runs.ndjson), [kiểm cuối](evidence/verify.log). Mỗi dòng runs gồm tag, command, exit và giây. Xem tag.log. Băm gói trong SHA256SUMS. Dùng fixture cục bộ, không nối dữ liệu thật.
- Từ root với Python UTF-8 và bộ thư viện của baseline, truyền đường dẫn scratch làm đối số cho scope.py và measure.py. Đã dùng lại scratch cr-pr-9cdfe74 có nguồn khớp và dist, pwatest/site, host/debug của đợt trước. Runner chạy lệnh tại scratch với Cargo offline, CARGO_TARGET_DIR trỏ host cho build Rust. Đổi đường dẫn tuyệt đối sang vị trí tương ứng. claims.py dùng rustc và rlib tại host/debug/build sau cargo test core. server.py mở rộng fixture task23-server.py trên cluster PostgreSQL tạm. Không lưu credential.
- 16 lượt trong run.py gồm 12 exit 0, hai assertion ngôn ngữ tái hiện lỗi test và hai lỗi harness đã sửa. play đọc nhầm sentinel dạng text, play2 lọc record JSON. claims dùng sai arity closure của import_pgn, claims2 là lần chạy với bản harness hiện tại. Tên VI chỉ locale mặc định quan sát trên máy, EN dùng english.py ép locale. Một exit 0 của probe có thể xác nhận lỗi. Trường lặp trong output rows là giá trị có moves qua nhiều key, không đếm số bản game từ mảng đó.
- [Mẫu số](evidence/scope.log) và [metadata](evidence/measure.log) chạy ngoài runner. Trong coverage, review và indirect_by_suite là đánh dấu kế thừa. validation_paths chỉ lần kiểm này. Không có thay đổi sản phẩm. Dữ liệu test tạm trong scratch được giữ riêng, không xóa dữ liệu đã có.
