# Source map

## PHẦN IV  /  11

Tham chiếu và truy xuất nguồn

Nguồn kỹ thuật để đối chiếu khi Codex bắt đầu. Đường dẫn trong repository Kuroo-tech/ChessRust, đọc nhánh main ngày 13/12/2026.

Snapshot đọc: main = work = 74f1d9fa548bb5b8aee41002a57181b3b20e7e8bb0632c4124e14cbb5247e968. Canonical spec SHA-256 trong stabilization/Task 27: 4bc504a4639d0a391940bd240197727458434c6a3ee7e9a179d63f981c17c9cf. Đây là dấu vết để kiểm tra lại, không phải chứng nhận tài liệu đã được merge hay build mới.

| Ref | Tệp / nguồn | Dùng để kiểm chứng |
| --- | --- | --- |
| R1 | GitHub repository + branches + tree main | HEAD, branch, structure. github.com/Kuroo-tech/ChessRust |
| R2 | AGENTS.md; TASKS/tasks_roadmap.md; TASKS/tasks_manifest.json | Canonical DAG, task scope, guardrails. |
| R3 | CONTRACTS/01-product.md; 02-architecture.md; 04-unified-elo.md | Product scope, Rust/Leptos, one Elo, online/AI authority. |
| R4 | assets/opponents.css; index.html; crates/chess-ui/Cargo.toml; src-tauri/tauri.conf.json | Current tokens, stack, favicon, native configuration. |
| R5 | CONTRACTS/07-gameplay-ux.md; docs/task-16-design.md; evidence/task_16/report.md | UI contract, responsive, themes, accessibility. |
| R6 | evidence/task_17/report.md; evidence/task_18/report.md; crates/chess-ui/src/{board,interaction,local_game,web}.rs | Shared board, input, clock, route, arena evidence. |
| R7 | CONTRACTS/06-review-training.md; evidence/task_13/report.md | Review v1, confidence, disabled Great/Brilliant. |
| R8 | CONTRACTS/09-universe-study.md; CONTRACTS/04-unified-elo.md | Bot universe, sources, 90/10, exploration limits. |
| R9 | crates/chess-ui/src/{opponents,history,personal_stats,library,trainer,settings}.rs; TASKS/tasks_19.md | Surface implementation paths, profile/stat scope. |
| R10 | evidence/task_20/report.md; crates/chess-ui/src/local_review.rs | Review/variation/trainer/library scoped acceptance. |
| R11 | evidence/task_21/report.md; crates/chess-ui/src/{study_workspace,study,explorer}.rs | Study/Explorer, World Explorer disabled. |
| R12 | CONTRACTS/10-online-private.md; 11-runtime-distribution.md; 12-quality-release.md; evidence/task_27/report.md | Online/runtime gates, PWA & budgets. |
| R13 | evidence/repository_stabilization/{report,blockers,qualification-matrix,next-actions}.md | CI, F-14, actual target/pilot blockers and next actions. |

Hình logo: brand board do ChatGPT tạo theo yêu cầu chủ dự án trong cuộc trò chuyện ngày 13/12/2026. Các feedback UI lịch sử được dùng như định hướng cải tiến; cần baseline screenshot tương ứng ở UX-01.
