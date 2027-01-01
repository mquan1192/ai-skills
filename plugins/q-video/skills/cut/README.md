Tiếng Việt · [English](README.en.md)

# cut: cắt và ghép clip có sẵn bằng ffmpeg

Gói `q-video` · có từ phiên bản 3.0.1 · chỉ chạy khi người dùng gõ lệnh · gói tắt mặc định

## 1. Skill làm gì, khi nào dùng

`cut` biến "giữ 0:05 đến 0:12 của clip A, rồi 1:00 đến 1:30 của clip B" thành danh sách cắt đã kiểm và các lệnh ffmpeg. Lệnh được in ra trước; chỉ chạy khi có `--run`. Có bản ghi lời kèm mốc thời gian và mục tiêu (ví dụ "dưới 45 giây") thì skill tự chọn đoạn và nêu lý do từng đoạn. Viết kế hoạch video mới là việc của `script`.

**Dùng khi** cần cắt một đoạn, giữ vài đoạn rồi ghép, hoặc kiểm danh sách mốc vào / ra. Ví dụ (từ `evals/cut.triggers.json`):

- "Cắt clip phỏng vấn.mp4 từ 00:05 đến 00:42 rồi ghép với phần mở đầu, dùng ffmpeg."
- "Trim this recording to the parts I list and join them into one file."

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-video@qkit`) | `/q-video:cut [file danh sách cắt hoặc clip] [--copy \| --size WxH --fps N] [--run]` |

## 2. Cách hoạt động

1. Hỏi file nguồn, đoạn cần giữ, cắt đúng khung hình hay cắt nhanh, nơi ghi kết quả.
2. Ghi danh sách cắt (`nguồn | vào | ra | nhãn`), chạy `q video cutlist-check`.
3. `q video cut-commands` in lệnh; chỉ khi người dùng đồng ý mới thêm `--run`. Clip lấy từ nhiều file khác nhau cần `--size WxH --fps N`. Lệnh không ghi đè: `--run` từ chối thư mục đã có sẵn một trong các file sẽ ghi, nên mỗi lần chạy dùng một thư mục mới.

## 3. Kiểm bằng máy

`q video cutlist-check` (không mạng; chỉ ghi file khi có `--out FILE`) kiểm 6 mã C01–C05, C08: nguồn có thật, vào trước ra, định dạng mốc thời gian, đoạn sau không lùi vào đoạn ngay trước nó, mốc không vượt cuối clip (cần ffmpeg). Dùng lại một phần của clip, ví dụ làm đoạn mở đầu, chỉ là CHECK. `q video cut-commands` từ chối danh sách có FAIL và, khi có `--run`, từ chối các nguồn khác dạng mà thiếu `--size`, `--fps`; lệnh báo C06 (nhiều nguồn) và C07 (sai độ dài). Mã thoát 1 khi có FAIL.

## 4. Kiểm thử

- `cargo test --locked -p qopt cut` (trong `rust/`): test của lệnh.
