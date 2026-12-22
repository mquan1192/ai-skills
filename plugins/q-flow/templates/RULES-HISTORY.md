# Lịch sử quy tắc — nguồn gốc các quy tắc của dự án

Không tự nạp. Chỉ đọc khi cần biết ai quyết một quy tắc, khi nào, theo yêu cầu nào. Quy tắc đang chạy nằm ở tệp quy tắc chính (`CLAUDE.md` hoặc tương đương) và các skill; tệp này chỉ giữ lịch sử. Chế độ multi: chỉ phiên làm bước DOCS ghi.

## Cách ghi

- Mỗi quyết định một dòng, thêm vào cuối; dòng cũ không sửa, không viết lại.
- Dạng dòng: `- <dd/mm/yyyy> <ai quyết>: "<câu nguyên văn>" → <quy tắc mới, tóm tắt> (<mã yêu cầu / thẻ>)`
- Quyết định đến từ một câu hỏi có phương án: thêm `Đã loại: <phương án> (<lý do ngắn>)`.
- Quyết định thay một quyết định cũ: thêm `Thay cho: <quy tắc / mã yêu cầu cũ>`. Quyết định đã duyệt không sửa; quyết định sau thay nó bằng dòng mới.

## Dòng mẫu

- 01/01/2030 người duyệt: "Mẫu — chọn A" → báo cáo gom mỗi giờ thay cho 3 lần / ngày (TASK-20300101-01). Đã loại: B (quá nhiều tin nhắn). Thay cho: dòng 01/12/2029 "báo cáo 3 lần / ngày".

## Lịch sử

- <dd/mm/yyyy> <ai quyết>: "<câu nguyên văn>" → <quy tắc> (<mã>)
