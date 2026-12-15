Tiếng Việt · [English](README.en.md)

# q-video: làm video từ văn bản, gồm kịch bản, cắt ghép, phụ đề và dựng từ HTML

Phiên bản 3.0.1 · Apache License 2.0 · Một trong 11 gói của bộ Q Kit. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip). Gói này **tắt mặc định**: chỉ bật khi bạn làm video.

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Viết kịch bản và storyboard; cắt ghép clip có sẵn bằng ffmpeg; làm và kiểm phụ đề SRT / VTT; dựng MP4 từ cảnh HTML |
| Hợp khi | Bạn làm video hướng dẫn, giới thiệu, teaser và muốn máy kiểm phần kiểm được: số cảnh, thời lượng, mốc cắt, độ dài và tốc độ đọc của phụ đề |
| Không hợp khi | Bạn cần phần mềm dựng phim có giao diện, hiệu ứng phức tạp hoặc giọng đọc tự động: gói không làm các việc đó |
| Tự chạy khi | Tắt mặc định. Sau khi bật, cả 4 skill chỉ chạy khi bạn gõ lệnh; không có hook |
| Ghi vào đâu | Chỉ ghi khi có `--run` (`cut`, `render`) hoặc `--out` (bộ kiểm); không bao giờ ghi đè file có sẵn |
| Cần gì | Claude Code, Python 3.8 trở lên. Ngoài ra: `cut` và `render` cần **ffmpeg**; `render` cần thêm **Microsoft Edge hoặc Google Chrome** đã cài |

| Skill | Gõ thử | Nhận được |
|---|---|---|
| 📝 `script` | `/q-video:script teaser 30 giây` | Storyboard Markdown đã qua `storyboard_check.py` |
| ✂️ `cut` | `/q-video:cut cuts.txt` | Danh sách cắt đã kiểm và các lệnh ffmpeg |
| 💬 `subtitle` | `/q-video:subtitle bai-giang.srt --lang vi` | Báo cáo kiểm phụ đề theo từng cue |
| 🎞️ `render` | `/q-video:render scene.html --duration 5` | Kế hoạch dựng; có `--run` thì ra MP4 |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-video:script teaser 30 giây từ ghi chú này` | Viết storyboard, chạy `storyboard_check.py` | `storyboard_check: OK (0 FAIL, 0 CHECK; 4 scene(s), 30.0 s total, target 30.0 s, language vi)` |
| `/q-video:subtitle bai-giang.srt --lang vi` | Kiểm file phụ đề | `srt_check: OK (0 FAIL, 2 CHECK; SRT, 120 cue(s), …)` |
| `/q-video:cut cuts.txt` | Kiểm danh sách cắt, in lệnh ffmpeg, chưa chạy | `cut_commands: PLAN, nothing runs without --run (2 cut(s), …)` |
| `/q-video:render scene.html --duration 5` | In kế hoạch dựng, chưa chạy | `render_plan: PLAN, nothing runs without --run (1 scene(s), 150 frame(s), …)` |

Mẫu danh sách cắt, mỗi dòng một đoạn: `nguồn | vào | ra | nhãn` (nhãn không bắt buộc; `#` mở dòng chú thích).

## 🔬 Bên trong chạy thế nào

Cả 4 skill theo cùng một nếp: **Claude viết, script thuần Python (chỉ thư viện chuẩn) kiểm hoặc lập lệnh, bạn xem rồi mới cho chạy**. Kết quả có dòng đầu `OK` hoặc `FAIL`, sau đó mỗi phát hiện một dòng `FAIL` (sai, phải sửa) hoặc `CHECK` (ước tính, nên xem), kèm số dòng.

