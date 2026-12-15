Tiếng Việt · [English](README.en.md)

# glossary: bảng thuật ngữ cho việc viết và dịch

Gói `writing-style` · có từ phiên bản 3.0.1 · skill do mô hình tự gọi hoặc người dùng gõ · chạy như nhau ở `solo` và
`team`

## 1. Skill làm gì, khi nào dùng

`glossary` lập, cập nhật và soát bảng thuật ngữ Việt, Nhật, Anh của dự án (file khóa `glossary` của
`.writing-style/style.config.json` trỏ tới): một khái niệm một từ, từ giữ nguyên, từ cần tránh. Skill tìm từ ứng viên
trong tài liệu và kiểm bản dịch theo bảng; chọn từ cuối cùng là việc của người dùng.

**Dùng khi** lập bảng thuật ngữ mới, thêm hay đổi một thuật ngữ, soát file bảng, hoặc kiểm một bản dịch có dùng đúng
thuật ngữ không. Ví dụ (từ `evals/glossary.triggers.json`):

- "Lập bảng thuật ngữ Nhật – Việt – Anh từ bộ tài liệu đặc tả này."
- "Check that this translation uses the terms in our glossary.md."
- "この仕様書から用語集の候補を抜き出してください。"

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:glossary build \| update \| lint \| apply [file]` |

## 2. Cách hoạt động

1. Tìm file bảng thuật ngữ; chưa có thì đề xuất `glossary.md` và các cột (`format.md`).
2. Tìm từ ứng viên bằng `extract`, đọc trong ngữ cảnh, chọn một từ cho mỗi khái niệm theo `terms.md`.
3. Đánh dấu từ giữ nguyên (`=`) và từ cần tránh (`avoid`); đổi từ đang dùng thì liệt kê file bị ảnh hưởng và hỏi.
4. Chạy `glossary_check.py lint`, trả các hàng đã đổi và câu hỏi cho người dùng.

## 3. Kiểm bằng máy

`scripts/glossary_check.py` (thư viện chuẩn Python, không mạng, không ghi file) có 3 lệnh: `lint` kiểm file bảng
(G01–G07: cột, một từ khóa hai hàng, từ đồng nghĩa, ô trống, NFC, `avoid` sai, khoảng trắng); `apply` kiểm bản dịch (mã A01 từ
đích thiếu, A02 dùng từ cần tránh); `extract` liệt kê từ ứng viên (katakana, viết tắt, CamelCase, cụm viết hoa).

## 4. Kiểm thử

- `python -I -B tests/test_glossary.py`: frontmatter, file tham chiếu, quy tắc, từng luật của script.
- `python -I -B tests/red_proof_glossary_check.py`: các bản đột biến của script, mỗi bản phải làm test FAIL.
