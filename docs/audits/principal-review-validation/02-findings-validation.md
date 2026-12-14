# 02 · Kiểm chứng theo giả thuyết đối nghịch

Đọc các đường dẫn rút gọn trong crates/chess-{core,store,server,ui}/src theo tên module. security.yml thuộc .github/workflows. P1 chặn luồng chính hoặc ảnh hưởng kết quả. P2 có workaround hoặc rủi ro quy trình thực. P3 nội dung hoặc giả thuyết cần đo. Mức thấp hơn không miễn gate.

## F01 · Đòi hòa trước nước đi · CONFIRMED · P1

opponents.rs:1392–1405,1462–1486 → game.rs:714–755,833–855. Chọn nước thường gửi Play, hai nút claim chỉ truyền None.

Ở 7 ply, cả hai biến thể thiếu nút. Sau ply 8 nút đổi bên. **Đối chứng.** Core chấp nhận ở ply 7. Server cũng nhận proposed_uci và giữ ply 7. Bot có đường riêng.

Giao diện chỉ xét hiện tại. Mất quyền của bên đi, không có lỗi movegen được chứng minh. Rủi ro khi sửa — Cao. Không để chọn nước kích hoạt Play, cộng increment hoặc làm đổi lượt. Xem [V01](tasks/V01.md) và [play2.log](evidence/play2.log), [claims2.log](evidence/claims2.log), [server.log](evidence/server.log), [core.log](evidence/core.log).

## F02 · Thử lại xung đột · CONFIRMED · P1 → P2

game_lease.rs:14–20 → opponents.rs:674–724,1176–1203 → repository.rs:361–410. Lease thiếu cho phép hai editor.

Không có locks, tab B resume và đi e5. Tab A đi c5, vẫn kẹt sau khi đóng B và retry hai lần. Bốn lần đua resume/c5 chỉ một bên ghi được. **Đối chứng.** Có Web Locks chặn tab thứ hai. Đọc lại được e4 e5. Abort và quota giả lập một lần đều retry được.

Head queue giữ expected cũ, selector phục hồi ẩn cùng ID. Có nguy cơ mất nháp RAM khi đóng, không quan sát mất bản đã commit. Hạ mức vì điều kiện hẹp và bản chính còn nguyên. Rủi ro khi sửa — Cao. Không cập nhật expected mù, không merge lịch sử. Xem [V03](tasks/V03.md) và [play2.log](evidence/play2.log), [fault.log](evidence/fault.log), [recovery.log](evidence/recovery.log), [native.log](evidence/native.log).

## F03 · Nhãn chẩn đoán khác kho · PARTIALLY CONFIRMED · P2 → P3

ui/web.rs:26–28,248 → store/web.rs:7–43 so với :588–610,690–712,831–840.

DB mới hơn hoặc bị từ chối, Analysis vẫn báo committed. **Đối chứng.** Trạng thái ngay trong ván báo Unsaved. Khi abort, IDB không có nước mới cho tới retry. Không thấy ACK giả của ván.

Marker thử nghiệm có nhãn rộng. Ảnh hưởng niềm tin, không chứng minh partial commit. Lỗi không tiếp tục chơi tách N02. Rủi ro khi sửa — Vừa. Không xóa database hay bỏ test reopen trước khi có thay thế. Xem [V02](tasks/V02.md) và [fault.log](evidence/fault.log), [play2.log](evidence/play2.log).

## F04 · Locale của fixture · CONFIRMED · P2

scripts/task16-browser.py:246–269 và task27-browser.py:120,177–188 → settings.rs:217–231.

Persistent context mặc định nhận Lật bàn cờ và Đã cài bản ngoại tuyến. Assertion tiếng Anh hỏng. **Đối chứng.** Cùng build, ép en-US qua cả hai. Zoom đã đạt 640 CSS px. Lỗi cleanup xuất hiện sau assertion.

Fixture phụ thuộc máy. Không suy ra lỗi zoom hay launch tiếng Việt. Rủi ro khi sửa — Thấp. Không bỏ accessible name. Xem [V05](tasks/V05.md) và [layoutVI.log](evidence/layoutVI.log), [layoutEN.log](evidence/layoutEN.log), [installVI.log](evidence/installVI.log), [installEN.log](evidence/installEN.log).

## F05 · Phạm vi dependency · PARTIALLY CONFIRMED · P2

THIRD_PARTY_NOTICES.md:3 và phần assets, scripts/package-pwa.py:33–40, security.yml:90–118.

Graph in_prod chỉ hợp server, UI và worker, so tên. Icon được đọc từ branding. **Đối chứng.** Metadata hai manifest có 257 và 422, hợp đúng 526. Đếm 598 entry lock theo cặp là tập khác. Không thấy hai tên ngoại lệ inactive trong normal graph Windows đã chạy.

Bác bỏ nhận định số 526 sai. Vẫn thiếu kiểm profile shell và mô tả PNG cũ. Chưa chứng minh có advisory lọt. Rủi ro khi sửa — Vừa. Giữ cả hai lock, kiểm từng target và version. Xem [V06](tasks/V06.md) và [measure.log](evidence/measure.log), [scope.log](evidence/scope.log), [shellgraph.log](evidence/shellgraph.log).

