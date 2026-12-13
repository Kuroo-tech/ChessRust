# Supplementary implementation roadmap

Keep the [canonical DAG](../../TASKS/tasks_roadmap.md) intact. For each row verify the linked task’s canonical prerequisites and the UX dependencies here. A failed mandatory check blocks successors. Record each scoped result separately. Native package gates stay with Task 29. Online design may proceed independently while live integration waits.

| Task | UX dependencies | Affected paths in addition to task notes |
| --- | --- | --- |
| [UX-01 · Brand identity and production assets](UX-01.md) | None | index.html, README.md, assets/branding, scripts/package-pwa.py, web.rs |
| [UX-02 · Unified design system](UX-02.md) | 01 | assets/opponents.css, settings.rs |
| [UX-03 · Shell and navigation](UX-03.md) | 02 | web.rs, library.rs, opponents.rs, assets/opponents.css |
| [UX-04 · Board input and motion](UX-04.md) | 02, 03 | interaction.rs, board.rs |
| [UX-05 · Gameplay and opponents](UX-05.md) | 03, 04 | opponents.rs, local_game.rs |
| [UX-06 · Review and move intelligence](UX-06.md) | 03, 04 | local_review.rs, worker_client.rs |
| [UX-07 · Study and variations](UX-07.md) | 04, 06 | study_workspace.rs, explorer.rs |
| [UX-08 · Library, Trainer and statistics](UX-08.md) | 03, 06, 07 | library.rs, trainer.rs |
| [UX-09 · Online and one Elo](UX-09.md) | 03, 05 for live | web.rs, chess-connect, chess-server |
| [UX-10 · Qualification and regression](UX-10.md) | 01–08, 09 for live | scripts, pwa, src-tauri, .github/workflows |

## PHẦN IV  /  10

Thứ tự triển khai và quy trình Codex

10 task UX là backlog bổ sung có dependency riêng, không thay 30 task/120 nhóm nghiệm thu đã đóng băng.

| Nhóm | Luồng thực thi và điều kiện |
| --- | --- |
| Nền tảng / P0 | UX-01 → UX-02 → UX-03 → UX-04. Giữ baseline và task receipts cũ; thay đổi nhỏ, có rollback. Không chạy đồng thời trên cùng CSS/board. |
| Offline / P1 | UX-05 sau UX-03/04; UX-06 sau UX-03/04; UX-07 sau 06; UX-08 sau 06/07. Có thể chuẩn bị design song song, nhưng merge theo dependency và gate. |
| Online / P2 | UX-09 design-only nếu Task 24-C chưa pass. 24 → 25 → 26 là DAG canonical; chỉ bật live UI sau evidence. Không thay core spec. |
| Qualification / P2 | UX-10 offline scope sau UX-01…08, phối hợp canonical 27/29. Full online scope sau 24–26/29 → 28 → 30 và owner approval; UX-09 blocked không làm offline preview thành full release. |

## Hợp đồng làm việc cho agent

- Preflight: đọc AGENTS.md, docs.md, TASKS/tasks_manifest.json, contracts/schemas liên quan, actual evidence, git status, remote HEAD/branch. Ghi baseline spec hash, source tree, scope, dependency evidence, current capabilities; bảo vệ recovery snapshot và user files.

- Thực thi đúng một UX task/slice trên branch ngắn theo chính sách repo hiện tại; không đổi frozen contract/hash hoặc sửa status lịch sử. Nếu cần thay semantics/schema, dừng ghi ADR/đề xuất owner review, không tự thay để đạt test.

- Reuse Rust components/reducers/Repository/worker; chỉ refactor có lợi ích kiểm chứng. Gate fmt/check/clippy/test, target/WASM/Trunk, purity/license/security, scoped browser + negative fixtures, affected previous evidence per §12.4. Không thêm dependencies nếu chưa có justification/size audit.

- Bàn giao evidence/ux_XX/report.md và result.json (format bổ sung riêng, không giả là schema task_N): baseline commit/diff, exact files, commands/exit/duration/env, UX-XX-A..D pass/fail/not-run, capability tier, screenshots/video paths, raw metrics/hash, blockers và rollback. Historical canonical evidence giữ nguyên; rerun gates bị ảnh hưởng.

- Review PR/merge qua CI và owner governance; không force-push, tự xóa recovery branch, tag/release/deploy/signing. Nếu task blocked, ghi blocker và next eligible task, không bắt đầu dependent Core.

Definition of Done  Thiết kế nhìn nhất quán + thao tác người dùng thực sự tốt hơn + dữ liệu/luật/authority đúng + test và benchmark thực + không phát sinh claim giả. Mỗi acceptance có bằng chứng tái lập hoặc NOT RUN có lý do.
