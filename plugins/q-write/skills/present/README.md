Tiếng Việt · [English](README.en.md)

# present: dựng mạch bài thuyết trình, nội dung slide và lời nói

Gói `writing-style` · có từ phiên bản 3.0.1 · skill do mô hình tự gọi hoặc người dùng gõ · chạy như nhau ở `solo` và `team`

## 1. Skill làm gì, khi nào dùng

`present` biến tài liệu nguồn thành một bài nói người nghe theo được: một ý chính, mỗi slide một tiêu đề nêu kết luận,
nội dung slide và lời người nói (speaker notes). Skill chỉ lo lời và thứ tự. Dựng file slide (HTML 16:9, PDF) là việc
của skill `q-design:deck`; skill đó đọc file storyline do `present` ghi.

**Dùng khi** cần dàn ý slide, nội dung từng slide, lời nói kèm thời lượng, hoặc soát một dàn ý có sẵn. Ví dụ (từ
`evals/present.triggers.json`):

- "Từ file kết quả kiểm thử này, dựng giúp mạch bài thuyết trình 15 phút cho buổi họp với khách, mỗi slide một kết luận."
- "Write speaker notes for each slide of my project status presentation."
- "進捗報告プレゼンの各スライドにスピーカーノート（発表原稿）を付けてください。"

**Không dùng khi** chỉ cần dựng file HTML / PDF từ storyline có sẵn (`q-design:deck`), sửa câu chữ một đoạn
(`q-write:edit`) hoặc viết báo cáo (`q-write:report`).

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:present outline \| slides \| notes \| audit [file]` |

## 2. Cách hoạt động

1. Hỏi phần còn thiếu: người nghe, mục đích, thời lượng, ngôn ngữ, nguồn.
2. Viết ý chính một câu, rồi 2–4 ý hỗ trợ cùng loại, không chồng nhau, theo một thứ tự.
3. Mỗi slide một ý; tiêu đề là kết luận; thân slide chứng minh tiêu đề.
4. Viết lời nói cho từng slide, khớp thời lượng.
5. Ghi file storyline theo khuôn cố định, chạy `storyline_check.py`, rồi bàn giao.

Chỉ đọc file tham chiếu của chế độ đã chọn: `storyline.md`, `headlines.md`, `storyline-file.md`, `speaker-notes.md`,
`audit.md` (mỗi file dưới 8 KB).

## 3. Kiểm bằng máy

`scripts/storyline_check.py` (thư viện chuẩn Python, không mạng, không ghi file) kiểm 14 luật S01–S14: thiếu slide,
thiếu tiêu đề, tiêu đề chỉ là nhãn chủ đề, tiêu đề quá dài, thiếu lời nói, quá 6 gạch đầu dòng, còn chỗ trống (TODO),
lời nói dài hơn thời lượng, in nhãn phương pháp (SCQA) lên slide, đánh số slide sai, trùng tiêu đề, slide có số liệu mà
thiếu `Source:`, số thay đổi không có mốc so sánh (ý từ unslop, CC BY 4.0). Mã thoát 1 khi có FAIL.

## 4. Kiểm thử

- `python -I -B tests/test_present.py`: frontmatter, file tham chiếu, quy tắc, khuôn file khớp với script, từng luật.
- `python -I -B tests/red_proof_storyline_check.py`: 9 bản đột biến của script, mỗi bản phải làm test FAIL.

## 5. Nguồn

Một phần `storyline.md`, `headlines.md`, `audit.md` chuyển thể từ tyroneross/pyramid-principle (Apache-2.0), có ghi công
trong THIRD-PARTY-NOTICES của gói.
