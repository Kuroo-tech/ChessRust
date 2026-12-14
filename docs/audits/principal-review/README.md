# ChessRust · Principal review · 14/12/2026

Bản đánh giá độc lập tại 9cdfe74. **Cải tiến có chọn lọc, chưa stable.** Xem [kết luận](15-final-verdict.md), [8 phát hiện](findings.json), [coverage theo đường dẫn](coverage.json), [phiếu triển khai](14-master-roadmap.md).

- [00 · Tóm tắt](00-executive-summary.md)
- [01 · Kiểm kê, phương pháp và giới hạn](01-repository-inventory.md)
- [02 · Kiến trúc hiện tại](02-architecture-audit.md)
- [03 · Rust](03-rust-engineering-audit.md)
- [04 · Frontend](04-frontend-engineering-audit.md)
- [05 · Trải nghiệm và thiết kế](05-ui-ux-product-design-audit.md)
- [06 · Luật cờ](06-chess-correctness-audit.md)
- [07 · Hiệu năng](07-performance-audit.md)
- [08 · Bảo mật và phục hồi](08-security-reliability-audit.md)
- [09 · Nền tảng](09-cross-platform-audit.md)
- [10 · Mã nguồn mở](10-open-source-sustainability.md)
- [11 · Đơn giản hóa](11-technical-debt-simplification.md)
- [12 · Điểm chất lượng](12-quality-scorecard.md)
- [13 · Kiến trúc đích](13-target-architecture.md)
- [14 · Roadmap](14-master-roadmap.md)
- [15 · Phán quyết](15-final-verdict.md)

## Đọc bằng chứng

[Tiến độ](evidence/progress.md) · [Môi trường](evidence/baseline.log) · [45 lượt chạy](evidence/runs.ndjson) · [Bộ kiểm tra cuối](evidence/verify.log). Mỗi tag tương ứng một tệp .log trong evidence. Exit 0 của probe phát hiện lỗi nghĩa là tái hiện xong. Dữ liệu chẩn đoán có thể bằng tiếng Anh. Đường dẫn trong findings tính từ gốc repository, riêng evidence tính từ thư mục evidence của audit. Sơ đồ Mermaid ở 02 và 13. Ảnh Chromium trong evidence/views. Dùng SHA256SUMS để kiểm tra gói.

Không sửa mã nguồn, lock, cấu hình, task hay receipt cũ. Các file Python trong evidence là công cụ tái lập audit. Chạy probe trên profile tạm, không trỏ vào dữ liệu đang dùng. Không dùng báo cáo này để chứng nhận triển khai hay thay gate chính thức.