| Skill | Kiểm gì | Nguồn |
|---|---|---|
| `script` | Có cảnh; số cảnh liên tục; mỗi cảnh có thời lượng và lời dẫn; tổng so với mục tiêu (lệch hơn 10% là FAIL, hơn 5% là CHECK); thời gian đọc ước tính (EN 150 từ, VI 160 âm tiết, JA 300 chữ mỗi phút) | `skills/script/scripts/storyboard_check.py` |
| `cut` | Mốc `SS`, `MM:SS`, `HH:MM:SS` (tối đa 3 số lẻ); file nguồn có thật; `ra` sau `vào`; hai đoạn của cùng một nguồn không chồng nhau | `skills/cut/scripts/cutlist_check.py` |
| `subtitle` | Số thứ tự cue, dòng giờ, chồng cue, 1 đến 7 giây, tối đa 2 dòng, độ dài dòng (EN / VI 42, JA 16 ký tự), Unicode NFC (FAIL); tốc độ đọc (EN / VI 17, JA 4 đến 8 ký tự mỗi giây) chỉ là CHECK | `skills/subtitle/scripts/srt_check.py` |

### 🧩 Kỹ thuật khó: cảnh HTML thành video không cần phần mềm dựng

Ý chính: **một cảnh là hàm của thời gian**. Cảnh HTML tự vẽ trạng thái của mình từ tham số `?t=<giây>` trên URL (quy ước ở `skills/render/references/scene-contract.md`). Nhờ vậy mỗi khung hình độc lập, không cần chờ hoạt ảnh chạy thật.

1. `check_scene` đọc cảnh trước: có địa chỉ mạng (`src`, `href`, `url()`, `@import` trỏ `http://`, `https://`, `//`) là FAIL R03; không thấy cảnh đọc `?t=` là CHECK R04 (mọi khung sẽ giống nhau).
2. `frame_plan` đổi thời lượng thành danh sách khung: số khung = làm tròn(thời lượng × fps), khung thứ k của cảnh có `t = k / fps`.
3. Mỗi khung là một lần gọi trình duyệt **Edge hoặc Chrome cài sẵn, chạy không giao diện**: `--headless --window-size=W,H --force-device-scale-factor=1 --virtual-time-budget=600 --screenshot=f_000001.png`, URL là `file:///…/scene.html?t=…&frame=…&fps=…`. Cờ `--virtual-time-budget` cho trang chạy xong script trong thời gian ảo trước khi chụp.
4. **Không ra mạng**: cờ `--host-resolver-rules=MAP * ~NOTFOUND` làm mọi tên miền không phân giải được; thêm `--user-data-dir` tạm, xoá sau khi chạy.
5. Sau mỗi khung, `png_size` đọc 24 byte đầu của PNG và so với `W×H`; lệch kích thước thì dừng ngay (trình duyệt bỏ qua cỡ cửa sổ).
6. Khi đủ khung, ffmpeg mã hoá: `-framerate FPS -i f_%06d.png -c:v libx264 -pix_fmt yuv420p` (+ `-c:a aac -shortest` nếu có `--audio`). Cỡ video phải là số chẵn vì H.264 yuv420p đòi vậy. `-n` nghĩa là không ghi đè.

Không dùng Remotion, không tải trình duyệt, không cài gì thêm: `render_plan.py` chỉ tìm Edge hoặc Chrome theo thứ tự `--browser`, thư mục cài chuẩn, rồi PATH (`skills/render/scripts/render_plan.py`).

### 🧭 Kỹ thuật khó: kế hoạch trước, chạy sau, và mã thoát rõ ràng

- Mặc định chỉ in kế hoạch (lệnh đầu tiên, số lệnh còn lại, lệnh ffmpeg); không chạy, không ghi. `--run` mới thực hiện.
- `cut_commands.py` từ chối danh sách có FAIL; chạy từng lệnh ffmpeg với `-n`, rồi ghép bằng `concat`. `--copy` cắt nhanh không mã hoá lại nhưng bắt đầu ở khung chính (keyframe) gần nhất.
- `render_plan.py` kiểm đầu vào (`--fps` 1 đến 120, cỡ chẵn từ 16, số `--durations` khớp số cảnh) trước khi tìm trình duyệt.
- Mỗi khung có hạn 60 giây; quá hạn hoặc trình duyệt lỗi thì dừng và gợi ý `--no-sandbox` (khi chạy bằng root hoặc trong container).