## F06 · Watch và replay · PARTIALLY CONFIRMED · P2 → P3

match_service.rs:391–423,560–579 → match_game.rs:345–349.

Batch 32 xử lý nối tiếp, bỏ Result từng expiry, replay journal có giới hạn. Mô hình giữ nguyên 32 lỗi đầu có thể che hàng sau. **Đối chứng.** WSS thật 132 ACK p95 7,00 ms, hết giờ khi disconnect đã qua. Một lỗi không đồng nghĩa 31 mục khác bị loại.

Nguy cơ độ trễ khi backlog, không có bằng chứng sự cố tải hoặc sai clock. Không đổi scheduler dựa trên mô hình. Rủi ro khi sửa — Cao nếu thay ordering. Chỉ đo. Xem [V07](tasks/V07.md) và [measure.log](evidence/measure.log), [server.log](evidence/server.log).

## F07 · Train trống · CONFIRMED · P3

trainer.rs:357–375 → local_review.rs:433–447,532–550.

Hồ sơ mới có ba hàng rỗng và 0 link trong trainer. **Đối chứng.** Nav toàn cục vẫn có Library. Có thể lưu bài từ Review đủ điều kiện.

Thiếu chỉ dẫn nguồn thẻ, chưa đo người dùng bỏ cuộc. Rủi ro khi sửa — Thấp. Phân biệt chưa có thẻ với hết hạn hôm nay. Xem [V08](tasks/V08.md) và [play2.log](evidence/play2.log), [sheet24.png](evidence/sheet24.png).

## F08 · Debug trong Review · CONFIRMED · P3

local_review.rs:425–442,461–469.

Ảnh mới tiếng Việt có Exact và None. Unknown dùng Debug theo source. **Đối chứng.** Nhãn phân loại đã dịch. Cp và SAN là notation, không phải mọi chữ Latin đều lỗi.

Dùng Debug cho dữ liệu tùy chọn. Khó diễn giải mức chắc chắn, không có bằng chứng tính điểm sai. Rủi ro khi sửa — Vừa. Không đổi POV hay model. Xem [V09](tasks/V09.md) và [vi.png](evidence/vi.png), [review.log](evidence/review.log).

## N01 · DTO nhận lý do claim bất khả thi · CONFIRMED · P2

record.rs:288–354,428–455 so với corpus.rs:196–223.

Đổi riêng lý do claim của ván bảy ply Standard từ thế đầu sang FiftyMove. from_dto trả Ok. **Đối chứng.** Reducer từ chối claim sai. Corpus có witness. Không chứng minh đổi receipt hoặc Elo.

Replay kiểm terminal tự động và cặp result/reason. DTO local không chứa intended move. Thiếu kiểm tồn tại claim hợp lệ. Rủi ro khi sửa — Cao. Không làm mất dữ liệu cũ và không giả định nước thực đã định. Xem [V04](tasks/V04.md) và [claims2.log](evidence/claims2.log), [claims.rs](evidence/claims.rs).

## N02 · Không tiếp tục chơi khi kho bị từ chối · CONFIRMED · P1

store/web.rs:729–740,831–840 → opponents.rs:466,551,1035–1045,1462.

Chặn open kho game bằng SecurityError. Hotseat báo lỗi, move disabled, retry vẫn lỗi. **Đối chứng.** Kho thường chơi được. DB phiên bản mới phải bị từ chối. Memory chỉ được chọn trong helper khác.

Đường gameplay mở IndexedDb trực tiếp. Khi không có kho, chưa có lựa chọn chơi tạm theo CONTRACTS/08:5. Chặn luồng offline trong môi trường bị từ chối. Rủi ro khi sửa — Cao. Không được ngầm đổi sang RAM khi lỗi phiên bản. Xem [V10](tasks/V10.md) và [fault.log](evidence/fault.log), [permission.png](evidence/permission.png), [version.png](evidence/version.png).

## N03 · Thiếu lý do kết thúc · CONFIRMED · P3

opponents.rs:1407–1430 → game.rs:939–974.

Sau 16 ply hai biến thể ghi FivefoldRepetition, verdict chỉ ghi Hòa · Ván cờ kết thúc. **Đối chứng.** Kết quả đúng, mate và timeout có tên. Uncertain chỉ kiểm tĩnh, cũng rơi vào nhánh chung.

Wildcard bỏ thông tin cần giải thích, đặc biệt khi chưa phân xử. Rủi ro khi sửa — Thấp. Giữ nguyên kết quả và trạng thái không Elo. Xem [V01](tasks/V01.md) và [auto.log](evidence/auto.log), [standard-five.png](evidence/standard-five.png), [960-five.png](evidence/960-five.png).

F05 được kiểm lại bằng cùng định nghĩa của THIRD_PARTY_NOTICES.md. Metadata --locked --offline trên từng manifest trả 257 và 422 phiên bản external với 153 cặp chung. Hợp là 526. Scope.py tính trực tiếp hai lock ra 598, gồm entry ngoài graph metadata mặc định. Không suy ra 72 package bị bỏ khỏi bản phân phối. Không kết luận tuân thủ license hay trạng thái advisory hiện hành.
