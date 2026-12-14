# 01 · Mẫu số, hồ sơ và phạm vi

HEAD 9cdfe7427ab69e0fa77190387144cec4bf983e2f1f73cbf323839627593f23b4, feature/ux-10-qualification. So SHA-256 theo byte của 2.567 tệp tracked và 5 tệp generated chưa tracked. Khớp toàn bộ. Hồ sơ cũ tự nó là thư mục chưa tracked, được kiểm riêng. [Script](evidence/scope.py) duyệt cả 121 tệp, đọc toàn văn tệp text, phân tích JSON, tiêu đề và cảnh báo, kiểm 120 hash trong SHA256SUMS, render đủ 33 ảnh theo ba bảng. Đọc lại các chương, task và log liên quan song song với code. Phân biệt đọc máy với đánh giá ngữ nghĩa, không khẳng định từng dòng log được xem thủ công.

| Lớp loại trừ nhau | Số | Quy ước |
|---|---:|---|
| Production | 89 | 80 Rust kể cả biên connect, 4 SQL lên/xuống, 2 grants, HTML, CSS và service worker |
| Cấu hình/build | 22 | Manifest, script build shell, CI và cấu hình gốc |
| Test, fixture, tooling | 168 | Bao gồm examples, script, Task 1 worker và native/tests.rs chỉ test Unix |
| Docs/spec | 95 | Markdown, contract, schema, license, task và template |
| Generated | 5 | Tệp Tauri có trước |
| Assets | 61 | Gồm manifest tài sản và hình |
| Lịch sử | 2.130 | Evidence cũ của task, tách khỏi chính hồ sơ audit |
| Lock | 2 | Chỉ mục external, không tính crate external thành file sở hữu |
| Vendor, build output | 0 trong baseline | target/dist bỏ qua theo Git, xác minh bundle riêng |

**26/89** tệp production được tracker cũ đánh dấu excerpt. 62 trong 88 excerpt còn lại ở lớp khác. Có 63 tệp production chỉ ghi scan. Excerpt là một đoạn, không phải phần trăm dòng. Chỉ đếm module Rust sản phẩm thực thi nếu bỏ biên connect trống thì còn 79. Cách phân nhóm có chủ ý tính cả rollback SQL. [Danh mục theo tệp](coverage-validated.json) lưu nguyên review cũ và class mới.

| Hệ | Cũ excerpt/tổng | Đường đã kiểm bổ sung và giới hạn |
|---|---:|---|
| Core | 2/23 | game → record → pgn/write và corpus, deadline và DTO tại claims2. Chưa exhaust mọi thế. |
| UI | 9/22 | interaction → opponents → local_game, phục hồi và Train, review. Không gán line coverage từ Playwright. |
| Store | 2/12 | ipc → repository → records, native/web, backup/copy, receipt/transcript. Crash Unix chưa chạy. |
| Server | 5/14 | main → protocol → auth::live → check_member → match_game → match_service → match_rating. WSS và PG thật, chưa test tải WAN. |
| Bot | 3/12 | Đối chiếu đường BotAction, worker và Review qua fixture. Không có Stockfish trong inventory phân phối. Không xác minh lại sức engine. |
| Connect | 1/1 | Chỉ biên compile, không coi server fixture là client công khai. |
| Shell | 1/2 | Tauri gọi IPC, redb được test riêng. Chưa khởi chạy native. |
| Web | 3/3 | CSS, HTML, SW. Đã kiểm hash gói, cold launch trên Chromium. |

Đường login/revocation dùng lại db22 cũ như bằng chứng lịch sử, kiểm mới luồng signup và authenticated command trong server.py. Không đánh đồng chạy lại toàn bộ auth. Không tái sử dụng status task để thỏa §12.4. [Nguồn và gói](evidence/measure.log) được đối chiếu với bản scratch cùng source và manifest PWA. Không đối chiếu bit-for-bit executable server với build lạnh. Không có drift tracked, không chỉnh kết quả cũ.
