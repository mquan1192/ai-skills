Tiếng Việt · [English](README.en.md)

# script: kịch bản và storyboard video

Gói `q-video` · có từ phiên bản 3.1.0 · chỉ chạy khi người dùng gõ lệnh · gói tắt mặc định

## 1. Skill làm gì, khi nào dùng

`script` biến chủ đề, ghi chú hoặc tài liệu thành storyboard: mỗi cảnh có thời lượng, lời dẫn, chữ trên màn hình và hình ảnh. Cắt clip có sẵn là việc của `cut`, phụ đề là `subtitle`, dựng cảnh HTML thành video là `render`.

**Dùng khi** cần kịch bản video giới thiệu, hướng dẫn, teaser, hoặc soát một storyboard có sẵn. Ví dụ (từ `evals/script.triggers.json`):

- "Viết kịch bản video hướng dẫn dài 60 giây từ ghi chú này, chia cảnh, có lời dẫn và chữ trên màn hình."
- "Write a 30-second teaser script with scenes, narration and on-screen text."

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-video@qkit`) | `/q-video:script [chủ đề hoặc file] [--lang vi\|en\|ja] [--length 60s]` |

## 2. Cách hoạt động

1. Hỏi phần còn thiếu: người xem, mục đích, độ dài, ngôn ngữ, tư liệu có sẵn.
2. Viết một câu thông điệp, rồi chia cảnh: mở đầu thu hút, mỗi cảnh một ý, kết bằng việc cần làm.
3. Ghi file Markdown theo `references/storyboard-format.md`, chạy `q video storyboard-check`, bàn giao.

## 3. Kiểm bằng máy

`q video storyboard-check` (không mạng; chỉ ghi file khi có `--out FILE`) kiểm 6 mã S01–S06: số cảnh, thời lượng, lời dẫn, tổng so với mục tiêu và thời gian đọc ước tính (EN 150 từ, VI 160 âm tiết, JA 300 chữ mỗi phút; chỉ là ước tính). Mã thoát 1 khi có FAIL.

## 4. Kiểm thử

Các file này kiểm bản Python trước đây của các lệnh.

- `python -I -B tests/test_script.py`: checker và cấu trúc cả gói.
- `python -I -B tests/red_proof_storyboard_check.py`: các bản đột biến của script, mỗi bản phải làm test FAIL.
