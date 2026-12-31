Tiếng Việt · [English](README.en.md)

# present: mạch bài thuyết trình, nội dung slide, lời nói, câu hỏi sẽ gặp

Gói `q-write` · có từ phiên bản 3.0.1 · skill do mô hình tự gọi hoặc người dùng gõ · chạy như nhau ở `solo` và `multi`

## 1. Skill làm gì, khi nào dùng

`present` biến tài liệu nguồn thành một bài nói người nghe theo được: một ý chính, mỗi slide một tiêu đề nêu kết luận,
nội dung slide và lời người nói (speaker notes). Skill chỉ lo lời và thứ tự. Dựng file slide (HTML 16:9, PDF) là việc
của skill `q-design:deck`; skill đó đọc file storyline do `present` ghi. Bài nói không có slide cũng làm được: báo cáo
miệng, lời đi kèm một báo cáo phát tay, đoạn mở đầu, lời kết.

**Dùng khi** cần dàn ý slide, nội dung từng slide, lời nói kèm thời lượng, hoặc soát một dàn ý có sẵn. Ví dụ (từ
`evals/present.triggers.json`):

- "Từ file kết quả kiểm thử này, dựng giúp mạch bài thuyết trình 15 phút cho buổi họp với khách, mỗi slide một kết luận."
- "Write speaker notes for each slide of my project status presentation."
- "Mai mình báo cáo miệng 3 phút với giám đốc, không có slide. Viết lời nói từ ghi chú này giúp mình."
- "進捗報告プレゼンの各スライドにスピーカーノート（発表原稿）を付けてください。"

**Không dùng khi** chỉ cần dựng file HTML / PDF từ storyline có sẵn (`q-design:deck`), sửa câu chữ một đoạn
(`q-write:edit`) hoặc viết báo cáo (`q-write:report`).

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:present outline \| slides \| notes \| talk \| questions \| audit [file] [--minutes N]` |

## 2. Cách hoạt động

1. Hỏi phần còn thiếu: người nghe, mục đích, thời lượng, ngôn ngữ, nguồn.
2. Viết ý chính một câu, rồi 2–4 ý hỗ trợ cùng loại, không chồng nhau, theo một thứ tự.
3. Mỗi slide một ý; tiêu đề là kết luận; thân slide chứng minh tiêu đề.
4. Viết lời nói cho từng slide, khớp thời lượng.
5. Ghi file storyline theo khuôn cố định, chạy `q write storyline-check`, rồi bàn giao.

`talk` và `questions` đi đường ngắn hơn: chọn vài sự kiện người nghe cần để quyết, viết lời nói đúng thời lượng
(`talk.md`), hoặc lập các câu hỏi khó nhất kèm câu trả lời lấy từ nguồn (`questions.md`). Nguồn không có câu trả lời thì
nói rõ là chưa có, không bịa.

Chỉ đọc file tham chiếu của chế độ đã chọn: `storyline.md`, `headlines.md`, `storyline-file.md`, `speaker-notes.md`,
`audit.md`, `talk.md`, `questions.md` (mỗi file dưới 8 KB).

## 3. Kiểm bằng máy

`q write storyline-check` (chạy trên máy, không ghi file) kiểm 14 luật S01–S14: thiếu slide,
thiếu tiêu đề, tiêu đề chỉ là nhãn chủ đề, tiêu đề quá dài, thiếu lời nói, quá 6 gạch đầu dòng, còn chỗ trống (TODO),
lời nói dài hơn thời lượng, in nhãn phương pháp (SCQA) lên slide, đánh số slide sai, trùng tiêu đề, `Role:` lạ, slide có số liệu mà
thiếu `Source:`, số thay đổi không có mốc so sánh (ý từ unslop, CC BY 4.0). Mã thoát 1 khi có FAIL.

`q write length-check` đếm số chữ và ước lượng thời gian nói (số được tính theo cách đọc), chỉ ra chỗ không đọc thành lời
được, câu quá dài, câu có hơn ba con số: luật N00–N06. Tốc độ 150 từ (Việt), 130 từ (Anh), 300 ký tự (Nhật) mỗi phút là ước
lượng; người nói nhanh hay chậm hơn thì tự tính lại.

## 4. Kiểm thử

- `cargo test --locked -p qwrite --test storyline_check` (trong `rust/`): từng luật của lệnh; `--test length_check` cho lệnh đo độ dài.

## 5. Nguồn

Một phần `storyline.md`, `headlines.md`, `audit.md` chuyển thể từ tyroneross/pyramid-principle (Apache-2.0), có ghi công
trong THIRD-PARTY-NOTICES của gói.
