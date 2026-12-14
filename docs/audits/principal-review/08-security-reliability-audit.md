# 08 · Quyền hạn, bảo mật và khả năng phục hồi

Chỉ kiểm soát phòng thủ trên fixture dự án, cluster tạm và loopback. Không đánh giá hệ thống đang vận hành, không quét bên ngoài. Không kết luận an toàn toàn diện.

| Tình huống | Cơ chế và bằng chứng | Còn thiếu |
|---|---|---|
| Phiên và truy cập | [db22](evidence/db22.log) kiểm TLS, cookie HttpOnly, CSRF, ACL, revocation, rate limit, giới hạn WSS, không lưu credential trong browser storage của fixture. auth.rs giới hạn password job. | Rotation, recovery vận hành, Origin qua proxy thực, log retention và đánh giá quyền riêng tư staging. |
| DB ngắt, mất ACK | [db23](evidence/db23.log) ngắt writer, account vẫn đọc, retry commit một lần, rollback ghi thứ hai, kiểm chữ ký hai người. | Tải kết hợp và delay p99 khi phục hồi. |
| Restart | Abort khi mất mốc monotonic, không Elo, receipt cũ giữ nguyên. db22 chạy dump/restore và rollback migration. | Diễn tập backup mã hóa, đo RPO/RTO thật, không suy ra HA. |
| Mất mạng, hai tab, lỗi ghi | arena2 và recovery có IDB abort, Web Locks, background và khôi phục. redb có test dữ liệu hỏng. F02, F03 là giới hạn rõ ràng. | Power cut máy thật, disk-full Linux và quyền Android. |
| Update | pwa/sw.js:9–46 kiểm MIME, hash, size, staging. Dòng 64–85 chỉ respondWith cho đường dẫn manifest, kiểm lại lần đầu mỗi path trong vòng đời worker. [PWA](evidence/pwa2.log) digest lỗi, rollback, hai tab và mất module. | Path ngoài danh sách được trình duyệt xử lý bình thường. Không coi worker là firewall hay chữ ký nguồn phát hành. |
| Chuỗi cung ứng | [Purity](evidence/purity.log), graph web, lock, workflow security. F05 giới hạn phân loại shell. | Không có cargo-audit trong PATH, chưa chạy advisory DB mới, chưa kiểm SBOM và toàn bộ license gói. |

Nguồn chính thức là transaction PostgreSQL, receipt lưu local để đọc. [Train](evidence/train.log) và [recovery](evidence/recovery.log) kiểm restore, correction và không sinh rating. Chưa kiểm mọi đường export, fair-play, xử lý khiếu nại, chống gian lận hay thông tin nhạy cảm trong log thực. F06 cần metric tổng hợp theo loại lỗi thay vì ghi nội dung ván, credential hay ID tài khoản. Không kích hoạt queue công khai dựa vào test loopback.
