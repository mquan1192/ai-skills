# Ví dụ trước / sau (ví dụ 15–17)

Phần của before-after-examples.md (tách thành 6 file: examples-1-9.md, examples-10-14.md, examples-15-17.md, examples-18-23.md, examples-24-27.md, examples-28-31.md).

Các cặp sửa tốt và sửa sai, mỗi cặp có lý do trong một dòng. Mọi ví dụ đều là nội dung bịa, trung tính (Công ty A, máy quét M1, phần mềm Lịch kho, chị Lan …); tên trong ví dụ chỉ là dữ liệu minh họa, không phải quy tắc. Mỗi ví dụ nêu điều nó dạy và chế độ áp dụng. Quy tắc gốc: W-1 … W-5 ở `style-guide-general.md` và `style-guide-vi.md`; W-6, W-7 ở cổng tự soát của `SKILL.md`.

## 15. Báo cáo tiếng Việt theo cấu trúc báo cáo — kết quả kiểm thử (VI · Rewrite)

Trước (ghi chú rời): "kiểm thử xong rồi nha, 48 ca, đạt 45, hỏng 3 cái, hai cái do dữ liệu mẫu sai, 1 cái là lỗi thật, sẽ sửa tuần sau, chạy trên máy test ngày 12/11/2026"

Sau:

```
Báo cáo kết quả kiểm thử phần mềm Lịch kho — Nhóm kiểm thử, Công ty A

1. Mục đích và phạm vi
Đánh giá chức năng nhập kho của phần mềm Lịch kho trên bộ 48 ca kiểm thử.

2. Phương pháp
Chạy 48 ca trên máy kiểm thử ngày 12/11/2026.

3. Kết quả
Bảng 1 nêu số ca theo kết quả.

| Kết quả | Số ca |
|---|---:|
| Đạt | 45 |
| Không đạt | 3 |

Nhận xét: 45 / 48 ca đạt. Trong 3 ca không đạt, 2 ca do dữ liệu mẫu sai, 1 ca là lỗi thật của phần mềm.

4. Kết luận chung
Chức năng nhập kho đạt phần lớn ca kiểm thử; còn 1 lỗi thật cần sửa.
Định hướng: sửa lỗi thật trong tuần sau.
```

Vì sao: đủ mục đích → phương pháp → kết quả (câu dẫn trước bảng, "Nhận xét:" nêu đúng con số chính) → kết luận, "Định hướng:"; ngày dd/mm/yyyy; không tính thêm phần trăm, không thêm việc cần làm hay thời hạn mà ghi chú không có ("tuần sau" giữ nguyên như nguồn).

## 16. Báo cáo tiếng Việt theo cấu trúc báo cáo — khảo sát đo đạc (VI · Restructure)

Trước: "Khảo sát nhiệt độ phòng máy: trung bình 24,5 độ, cao nhất 27,1 độ lúc 14:30. Theo chị Lan là hơi nóng. Nên mua thêm điều hòa. Điều kiện: chỉ đo 3 ngày."

Sau:

```
Báo cáo khảo sát nhiệt độ phòng máy — Công ty A

1. Mục đích và phạm vi
Ghi nhận nhiệt độ phòng máy trong 3 ngày.

2. Phương pháp
Đo nhiệt độ phòng máy trong 3 ngày; thiết bị đo, số điểm đo và chu kỳ đo chưa có trong nguồn (cần xác nhận).

3. Kết quả
Nhiệt độ đo được tóm tắt như sau.

| Chỉ tiêu | Giá trị |
|---|---|
| Trung bình | 24,5 °C |
| Cao nhất | 27,1 °C (14:30) |

Nhận xét: nhiệt độ trung bình là 24,5 °C, cao nhất 27,1 °C lúc 14:30. Ý kiến "hơi nóng" của chị Lan là nhận định cá nhân, chưa có ngưỡng so sánh.

4. Điều kiện
Chỉ đo trong 3 ngày; cần tiếp tục kiểm chứng trên khoảng thời gian dài hơn.

5. Kết luận chung
Số liệu 3 ngày chưa đủ để kết luận phòng máy quá nóng.
Định hướng: mua thêm điều hòa là đề xuất, chưa phải quyết định; cần tiếp tục kiểm chứng trên khoảng thời gian dài hơn.
```

Vì sao: tách số đo khỏi ý kiến, giữ giới hạn "chỉ đo 3 ngày", đề xuất không thành quyết định; giọng trung tính, tiêu đề dạng danh từ, không dấu chấm cuối.

## 17. Tin nhắn ngắn không cần cấu trúc báo cáo (VI · Polish)

Trước: "Chị Lan ơi, em gửi chị file kiểm kê rồi nhé, chị xem giúp em xem số lượng ở dòng 5 có đúng chưa ạ, em cảm ơn chị nhiều."

Sau: "Chị Lan ơi, em đã gửi file kiểm kê. Chị kiểm tra giúp em số lượng ở dòng 5 nhé. Em cảm ơn chị."

Sai: tiêu đề "Báo cáo kiểm kê", các mục "Mục đích / Phương pháp / Kết quả".

Vì sao: một tin nhắn hay ghi chú nội bộ không cần khung báo cáo; chỉ gọn lại câu chữ, giữ lời hỏi và lịch sự.
