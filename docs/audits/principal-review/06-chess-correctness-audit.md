# 06 · Luật, engine và tính nhất quán của ván

| Phạm vi | Bằng chứng tại HEAD | Giới hạn |
|---|---|---|
| Legal, check, mate, pat | [test](evidence/test.log) có published_golden_perft, published_chess960_perft, TT, quiet evasion và stalemate. [arena2](evidence/arena2.log) có mate thật. | Chưa đối chiếu mọi thế với engine độc lập. |
| Castling, EP, promotion | [gestures](evidence/gestures.log) có 3 castle 960, EP, keyboard và focus. [board](evidence/board.log) đủ 4 lựa chọn. Core có stationary, swap và repetition theo EP hợp lệ. | Chưa tương tác mọi index trên thiết bị thật. |
| Hòa | Core phân biệt claim hiện tại/dự định và tự động. game.rs:833–865, standard.rs:246–271. | F01 đã tái hiện cho repetition, nhánh halfmove 99 mới đọc source. |
| Clock | [flag](evidence/flag.log) chạy thật 60,62 s trong Zen. Test đóng băng tab, resume paused, abort, resign, undo, timeout hai màu. | Chưa chứng minh mọi trạng thái sleep của OS. |
| FEN/PGN và history | Tests counters dài, underpromotion, round trip, replay, stale. [branch](evidence/branch.log) tái nhập PGN có chú thích, giữ gốc Chess960. | Không cho di chuyển quân tùy ý trong Study hợp lệ. Không coi đây là lỗi. |
| Bot | Scalar HCE, TT full key, mate normalization, fallback giới hạn node/depth và hủy. Test seeded selection 10.000, [arena2](evidence/arena2.log) cả hai màu hai variant, premove có xác nhận. | Không đo sức Elo, không coi target practice là rating. Không có Stockfish được tích hợp trong các artifact đã kiểm. |
| Review | local_review.rs:417–520 có graph theo Trắng, điểm mate, Unknown và năm lớp từ Best tới Blunder. [review](evidence/review.log) 20 vòng hủy, reset line, Quick/Deep. [recovery](evidence/recovery.log) 20 cặp grade/correction. | Không xác nhận Brilliant, WDL, NNUE hay đa luồng đủ điều kiện. Không có căn cứ hứa Stockfish settings hoặc eval bar trực tiếp. |
| Online | [db23](evidence/db23.log) kiểm lock, ACK, snapshot phân trang, cùng ledger hai variant, abort khi restart và receipt. | Pair do fixture reserve, bot anchor cô lập. Queue công khai, tài khoản và bảng xếp hạng trong UI chưa qualify. |

adjudication.rs:20–108 dùng chứng cứ material, hàng tốt khóa và tìm đường mate hữu hạn. game.rs:730–747 trả Unfinished khi không chứng minh, match_game.rs:562–575 ánh xạ Unresolved/Unrated. Giữ cách bảo thủ này. Không tuyên bố đầy đủ FIDE. Offline record cục bộ không được nâng thành kết quả ranked.

**Ca phân biệt quyền và kết quả.** Sau Nf3 Nf6 Ng1 Ng8 Nf3 Nf6 Ng1, Đen có thể claim bằng Ng8. Core kết thúc mà vẫn giữ 7 ply. [Probe](evidence/probe.log) chỉ cho thao tác claim sau khi đi Ng8, lúc đó Trắng được quyết định. Giữ hai test đặt cạnh nhau khi sửa R01.
