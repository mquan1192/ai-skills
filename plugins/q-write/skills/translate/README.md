Tiếng Việt · [English](README.en.md)

# translate: dịch Việt, Nhật, Anh

Gói `writing-style` · có từ phiên bản 3.0.1 (trước đó là chế độ Translate của `check`) · skill do mô hình tự gọi hoặc
người dùng gõ · chạy như nhau ở `solo` và `team`

## 1. Skill làm gì, khi nào dùng

`translate` dịch câu, thư, tin chat hoặc cả file giữa tiếng Việt, Nhật, Anh: giữ nghĩa, mức chắc chắn, mức lịch sự,
thuật ngữ theo glossary; giữ cấu trúc, code, liên kết. Sửa câu chữ của văn bản nguồn là việc của `check`; viết mail
mới là việc của `mail`; lập bảng thuật ngữ là việc của `glossary`.

**Dùng khi** cần dịch một đoạn, một thư, một file hoặc soát một bản dịch có sẵn. Ví dụ (từ
`evals/translate.triggers.json`):

- "Dịch cả file docs/huong-dan-cai-dat.docx sang tiếng Nhật, giữ nguyên các bảng và câu lệnh."
- "Translate this README intro into Japanese, natural tone, keep the technical terms in English."
- "このリリースノートを英語に翻訳してください。"

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:translate passage \| file \| review [văn bản hoặc file] --to vi\|ja\|en` |

## 2. Cách hoạt động

1. Chốt ngôn ngữ nguồn, ngôn ngữ đích, người đọc, quan hệ hai bên; đọc hết nguồn trước câu đầu.
2. Lấy thuật ngữ từ glossary của dự án, liệt kê những gì phải giữ (số, ngày, tên, trạng thái).
3. Dịch theo `translation-tone.md`; văn bản dài dịch 3 lượt (nháp, so nguồn, chỉnh văn).
4. Tự soát theo `translation-check.md` § 7, chạy script kiểm, báo điểm cần xác nhận.

File tham chiếu: `translation-tone.md`, `translation-check.md`, `translate-file.md` (chuyển từ `check`), `ui-text.md`
(chữ giao diện, dấu câu tiếng Nhật). Quy tắc văn phong của từng ngôn ngữ vẫn đọc từ `check`.

## 3. Kiểm bằng máy

`scripts/translate_check.py` (thư viện chuẩn Python, không mạng, không ghi file) so bản dịch với nguồn theo 10 luật
T01–T10: tiêu đề, khối code, bảng, liên kết, code trong dòng (FAIL); số mục danh sách, chữ ngôn ngữ nguồn còn sót, dấu
`[??` chưa xử lý, dấu câu nửa khổ trong tiếng Nhật, bản dịch ngắn bất thường (CHECK). Số, ngày, tên do `fact_check.py`
của `check` kiểm; thuật ngữ do `glossary_check.py apply` của `glossary` kiểm.

## 4. Kiểm thử

- `python -I -B tests/test_translate.py`: frontmatter, file tham chiếu, quy tắc, từng luật của script.
- `python -I -B tests/red_proof_translate_check.py`: các bản đột biến của script, mỗi bản phải làm test FAIL.
