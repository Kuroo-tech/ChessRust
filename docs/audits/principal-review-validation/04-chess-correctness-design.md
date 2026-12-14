# 04 · Quyền hòa từ luật tới record

## Chuẩn đối chiếu

Theo [FIDE Laws of Chess, Điều 9.2–9.6](https://handbook.fide.com/chapter/e012023), bên có lượt được yêu cầu hòa khi thế đã xuất hiện đủ ba lần hoặc nước dự định tạo lần thứ ba. Mốc 50 nước mỗi bên dùng cùng hai thời điểm và yêu cầu không ăn quân, không đi tốt. Năm lần hoặc 75 nước mỗi bên là tự động. Chiếu hết ở nước cuối có ưu tiên. Cùng thế cần xét lượt, khả năng nhập thành và en passant hợp lệ. Đây là luật thi đấu trên bàn, xem [thông báo FIDE](https://www.fide.com/2023-fide-laws-of-chess-published/).

FIDE 9.1.2.3, 9.4–9.5 còn quy định đề nghị hòa, chạm quân, dừng đồng hồ và xử lý claim sai bởi trọng tài. ChessRust theo CONTRACTS/03:7,21,28 và 10:15,33. Sai thì reject, không tự đi hoặc phạt. Chọn thử trong UI chưa phải gửi claim, đồng hồ tiếp tục. Không tự chuyển yêu cầu sai thành offer. Đây là chính sách sản phẩm đã quan sát. Không hứa tuân thủ thi đấu bàn hoàn toàn.

## Oracle và tiêu chí trước khi sửa

| Ca | Kỳ vọng và bằng chứng |
|---|---|
| Tại ply 7, lặp mã | None bị bác, Some(f6g8) kết thúc, vẫn Đen ở vị trí gốc, 7 ply. Sau Ng8 thực thì bên kia được claim. [Server](evidence/server.log) và [core](evidence/claims2.log) qua. UI thiếu Some. |
| Standard và 960 | Chọn mã hợp lệ từ danh sách, đi ra/về. Sau ply 8 có quyền, sau 16 tự hòa. [Web](evidence/auto.log). Phải thêm fixture 960 cố định cho claim dự định, quyền nhập thành thay đổi, EP hợp lệ và EP bị ghim. |
| 99/100 và 149/150 | standard.rs:296–344 dùng xe a1b1 hợp lệ, a2a3 sai, 100 không tự kết thúc, 150 tự động, mate thắng. Thêm capture và promotion reset. Giữ hành vi core bác nước mate dự định ở fixture 149. |
| Đồng hồ | [Rust](evidence/claims2.log) còn 11.200 ms, claim sau 200 còn 11.000, trước hạn 1 ms còn 1. Đúng hạn ra timeout. Không cộng increment, không dựng nước. Lệnh sai local có thể reject trước Flag, tick kế phân xử. S kiểm due trước action trên revision hợp lệ. |
| Invalid, stale, analysis | Reject không đổi history, revision, offer hoặc tạo final. Hủy trước submit không phải claim. Không offer/resign lẫn nhau. Không cho claim trong Study, history cursor, premove, paused, bot turn hoặc sau terminal. |
| Record và PGN | Tag Result và movetext cùng 1/2-1/2, reimport 7 ply, không thêm Ng8. PGN không chứng minh lý do. N01 buộc phân biệt kết quả với khả năng claim. |

## Thiết kế

Dùng một hành động “Đòi hòa theo luật” riêng với “Đề nghị hòa”. Mở dialog khi live, bên người có lượt. Cho chọn thế hiện tại hoặc một nước dự định từ danh sách SAN hợp lệ đã có. Lưu nước typed và context, hiển thị “Nước này chưa được đi”, nút xác nhận nêu rõ nước. Không dùng change của #practice-move vì nó gửi Play. Enter chỉ gửi qua nút xác nhận. Escape hủy trước submit. Đổi revision hoặc kết thúc thì đóng.

Đặt truy vấn không mutation cạnh validate_claim trong core, dùng lại kiểm chứng candidate. Xét FiftyMove trước Threefold khi cả hai thỏa, nhất quán với match_game.rs:489–507. Nếu cần lộ API Rust giữa crate, chỉ thêm hàm hẹp qua review API ở giai đoạn implementation. Không sửa wire. Gọi khi mở hoặc đổi lựa chọn, không tính mỗi tick. Recheck context rồi gửi đúng một Action::ClaimDraw theo revision đã chụp. Giữ apply là trọng tài. Online sau này gửi proposed_uci hoặc null, coi pending cho tới event S, không tự sửa clock, result hay Elo.

Với local DTO chỉ có reason, kiểm tra tồn tại ít nhất một chứng cứ hợp lệ tại replay cuối, trước hết current, sau đó từng nước hợp lệ khi cần. Không đoán nước thực, không ghi thêm ply. Không áp quy tắc này cho PGN nhập hoặc thay xác minh chữ ký. Bảo toàn byte lịch sử không tương thích khi nâng phiên bản. Xem V04.
