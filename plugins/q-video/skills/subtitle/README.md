Tiếng Việt · [English](README.en.md)

# subtitle: làm và kiểm phụ đề SRT / VTT

Gói `q-video` · có từ phiên bản 3.1.0 · chỉ chạy khi người dùng gõ lệnh · gói tắt mặc định

## 1. Skill làm gì, khi nào dùng

`subtitle` làm phụ đề từ bản ghi lời, storyboard hoặc bản dịch, và kiểm file SRT / WebVTT trước khi đưa vào video: thời gian, số dòng, độ dài dòng, tốc độ đọc, dạng Unicode. Viết kịch bản là việc của `script`.

**Dùng khi** cần tạo phụ đề tiếng Việt, Anh, Nhật hoặc soát một file phụ đề có sẵn. Ví dụ (từ `evals/subtitle.triggers.json`):

- "Soát file phụ đề SRT này: có dòng nào quá dài hoặc đọc quá nhanh không?"
- "Check this SRT file for overlapping cues and lines that are too long."

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-video@qkit`) | `/q-video:subtitle [file phụ đề hoặc bản ghi] [--lang vi\|en\|ja]` |

## 2. Cách hoạt động

1. Hỏi ngôn ngữ, định dạng, nguồn thời gian (không đoán thời gian).
2. Chia cue 1–7 giây, tối đa 2 dòng, ngắt dòng ở ranh giới cụm từ.
3. Ghi file UTF-8, chạy `q video srt-check`, sửa mọi FAIL, bàn giao.
4. Khi được nhờ: gắn file vào video thành phụ đề bật tắt được, hoặc gắn cứng vào hình (`references/burn-in.md`).

## 3. Kiểm bằng máy

`q video srt-check` (không mạng; chỉ ghi file khi có `--out FILE`) kiểm 11 mã T01–T11: số thứ tự, thời gian, chồng cue, độ dài cue, số dòng, độ dài dòng (EN 42, VI 42, JA 16 ký tự), NFC; tốc độ đọc (EN và VI 17 ký tự/giây, JA 4–8), cue chồng nhau ở VTT và dấu đứng sai đầu dòng tiếng Nhật chỉ là CHECK. Mã thoát 1 khi có FAIL.

## 4. Kiểm thử

Các file này kiểm bản Python trước đây của các lệnh.

- `python -I -B tests/test_subtitle.py`: từng mã của script, cả SRT lẫn VTT.
- `python -I -B tests/red_proof_srt_check.py`: các bản đột biến của script, mỗi bản phải làm test FAIL.
