# Ví dụ trước / sau (ví dụ 10–14)

Phần của before-after-examples.md (tách thành 6 file: examples-1-9.md, examples-10-14.md, examples-15-17.md, examples-18-23.md, examples-24-27.md, examples-28-31.md).

Các cặp sửa tốt và sửa sai, mỗi cặp có lý do trong một dòng. Mọi ví dụ đều là nội dung bịa, trung tính (Công ty A, máy quét M1, phần mềm Lịch kho, chị Lan …); tên trong ví dụ chỉ là dữ liệu minh họa, không phải quy tắc. Mỗi ví dụ nêu điều nó dạy và chế độ áp dụng. Quy tắc gốc: W-1 … W-5 ở `style-guide-general.md` và `style-guide-vi.md`; W-6, W-7 ở cổng tự soát của `SKILL.md`.

## 10. Số 0 khác không có dữ liệu (EN · KPI)

Before: "Defects found: 0. Retests: (blank). Coverage: not measured yet."

Good: "Defects found: 0 (none). Retests: no data. Coverage: not measured yet."

Bad: "Defects found: 0. Retests: 0. Coverage: 0%."

Why: 0 = really zero; blank = no data; "not measured yet" = no result. Never swap one for another.

## 11. Viết tắt với người đọc ngoài nhóm (VI · Restructure)

Trước: "TC-12 NG trên STG, đã báo QA. Chi tiết hỏi chị Hoa."

Sau: "Ca kiểm thử TC-12 không đạt trên môi trường STG (cần xác nhận dạng đầy đủ của STG); đã báo bộ phận kiểm thử. Cần xác nhận: dạng đầy đủ của STG — chị Hoa trả lời."

Vì sao: viết tắt phổ biến (TC, NG) được mở ra; viết tắt riêng của nhóm mà nguồn không định nghĩa thì không đoán, đánh dấu và hỏi một lần.

## 12. Câu chung chung → cơ chế và số liệu (VI · Polish; W-1, W-3, W-4)

Trước: "Giải pháp mới không chỉ nhanh mà còn ổn định, đóng vai trò quan trọng trong việc nâng cao hiệu quả vận hành. Có thể nói rằng đây là một bước tiến đáng kể."

Sau (nguồn có số): "Giải pháp mới tra cứu từ chỉ mục thay vì quét toàn bộ bảng; thời gian tra cứu giảm từ 2,1 giây xuống 0,4 giây (50 lần chạy)."

Sau (nguồn không có số): "Giải pháp mới tra cứu từ chỉ mục thay vì quét toàn bộ bảng. Chưa đo thời gian." — và đánh dấu từ "ổn định", "đáng kể" là chưa có số đo, không tự bịa số.

Vì sao: câu đúng ở mọi dự án thì không nói gì (W-1); "không chỉ … mà còn …", "đóng vai trò", "có thể nói rằng" chỉ là đệm (W-3); từ mơ hồ cần số hoặc "chưa đo" (W-4).

## 13. Một bước không quyết định điều gì (VI · Restructure; W-5)

Trước (ghi chú đi kèm: chị Lan nắm phần ngoại lệ; khi số lượng nhập lớn hơn tồn kho, hệ thống báo lỗi E-12): "Bước 4: Xử lý các trường hợp ngoại lệ. Bước 5: Sẽ xem xét sau."

Sau:

```
Bước 4: Nếu số lượng nhập lớn hơn tồn kho, hệ thống báo lỗi E-12.
Bước 5: Cần xác nhận: cách xử lý sau lỗi E-12 — chị Lan trả lời.
```

Vì sao: "ngoại lệ" nào, ai làm gì? Chỉ nêu điều nguồn nói (lỗi E-12, chị Lan); phần nguồn không nói thì thành câu hỏi mở kèm người trả lời, không bịa cách xử lý, chủ trách nhiệm hay hạn.

## 14. Một tên, các số khớp nhau (VI · Polish; W-2, W-6)

Trước: "Gói cập nhật gồm 12 mục. Sau khi cài bản cập nhật, bạn khởi động lại. Tệp gửi lên có 11 mục được áp dụng."

Sau: "Gói cập nhật gồm 12 mục. Sau khi cài gói cập nhật, khởi động lại. Nguồn nêu 11 mục được áp dụng, lệch với 12 mục của gói — cần xác nhận mục còn lại."

Vì sao: một vật một tên (W-2: "gói cập nhật" không đổi thành "bản cập nhật", "tệp gửi lên"); số trong văn bản phải khớp nhau (W-6); chênh 12 và 11 thì nêu rõ, không tự làm tròn cho khớp.
