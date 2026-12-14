# Hiệu năng

Bản gốc và bản cuối đo bằng Node 26.15.0, Brotli 11. UI 863.078 → 802.388 byte, worker 270.804 → 270.705 byte. Tổng WASM 1.133.882 → 1.073.093 byte. Bản cài PWA 1.175.471 → 1.114.751 byte. Ngân sách giữ nguyên 850 KiB, 750 KiB và 2 MiB.

Bản trung gian dùng s vượt ngưỡng ở 872.975 byte. Thử wasm-opt 133 Oz và Os cho 904.177 và 898.121 byte. Rust z đạt 799.397 byte trên bản thử tiếp theo. Chọn z cho profile size và đo lại sau thay đổi dialog. Worker vẫn dùng release. Trunk báo cảnh báo target_features khi strip symbols.

## V07 · PostgreSQL 16.16

Độ trễ từ hạn đến commit, đơn vị ms. Các phân vị từ hạn tới phát event trùng các giá trị này ở độ phân giải 1 ms. Không đo nhận event qua mạng.

| Ply | Số ván cùng hạn | p50 | p95 | p99 | Max |
|---|---:|---:|---:|---:|---:|
| 8 | 1 | 126 | 147 | 168 | 168 |
| 8 | 32 | 765 | 1346 | 1420 | 1464 |
| 8 | 64 | 1539 | 3385 | 5671 | 7613 |
| 132 | 1 | 165 | 181 | 215 | 215 |
| 132 | 32 | 1200 | 2328 | 2551 | 2768 |
| 132 | 64 | 1195 | 2362 | 2969 | 3515 |

30 đợt mỗi cấu hình, nearest rank, 5.820 receipt khớp projection, không còn ván lành quá 10 s. Seed 23, journal sinh bằng luật thật, cùng thời điểm cho các nước, điều chỉnh gốc thời gian trước khi chạy watcher. Lần thử đầu yêu cầu black_win và thất bại vì điều kiện quá hẹp. Đăng ký lại trước đợt đo để chấp nhận cả unresolved theo adjudication, đối chiếu kết quả và lý do, dùng profile test tối ưu chess-core mức 3. Có tải biên dịch và browser đồng thời. Không suy ra journal dài nhanh hơn. 10 s là cửa sổ quan sát, chưa có SLO sản phẩm.

Mô hình FIFO 64 ván còn 32 ván lành chưa xong khi 32 lỗi dai dẳng đứng đầu. Không tái hiện lỗi dai dẳng trên PG thật, không kết luận scheduler sai.

## Chromium trên Windows

30 mẫu mỗi điều kiện. So sánh [baseline](evidence/baseperf.log) với [bản cuối](evidence/perf5.log), p95 tính bằng ms.

| Chỉ số | Trước | Sau | Ngân sách |
|---|---:|---:|---:|
| Worker sẵn sàng khi có mạng, đã cache | 197,645 | 196,87 | 1000 |
| Worker sẵn sàng offline, đã cache | 192,80 | 192,37 | 1000 |
| Đổi biến thể đến hai khung hình | 34,49 | 34,31 | 100 |
| Xác nhận hủy tìm kiếm | 97,77 | 104,24 | 150 |
| Tạo lại worker | 136,46 | 136,835 | 500 |

CDP ghi JS heap 3.586.616 → 3.656.504 byte tại thời điểm lấy mẫu. Chưa đo đỉnh RAM toàn tiến trình. Cùng 4.000 node, depth 3, b1c3, một mẫu 6 → 9 ms chưa đủ kết luận về tốc độ engine.

[Phép đo lưu](evidence/paired.py) dùng bốn lượt ABBA, 120 nước mỗi bản, ngữ cảnh mới mỗi ván. Từ sự kiện change đến khi DOM chuyển Saving rồi Saved, trung vị 7,55 → 9,40 ms và p95 gộp 11,70 → 12,50 ms. P95 theo lượt dao động 11,5–13,2 và 11,4–17,6 ms. Xem paired6.log đến paired9.log. Trung vị chậm hơn ở cả bốn lượt. Phép đo bao gồm xử lý nước, render và ACK. Chưa tách được chi phí profile z, thay đổi UI và IndexedDB. Cần đo lại trên máy yếu trước khi chọn cấu hình phát hành.
