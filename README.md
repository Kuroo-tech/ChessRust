# ChessRust — Unified Chess Universe

Bộ đặc tả chuẩn của ChessRust, khởi tạo từ thư mục sạch. Đây là tài liệu thiết kế và triển khai, không phải mã nguồn, bản cài hay dịch vụ đang hoạt động. Tất cả 30 task bắt đầu ở trạng thái Planned.

**Rust-first, offline-first, online thật:** một codebase logic Rust, dùng chung lõi luật, engine và Elo cho Web/PWA, Windows x86_64, Linux x86_64, Android arm64-v8a (x86_64 emulator để kiểm thử); không Apple. Leptos CSR/WASM, Tauri v2, redb native, IndexedDB Web, Axum/Tokio + SQLx/PostgreSQL server. PostgreSQL, WebView, OS, TLS transport và glue nền tảng là các ranh giới hạ tầng được kiểm toán; không tuyên bố toàn bộ stack 100% Rust. Không có C/C++ engine, JS gameplay, remote Review hay backend nghiệp vụ ngoài Rust.

**Một Elo chính thức duy nhất:** AI Ranked, Online Ranked, Friend Ranked kể cả cờ thư tín qua server, Standard, Chess960 và mọi thể thức rated dùng chung một rating tài khoản, khởi điểm 1200. Elo cổ điển, không phải FIDE. Không chia pool. Chơi AI offline/hotseat đầy đủ, không cần đăng nhập; điểm đồng bộ chỉ đọc. File/link/P2P casual không thay đổi Elo. Bot ranked do server chạy cùng engine Rust; server quyết định clock, kết quả, ledger, transaction và signed receipt. Hiệu chuẩn bot cần bằng chứng, không tự khai Elo hoặc giả người thật.

**Thế giới cờ hoàn chỉnh:** bot có hồ sơ cố định, corpus AI-vs-AI thực từ engine, điều hướng lịch sử A/B/C, 90/10 tìm bot, hai avatar/clock, xoay bàn, vẽ và premove, Study/Opening Explorer, Review/Accuracy/Great/Brilliant, FSRS, Library, backup, PWA và native package. Tối ưu search, NNUE, SIMD/threads, WDL nâng cao, WebRTC và các tính năng Qualified/Optional chỉ bật với bằng chứng và fallback. Signed correspondence offline là Core trong sản phẩm hoàn chỉnh; không bắt buộc server cho sử dụng offline.

## Bắt đầu với Codex

1. Giải nén toàn bộ ZIP vào thư mục dự án trống. Đọc `AGENTS.md`, `docs.md`, `TASKS/tasks_manifest.json`, `TASKS/tasks_1.md` và các contract/schema được chỉ định. Không nhập mã nguồn hay database có sẵn.
2. Chỉ thực hiện Task 1; kiểm tra dependency/license/purity, spike runtime và feasibility. Lưu evidence thực và blocker theo schema; không tự chuyển task.
3. Sau đó theo DAG và milestone trong `TASKS/tasks_roadmap.md`. Task 1–21 rồi 27 và 29 có thể tạo **offline development preview** mà không cần online. Không quảng bá preview là sản phẩm đầy đủ; signed correspondence và các chức năng online chưa nghiệm thu phải được ghi rõ là chưa có. Task 22–26, 28 và 30 hoàn tất online và nghiệm thu tích hợp. Full release cần đủ Core, hạ tầng được phép, và chủ dự án phê duyệt.
4. `spec_id: chessrust` là định danh bộ đặc tả; hash nội dung dùng xác minh thay đổi. Các `schema_version`, `protocol_version`, tên `.v1.schema.json` và phiên bản thuật toán là version kỹ thuật độc lập, không phải tên phiên bản ChessRust.

**Prompt mở đầu (sao chép vào Codex):**

> Read AGENTS.md, docs.md, TASKS/tasks_manifest.json, TASKS/tasks_1.md and every contract/schema explicitly listed for Task 1. Initialize ChessRust in this clean greenfield workspace. Execute Task 1 only; verify actual native/WASM/browser feasibility, dependency and Rust purity boundaries, scoped environment blockers, and the task evidence contract. Run real commands, record reproducible evidence and honest NOT RUN outcomes, and stop after reporting Task 1 status and the next eligible task. Preserve one server-authoritative Elo, accountless offline play, all specified targets except Apple, and no unapproved deployment, signing, spending or publication.
