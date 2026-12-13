# Semantic tokens and controls

## PHẦN II  /  03

Màu sắc và design tokens

Cam là hành động và nhận diện. Than chì và trắng ngà là nền tảng. Màu chức năng chỉ diễn tả trạng thái; không biến toàn bộ UI thành cam.

| Swatch | Token | Vai trò |
| --- | --- | --- |
| #FF7600 | brand.orange | Nhận diện; CTA trên dark, chữ trên nền cam dùng ink. |
| #FAF7F0 | brand.ivory | Canvas light; text chính trên dark. |
| #111214 | brand.ink | Canvas dark; text light; chữ trên CTA cam. |
| #1E2228 | surface.dark | Panel/card dark, layer nổi nhẹ. |
| #3A4048 | line.dark | Divider trang trí; không làm biên focus/controls duy nhất. |
| #A63D00 | action.light | CTA/link trên light; dùng ivory/white text. |
| #22C55E | success.dark | Xác nhận/kết quả tích cực; kèm biểu tượng và nhãn. |
| #EF4444 | danger.accent | Dấu hiệu lỗi/đỏ; text dark dùng #F87171. |
| #3B82F6 | info.accent | Dấu thông tin; text dark dùng #78AAFF. |
| #F59E0B | warning.dark | Cảnh báo/low-time; kèm text + icon. |

## Theme mapping bắt buộc

| Semantic token | Light | Dark |
| --- | --- | --- |
| canvas / surface | #FAF7F0 / #FFFFFF | #111214 / #1E2228 |
| text / muted | #111214 / #555C65 | #FAF7F0 / #B5BAC3 |
| accent / on-accent | #A63D00 / #FFFFFF | #FF7600 / #111214 |
| line / border-control | #D9DDE0 / #66717D | #3A4048 / #76818C |
| success / danger | #156B36 / #B4232D | #22C55E / #F87171 |
| info / warning | #1D55B7 / #855900 | #78AAFF / #F59E0B |
| focus-visible | #A63D00 | #FF9D47 |

Tương phản tính toán mẫu: ivory/ink 17,52:1; cam/ink 7,00:1; cam/ivory chỉ 2,50:1; deep orange/ivory 5,97:1. Mục tiêu WCAG 2.2 AA: 4,5:1 text thường, 3:1 text lớn và thành phần cần nhận biết; audit trạng thái thật, cả disabled/focus/board. Không dùng cam gốc làm chữ trên ivory. Các tỷ lệ là cặp màu tĩnh, không thay thế kiểm thử runtime.

## PHẦN II  /  04

Typography, hình khối và trạng thái

Design system là một lớp trình bày duy nhất trong chess-ui; giữ logic và dữ liệu ở crate sở hữu.

| Nhóm | Đặc tả (CSS px tại root 16px) |
| --- | --- |
| Typography | Ưu tiên system-ui, sans-serif hiện có; Inter chỉ nếu bundled local, license và budget đạt. Không tải font qua mạng. H1 24–32/1.15, H2 20–24, H3 16–18, body 14–16/1.45, secondary 13–14; clock 20–28 tabular-nums, SAN 14–16; rem, hỗ trợ text zoom. |
| Spacing | Giữ --s1…--s6 = 4/8/12/16/24/32; thêm 48 nếu cần. Gutter mobile 10–16, desktop 24–32. Nội dung nhóm cùng chức năng gần nhau; 1 primary CTA mỗi vùng, giảm card lồng card. |
| Shape | Control 8–10px, surface 12–16px, board 4–6px; không bo mọi ô/nút thành pill. Divider nhẹ, 1 elevation cho sheet/modal, không shadow trên mỗi section. |
| Iconography | SVG local 20/24px, stroke 1.75–2, cap nhất quán; không font icon tải mạng. Glyph cần label/aria-label; destructive và trạng thái luôn có chữ; cùng icon cho cùng hành động. |
| Controls | Primary filled, secondary border/tonal, tertiary text/icon, destructive có xác nhận; hover tinh tế, focus outline 3px + offset 2px; active/selected khác hover, disabled có lý do và không còn action. |
| Motion | 120ms hover, 160–180ms move, 180–240ms sheet; easing ease-out, không animate layout/clock; reduced-motion tắt nội suy, không trì hoãn commit. Hiệu ứng Review ngắn và opt-out, không confetti chiếm màn. |
| Sound / haptic | Âm thanh gesture-unlock, mute/volume, cue move/capture/check/start/end/low-time; không lặp ở replay/hydration, haptic opt-in nếu hỗ trợ. Không dùng âm thanh làm kênh duy nhất. |

## Bàn cờ: lớp màu riêng, không phải UI chrome

Đề xuất Graphite (mặc định mới nếu kiểm chứng): light #EFE8D7, dark #888580, coordinate ink #15191F; quân Classic/Geometric có fill/stroke tương phản. Giữ Sage (#DDE8CE/#809C73) và Clay (#F2DFC4/#BD886E) là lựa chọn hiện hữu; không ghi đè tùy chọn đã lưu. Tách token board, piece, mark, highlight và evaluation; nếu thêm palette cần kiểm tra schema preference/backup hoặc dùng mapping tương thích, không tự đổi canonical.

Thứ tự lớp: board → last move/check/selection → legal target → annotation/premove → pieces/drag preview/promotion. Dấu last move dạng bar, check dashed outline, selection ring, target dot/capture ring, premove ghost. Overlay không nhận pointer. Màu/kiểu đường/biểu tượng phân biệt ngay cả khi mù màu.

Ánh xạ CSS: --canvas, --surface, --text, --muted, --border, --line, --accent, --accent-text, --focus, --clock, --duration và --board-* hiện hữu; chỉ đổi mapping và thêm token có lý do, không nhân đôi theme.
