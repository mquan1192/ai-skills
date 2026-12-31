Tiếng Việt · [English](README.en.md)

# translate: dịch Việt, Nhật, Anh

Gói `q-write` · có từ phiên bản 3.0.1 (trước đó là chế độ Translate của `check`) · skill do mô hình tự gọi hoặc
người dùng gõ · chạy như nhau ở `solo` và `multi`

## 1. Skill làm gì, khi nào dùng

`translate` dịch câu, thư, tin chat hoặc cả file giữa tiếng Việt, Nhật, Anh: giữ nghĩa, mức chắc chắn, mức lịch sự,
thuật ngữ theo glossary; giữ cấu trúc, code, liên kết. Sửa câu chữ của văn bản nguồn là việc của `edit`; viết mail
mới là việc của `mail`; lập bảng thuật ngữ là việc của `glossary`.

**Dùng khi** cần dịch một đoạn, một thư, một file hoặc soát một bản dịch có sẵn. Ví dụ (từ
`evals/translate.triggers.json`):

- "Dịch cả file docs/huong-dan-cai-dat.docx sang tiếng Nhật, giữ nguyên các bảng và câu lệnh."
- "Translate the getting-started section of our docs into Japanese; keep product names and commands in English."
- "このリリースノートを英語に翻訳してください。"

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:translate passage \| file \| review [văn bản hoặc file] --to vi\|ja\|en` |

## 2. Cách hoạt động

1. Chốt ngôn ngữ nguồn, ngôn ngữ đích, người đọc, quan hệ hai bên; đọc hết nguồn trước câu đầu.
2. Lấy thuật ngữ từ glossary của dự án, liệt kê những gì phải giữ (số, ngày, tên, trạng thái).
3. Dịch theo `translation-tone.md`; văn bản dài dịch 3 lượt (nháp, so nguồn, chỉnh văn).
4. Tự soát theo `translation-check.md` § 7, chạy lệnh kiểm, báo điểm cần xác nhận.

Chế độ `review` soát bản dịch có sẵn theo `translation-review.md`, không dịch lại: mỗi lỗi có vị trí, loại, cách sửa và một
trong ba mức Critical, Major, Minor (tính theo hậu quả với người đọc); dòng đầu nói bản dịch có dùng được ngay không.

File tham chiếu: `translation-tone.md`, `translation-check.md`, `translate-file.md` (chuyển từ skill cũ `check`), `translation-review.md`
(soát bản dịch có sẵn), `ui-text.md` (chữ giao diện, dấu câu tiếng Nhật). Quy tắc văn phong của từng ngôn ngữ đọc từ `edit`.

## 3. Kiểm bằng máy

`q write translate-check` (chạy trên máy, không ghi file) so bản dịch với nguồn (Markdown, văn bản thường, `.docx`) theo 12 luật
T01–T12: tiêu đề, khối code, bảng, liên kết, code trong dòng (FAIL); số mục danh sách, chữ ngôn ngữ nguồn còn sót, dấu
`[??` chưa xử lý, dấu câu nửa khổ trong tiếng Nhật, bản dịch ngắn bất thường, đoạn tiếng Anh còn sót T07b, ô bảng trống mà nguồn có chữ T12 (CHECK); đoạn văn bị thiếu trong một mục T11 (CHECK khi thiếu vừa phải, FAIL khi mất cả mục hoặc gần hết). Số, ngày, mã do `q write fact-check`
của `edit` kiểm (tên: xem bằng mắt): mã thoát 0, hoặc mỗi dòng còn lại được giải thích là giá trị bằng nhau (`三百 = 300`); thuật ngữ do `q write glossary-check apply` của `glossary` kiểm; file `.pptx` đã dịch do `q write pptx-check` kiểm.

## 4. Kiểm thử

- `cargo test --locked -p qwrite --test translate_check` (trong `rust/`): từng luật của lệnh.
