Tiếng Việt · [English](README.en.md)

# mail: mail và tin chat công việc

Gói `q-write` · có từ phiên bản 3.0.1 · skill do mô hình tự gọi hoặc người dùng gõ · chạy như nhau ở `solo` và
`team`

## 1. Skill làm gì, khi nào dùng

`mail` viết, trả lời hoặc soát mail và tin chat công việc bằng tiếng Việt, Nhật, Anh: tiêu đề rõ, mục đích và việc nhờ
đặt trước, xưng hô và kính ngữ đúng quan hệ, không thêm điều ghi chú không có. Skill không tự gửi gì.

**Dùng khi** soạn mail nhờ việc, báo cáo, thông báo, xin lỗi, từ chối, nhắc việc, trả lời một luồng, hoặc viết tin chat.
Ví dụ (từ `evals/mail.triggers.json`):

- "Viết mail nhờ anh Nam duyệt báo cáo kiểm thử trước thứ Sáu, giọng lịch sự nhưng ngắn."
- "Draft a reply to this customer email declining the extra feature for this release, and offer the next one."
- "取引先へ納期延長をお願いするメールを書いてください。"

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:mail write \| reply \| chat \| check [ghi chú hoặc file] --lang vi\|ja\|en` |

## 2. Cách hoạt động

1. Chốt người đọc, quan hệ, mục đích, kênh (mail hay chat), việc nhờ và hạn.
2. Liệt kê những gì phải giữ: tên, ngày, số, tên file, quyết định, điểm còn mở.
3. Viết theo khung (`frame.md`) và file ngôn ngữ (`vi.md`, `ja.md`, `en.md`): mục đích và việc nhờ ở đầu.
4. Chạy `q write mail-lint`, rồi trả tin sẵn để dán kèm danh sách điểm cần xác nhận.

Loại `check` liệt kê lỗi và cách sửa, không viết lại; bạn nhờ sửa luôn ("sửa giúp") thì có thêm bản đã sửa sau danh sách.
Mức trang trọng theo quan hệ nằm ở `frame.md` § 7; kính ngữ tiếng Nhật theo 「敬語の指針」 (2007).

## 3. Kiểm bằng máy

`q write mail-lint` (chạy trên máy, không ghi file) kiểm 12 luật M01–M12: thiếu tiêu đề, còn
chỗ trống (FAIL); tiêu đề dài, thiếu lời chào hoặc lời kết, nhắc file đính kèm, dấu chấm than, số thay đổi không có mốc
so sánh, lẫn です・ます với である, chat tiếng Nhật quá nhiều kính ngữ, chat quá dài, ngày đọc được hai cách (CHECK). Với `--lang ja` có thêm
`JAK001`: kính ngữ dùng sai hay gặp, như 二重敬語 (CHECK).

## 4. Kiểm thử

- `python -I -B tests/test_mail.py`: frontmatter, file tham chiếu, quy tắc.
- `cargo test --locked -p qwrite --test mail_lint` (trong `rust/`): từng luật của lệnh.
