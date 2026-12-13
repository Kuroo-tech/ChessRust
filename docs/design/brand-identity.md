# Mark and typography

## PHẦN II  /  02

Nhận diện: Precision Minimalism

Khác biệt nhờ hình khối và tương phản, không dựa vào hiệu ứng, logo Rust chính thức hoặc ngôn ngữ hình ảnh sao chép nền tảng khác.

![Lockup](references/lockup-detail.png)

Hình 02. Logo concept phóng lớn từ brand board; dùng làm mẫu dựng vector, không cắt raster để ship.

## Logo và wordmark

- Biểu tượng: silhouette quân xe ba chấu + khoảng âm quân mã. Nét liền, không gradient, đổ bóng, bánh răng hoặc chi tiết mắt bắt buộc ở kích thước nhỏ. Mã/xe phải đọc được khi một màu; đơn giản hóa đường cong và chân đế thay vì tăng chi tiết.

- Wordmark đúng chính tả ChessRust, chữ C/R viết hoa, không khoảng trắng, không hậu tố phiên bản. Kiểu sans đậm (650–750), tracking hơi chặt; Chess dùng ink/ivory, Rust dùng cam thương hiệu. Không tự xưng là sản phẩm của Rust Foundation.

- Xây dựng SVG viewBox vuông 64×64 hoặc 128×128 nhất quán, đường path tối giản, không phụ thuộc font ngoài; lockup ngang, mark-only, bản một màu sáng/tối và bản monochrome. Tên đề xuất: chessrust-mark.svg, chessrust-lockup.svg, chessrust-mono.svg, favicon.svg.

| Quy tắc | Đặc tả triển khai |
| --- | --- |
| Clear space | Khoảng trống tối thiểu x = 1/4 chiều cao mark; mark không chạm chữ, icon, viền hoặc cạnh. Không kéo giãn, xoay hoặc thay tỉ lệ. |
| Min size | Mark UI ≥24 CSS px; favicon 16/32/48 px dùng bản tối giản nếu chi tiết mất; lockup ngang ưu tiên ≥120 px. App icon 192/512 PNG, square PNG native; vùng an toàn icon trung tâm khoảng 64–72% chiều rộng (kiểm tra mask thực). |
| Biến thể nền | Dark: mark cam, chữ ivory/cam; Light: mark cam hoặc deep orange, chữ ink/deep orange; mono: một màu ink hoặc ivory. Logo trang trí không dùng làm màu text tương tác. |
| Không dùng | Không phối xanh chủ đạo hiện tại với cam đồng thời trong shell; không viền neon, 3D, flame, giả huy hiệu Elo; không dùng logo Rust chính thức khi chưa có quyền. |

## Hệ thống asset và quyền sử dụng

Lưu SVG master có metadata nguồn, author, license/rights và checksum; raster export từ master theo pipeline tái lập, offline. Kiểm tra app icon task 29, manifest/PWA, favicon, README, About; không đổi identifier lưu trữ/origin/khóa signing để đổi thương hiệu. Concept chưa phải nhãn hiệu đã được cấp phép; owner xác nhận tên/asset trước public release.
