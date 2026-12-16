# Online states, accessibility and budgets

## PHẦN II  /  09

Online, trạng thái và độ tin cậy

Giao diện đẹp không được che giấu quyền hạn hoặc thất bại. Online chỉ bật sau các gate canonical.

| Trạng thái | Thông điệp / hành vi |
| --- | --- |
| Offline / accountless | Chơi AI practice, hotseat, Review, Train, Study, Library, backup ngay. Hiện “Không tính Elo”; last confirmed Elo nếu có kèm stale/offline, không tạo rating thứ hai. |
| Online unavailable | Public/Friend/AI Ranked chỉ hiện chưa khả dụng hoặc điều kiện thực khi chưa đủ 24–26; không fake queue, không đưa người chơi AI giả làm người thật. |
| Queue / reserve / ready | Waiting theo server, cancel rõ ràng, không fake số người. Chỉ hiển thị countdown/start khi authoritative; nếu lâu, đề xuất AI riêng và explicit switch. |
| Disconnected / reconnect | Giữ board + clock projection đánh dấu stale; disable input mới, clear premove, reconnect snapshot/sequence; không chuyển ranked thành local practice. Retry không double-finalize. |
| Pending receipt | Kết quả/chờ xác nhận rõ, không optimistic delta; khi receipt verified, hiện một Elo chung và actual delta. Ranked AI chỉ bot anchor đã qualified; offline game không được promote rated. |
| Loading / empty / error | Skeleton nhỏ ổn định layout; actual progress, retry/cancel; error thân thiện + chi tiết kỹ thuật collapsible, offline fallback có lý do. Không network fallback ngầm cho assets/engine. |
| Update / storage | Update available banner, defer active game/import/commit/backup; online readiness sau 26/28. Không tự reload mất ván. Backup reminder khi storage risk; recover generation an toàn, không fake save. |

## Khả năng tiếp cận và bảo mật

WCAG 2.2 AA mục tiêu: keyboard-only, focus restore, contrast, label không chỉ màu, ARIA ngắn, 44×44 controls, text zoom 200%, reduced-motion và safe area. EN/VI catalog: dịch theo ngữ cảnh, SAN/PGN/FEN đúng chuẩn; không hardcode tiếng Anh trên UI mới. Asset local, CSP/scoped IPC hiện hữu; không analytics, external font/image, remote engine/review, raw HTML/SVG từ import. Native shell cùng app UI, không nhân bản logic. Đo các workflow thực trên production build và thiết bị thật; CI compile không phải qualification.

## Ngân sách phải giữ

Task 27: UI 835.702 B Brotli (~816,1 KiB; giới hạn cũ 850 KiB, xem [§11.3](../../CONTRACTS/11-runtime-distribution.md) cho quy định hiện tại), combined 1.106.506 B (~1,055 MiB, trần 2 MiB); desktop offline startup p95 399 ms (≤1s), input→paint 41,25 ms (≤100ms), cancel ack 66,52 ms (≤150ms). Stabilization đo pooled cancel p95 55,34ms; không dùng làm cam kết thiết bị khác. Mid-range Android startup p95 ≤2,5s; 60Hz mục tiêu 60fps với frame metrics thực. [R12–R13]

## Capability and recovery matrix

This is a design artifact. No live infrastructure or sample account data is required to read it. Availability comes from the qualified service and authenticated state. The current build offers only offline play. Apply [one Elo](../../CONTRACTS/04-unified-elo.md) and [online privacy](../../CONTRACTS/10-online-private.md) before connecting these states.

| Condition | Player-facing text in English and Vietnamese | Action and invariant |
| --- | --- | --- |
| No service | Online play unavailable · Chưa thể chơi trực tuyến | Explain availability and offer local practice. Never begin a queue. |
| Signed out | Sign in to play ranked · Đăng nhập để đấu xếp hạng | Keep accountless offline access. No account required for training. |
| Practice | Unrated · Không tính Elo | Label AI. No official event, promotion or later rating adjustment. |
| Waiting | Looking for a player · Đang tìm người chơi | Cancel the current request. A late reservation must be reconciled with the server. |
| Reserved | Match reserved · Đã giữ chỗ | Show server terms and variant. Do not assume an active match on a local timeout. |
| Ready | Ready to play · Sẵn sàng | Wait for acknowledged start. Preserve the ranked lock across refresh. |
| Active | Game in progress · Đang thi đấu | Render confirmed moves and projected clock. Disable engine assistance. |
| Connection lost | Reconnecting · Đang kết nối lại | Mark stale projections, block moves and clear premove. Reject obsolete sequence or game identifiers. |
| Finished, pending | Awaiting confirmation · Đang chờ xác nhận | Suppress delta. Retry verification idempotently. |
| Verified | Rating confirmed · Đã xác nhận Elo | Show one official value and signed delta from the verified receipt only. |
| Verification failed | Unable to verify · Không thể xác minh | Preserve last confirmed value and retry. Do not apply local edits or restore ratings from backup. |

Test queue cancellation racing with reservation, two simultaneous ranked attempts, duplicate finalization, disconnect across flag, auth expiry and rejected signatures with the real service. Exclude secrets and responses from exports and SW caches. Keep friend RTC and signed-file play casual. No pilot, staging or release approval is implied.