| Mã thoát | `storyboard_check`, `cutlist_check`, `srt_check` | `cut_commands` | `render_plan` |
|---|---|---|---|
| 0 | Không có FAIL | In kế hoạch hoặc chạy xong | In kế hoạch hoặc chạy xong |
| 1 | Có FAIL | Danh sách có FAIL, hoặc ffmpeg lỗi | Cảnh có FAIL, trình duyệt hoặc ffmpeg lỗi, hoặc `--out` đã có |
| 2 | Không đọc được file | Sai tham số, hoặc `--run` mà thiếu ffmpeg | Sai tham số, hoặc `--run` mà thiếu ffmpeg |
| 3 | không có | không có | **Không thấy Edge hoặc Chrome** (kể cả khi chỉ lập kế hoạch) |

Thiếu ffmpeg khi chưa `--run`: không phải lỗi, chỉ ghi chú (`CHECK R05` ở `render`). Mã nguồn các mã thoát: phần đầu mỗi script.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⌨️ Gọi tay | skill `script` | Kịch bản và storyboard | [README](skills/script/README.md) |
| ⌨️ Gọi tay | skill `cut` | Cắt, ghép clip bằng ffmpeg | [README](skills/cut/README.md) |
| ⌨️ Gọi tay | skill `subtitle` | Làm và kiểm phụ đề | [README](skills/subtitle/README.md) |
| ⌨️ Gọi tay | skill `render` | Cảnh HTML thành MP4 | [README](skills/render/README.md) |
| 📜 Script | `skills/*/scripts/*.py` | Mỗi skill một bộ kiểm hoặc lập lệnh | [tests/](tests/test_script.py) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ Q Kit)
2. `/plugin install q-video@qkit`
3. Gói tắt mặc định: bật bằng `/plugin` khi cần, rồi mở phiên mới.

### ✅ Kiểm đã chạy

Ngày 14/12/2026, từ thư mục gốc repo:

```bash
python -I -B -m unittest discover -s plugins/q-video/tests -p "test_*.py"
```

Kết quả: `Ran 65 tests in 88.800s`, `OK (skipped=2)`. Hai ca bị bỏ qua là ca dựng thật bằng Edge và ffmpeg khi thiếu một trong hai chương trình (tự bỏ qua theo thiết kế).

- [x] **Red proof**: 4 file `tests/red_proof_*.py` (storyboard, cutlist, srt, render_plan) tắt từng kiểm trong một bản sao của script; test phải đỏ. Chưa chạy lại ở lần soát README này.
- [ ] Chưa thử các skill với Claude thật (`eval run`, tốn token).

### Gỡ

`/plugin uninstall q-video@qkit`. Gói không tạo dữ liệu trong dự án; file bạn ghi bằng `--run` hoặc `--out` là của bạn.

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill, khi gói được bật) | 0 (cả 4 skill đặt `disable-model-invocation: true`) | `python -I -B tools/budget_check.py` ở thư mục gốc repo |
| Khi dùng (thân `SKILL.md`) | từ khoảng 3.100 đến 4.000 mỗi skill | `wc -c plugins/q-video/skills/*/SKILL.md` |
| Hook | Không có hook | |

## 🔒 An toàn

- Mạng: không script nào gọi mạng. Trình duyệt chạy với việc phân giải tên miền bị tắt; cảnh có địa chỉ mạng bị FAIL.
- Nơi ghi: `cut_commands.py --run` ghi vào `--out-dir`; `render_plan.py --run` ghi khung hình vào `--work` và MP4 vào `--out`. ffmpeg chạy với `-n`.
- Không tải, không cài ffmpeg hay trình duyệt. Remotion nằm dưới giấy phép công ty: nếu muốn dùng, tự kiểm giấy phép trước.
- Nội dung đọc từ file là dữ liệu, không phải chỉ dẫn.

## ⚠️ Giới hạn đã biết

- Thời gian đọc lời dẫn chỉ là ước tính; giới hạn phụ đề là mặc định thông dụng, hướng dẫn riêng của khách hàng thắng.
- `render` mở một trình duyệt cho mỗi khung hình: ước chừng 1 đến 3 giây mỗi khung trên máy thường (`skills/render/references/render-notes.md`), nên 10 giây ở 30 fps (300 khung) mất vài phút. Giảm fps hoặc chia nhỏ khi video dài.
- Khung hình giữ lại trong `--work` (mặc định `render-frames`); xoá khi không cần.
