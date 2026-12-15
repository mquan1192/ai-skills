Tiếng Việt · [English](README.en.md)

# cut: cắt và ghép clip có sẵn bằng ffmpeg

Gói `q-video` · có từ phiên bản 3.0.1 · skill do mô hình tự gọi hoặc người dùng gõ · gói tắt mặc định

## 1. Skill làm gì, khi nào dùng

`cut` biến "giữ 0:05 đến 0:12 của clip A, rồi 1:00 đến 1:30 của clip B" thành danh sách cắt đã kiểm và các lệnh ffmpeg. Lệnh được in ra trước; chỉ chạy khi có `--run`. Viết kế hoạch video mới là việc của `script`.

**Dùng khi** cần cắt một đoạn, giữ vài đoạn rồi ghép, hoặc kiểm danh sách mốc vào / ra. Ví dụ (từ `evals/cut.triggers.json`):

- "Cắt clip phỏng vấn.mp4 từ 00:05 đến 00:42 rồi ghép với phần mở đầu, dùng ffmpeg."
- "Trim this recording to the parts I list and join them into one file."

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-video@qkit`) | `/q-video:cut [file danh sách cắt hoặc clip] [--copy] [--run]` |

## 2. Cách hoạt động

1. Hỏi file nguồn, đoạn cần giữ, cắt đúng khung hình hay cắt nhanh, nơi ghi kết quả.
2. Ghi danh sách cắt (`nguồn | vào | ra | nhãn`), chạy `cutlist_check.py`.
3. `cut_commands.py` in lệnh; chỉ khi người dùng đồng ý mới thêm `--run`. ffmpeg không bao giờ ghi đè (`-n`).

## 3. Kiểm bằng máy

`scripts/cutlist_check.py` (thư viện chuẩn Python, không mạng, không ghi file) kiểm 5 mã C01–C05: nguồn có thật, vào trước ra, không chồng đoạn, định dạng mốc thời gian. `scripts/cut_commands.py` từ chối danh sách có FAIL. Mã thoát 1 khi có FAIL.

## 4. Kiểm thử

- `python -I -B tests/test_cut.py`: từng mã, in lệnh, chạy thử với ffmpeg khi có (không có thì bỏ qua).
- `python -I -B tests/red_proof_cutlist_check.py`: các bản đột biến của script, mỗi bản phải làm test FAIL.
