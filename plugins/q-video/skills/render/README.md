Tiếng Việt · [English](README.en.md)

# render: dựng video từ cảnh HTML

Gói `q-video` · có từ phiên bản 3.1.0 · chỉ chạy khi người dùng gõ lệnh · gói tắt mặc định

## 1. Skill làm gì, khi nào dùng

`render` dựng video ngắn từ các trang HTML: mỗi cảnh tự vẽ theo thời gian trong URL (`?t=giây`), Edge hoặc Chrome đã cài chụp từng khung hình PNG, ffmpeg ghép thành MP4. Kế hoạch được in trước, chỉ chạy khi có `--run`. Nội dung cảnh do `script` viết; cắt clip có sẵn là `cut`.

**Dùng khi** cần tiêu đề động, video giải thích, biểu đồ chuyển động làm bằng HTML / CSS / JS. Ví dụ (từ `evals/render.triggers.json`):

- "Dựng video 5 giây từ trang HTML này: chụp từng khung hình rồi mã hóa MP4 bằng ffmpeg."
- "Render these HTML scenes to frames with headless Chrome and encode an MP4."

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-video@qkit`) | `/q-video:render [scene.html ...] [--duration S] [--fps N] [--run]` |

## 2. Cách hoạt động

1. Hỏi kích thước (mặc định 1280x720), fps, thời lượng từng cảnh, file âm thanh nếu có.
2. Mỗi cảnh là một file HTML theo `references/scene-contract.md`: đọc `?t=`, không gọi mạng. CSS animation và GSAP chạy theo thời gian đó.
3. `q video render-plan` in số khung hình và các lệnh; có `--run` mới chụp và mã hóa. Không tìm thấy Edge hoặc Chrome thì thoát với mã 3 và hướng dẫn.

## 3. Kiểm bằng máy

`q video render-plan` kiểm cảnh: đọc được (R01), không gọi địa chỉ mạng (R03), có đọc thời gian (R04), có ffmpeg (R05). Mã thoát: 0 xong, 1 lỗi cảnh hoặc lệnh, 2 tham số sai, thiếu ffmpeg hoặc thiếu file âm thanh, 3 không có trình duyệt.

## 4. Kiểm thử

Các file này kiểm bản Python trước đây của các lệnh.

- `python -I -B tests/test_render.py`: không cần trình duyệt thật (giả đường dẫn); một ca thử nhanh dựng 1 giây khi có Edge hoặc Chrome và ffmpeg, không có thì bỏ qua.
- `python -I -B tests/red_proof_render_plan.py`: các bản đột biến của script, kể cả nhánh mã thoát 3.
