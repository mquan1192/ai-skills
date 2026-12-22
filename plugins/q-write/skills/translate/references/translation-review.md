# Soát bản dịch có sẵn (`review`)

Đọc khi người dùng nhờ soát một bản dịch với nguồn của nó. Chỉ nêu lỗi và cách sửa, không dịch lại. Cách dịch đúng của từng loại chữ vẫn ở `translation-check.md`, `translation-tone.md`, `ui-text.md`.

## 1. Thứ tự soát

1. Đủ: mọi câu, hàng bảng, ô, ghi chú của nguồn đều có trong bản dịch; bản dịch không thêm gì.
2. Con số, ngày, đơn vị, phủ định, điều kiện, ai làm việc gì.
3. Thuật ngữ: theo glossary, một từ cho một khái niệm.
4. Xưng hô, kính ngữ, văn thể.
5. Câu văn đọc có tự nhiên ở ngôn ngữ đích không.

Ba bước đầu làm riêng, đặt nguồn cạnh bản dịch. Bản dịch đọc trôi chảy hay che mất câu bị thiếu và con số sai.

## 2. Loại lỗi

| Loại | Gồm |
|---|---|
| Accuracy | sai nghĩa, thiếu, thừa, còn chữ chưa dịch |
| Terminology | khác glossary, hai từ cho một khái niệm |
| Register | văn thể, xưng hô, kính ngữ sai quan hệ |
| Locale | dạng số, ngày, đơn vị, dấu câu của ngôn ngữ đích |
| Fluency | ngữ pháp, chính tả, câu dịch từng chữ |
| Style | trái quy ước viết của dự án hoặc của tài liệu |

## 3. Mức lỗi

| Mức | Khi nào |
|---|---|
| Critical | Người đọc sẽ làm sai: số tiền, ngày, nghĩa vụ, phủ định, người chịu trách nhiệm |
| Major | Nghĩa bị đổi hoặc mất, nhưng chưa dẫn tới việc làm sai ở trên |
| Minor | Người đọc vẫn hiểu đúng; chữ chưa tự nhiên hoặc chưa nhất quán |

Mức tính theo hậu quả với người đọc, không theo loại lỗi: một dấu phẩy thập phân sai chỗ trong số tiền là Critical. Cách viết khác mà cả hai đều đúng thì không phải lỗi.

## 4. Kết quả

- Dòng đầu: số lỗi theo từng mức và một kết luận: dùng được ngay, dùng được sau khi sửa, hoặc cần dịch lại. Còn một lỗi Critical thì không ghi "dùng được ngay".
- Mỗi lỗi: vị trí, loại, mức, câu nguồn, câu dịch, sai ở đâu, cách sửa. Xếp từ Critical xuống.
- Một lỗi lặp lại nhiều nơi ghi một lần, kèm danh sách vị trí.
- Chỗ nguồn mơ hồ ghi vào phần cần xác nhận, không tính là lỗi của bản dịch.
- Ghi phần nào đã soát, phần nào chưa, và kết quả các lệnh kiểm máy.
