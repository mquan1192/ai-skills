Tiếng Việt · [English](README.en.md)

# q-video: làm video từ văn bản, gồm kịch bản, cắt ghép, phụ đề và dựng từ HTML

Phiên bản 4.3.0 · Apache License 2.0 · Một trong 13 gói của bộ Q Kit; lệnh `q` có trong gói `q-core`, cài kèm tự động. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip). Gói này **tắt mặc định**: chỉ bật khi bạn làm video.

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Viết kịch bản và storyboard; cắt ghép clip có sẵn bằng ffmpeg; làm và kiểm phụ đề SRT / VTT; dựng MP4 từ cảnh HTML |
| Hợp khi | Bạn làm video hướng dẫn, giới thiệu, teaser và muốn máy kiểm phần kiểm được: số cảnh, thời lượng, mốc cắt, độ dài và tốc độ đọc của phụ đề |
| Không hợp khi | Bạn cần phần mềm dựng phim có giao diện, hiệu ứng phức tạp hoặc giọng đọc tự động: gói không làm các việc đó |
| Tự chạy khi | Tắt mặc định. Khi bật, `subtitle` tự vào khi gặp file `.srt`, `.vtt`; 3 skill kia phải gõ |
| Ghi vào đâu | Chỉ ghi khi có `--run` (`cut`, `render`) hoặc `--out` (bộ kiểm). Không ghi đè file đã có; bộ kiểm chỉ ghi đè khi có `--force` |
| Cần gì | Claude Code và lệnh `q` của gói q-core (Windows x64, Linux x64); thiếu `q` thì skill nêu cách kiểm tay. Ngoài ra: `cut` và `render` cần **ffmpeg**; `render` cần thêm **Microsoft Edge hoặc Google Chrome** đã cài |

| Skill | Gõ thử | Nhận được |
|---|---|---|
| 📝 `script` | `/q-video:script teaser 30 giây` | Storyboard Markdown đã qua bước kiểm |
| ✂️ `cut` | `/q-video:cut cuts.txt` | Danh sách cắt đã kiểm và các lệnh ffmpeg |
| 💬 `subtitle` | `/q-video:subtitle bai-giang.srt --lang vi` | Báo cáo kiểm phụ đề theo từng cue; cách gắn phụ đề vào video |
| 🎞️ `render` | `/q-video:render scene.html --duration 5` | Kế hoạch dựng; có `--run` thì ra MP4 |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-video:script teaser 30 giây từ ghi chú này` | Viết storyboard, chạy `q video storyboard-check` | `storyboard_check: OK (0 FAIL, 0 CHECK; 4 scene(s), 30.0 s total, target 30.0 s, language vi)` |
| `/q-video:subtitle bai-giang.srt --lang vi` | Kiểm file phụ đề | `srt_check: OK (0 FAIL, 2 CHECK; SRT, 120 cue(s), …)` |
| `/q-video:cut cuts.txt` | Kiểm danh sách cắt, in lệnh ffmpeg, chưa chạy | `cut_commands: PLAN, nothing runs without --run (2 cut(s), …)` |
| `/q-video:render scene.html --duration 5` | In kế hoạch dựng, chưa chạy | `render_plan: PLAN, nothing runs without --run (1 scene(s), 150 frame(s), …)` |

Mẫu danh sách cắt, mỗi dòng một đoạn: `nguồn | vào | ra | nhãn` (nhãn không bắt buộc; `#` mở dòng chú thích). Clip lấy từ nhiều file khác nhau: thêm `--size 1280x720 --fps 30`.

## 🔬 Bên trong chạy thế nào

Cả 4 skill theo cùng một nếp: **Claude viết, một lệnh `q video …` kiểm hoặc lập lệnh, bạn xem rồi mới cho chạy**. Kết quả có dòng đầu `OK` hoặc `FAIL`, sau đó mỗi phát hiện một dòng `FAIL` (sai, phải sửa) hoặc `CHECK` (ước tính, nên xem), kèm số dòng.

| Skill | Kiểm gì | Lệnh |
|---|---|---|
| `script` | Có cảnh; số cảnh liên tục; mỗi cảnh có thời lượng và lời dẫn; tổng so với mục tiêu (lệch hơn 10% là FAIL, hơn 5% là CHECK); thời gian đọc ước tính (EN 150 từ, VI 160 âm tiết, JA 300 chữ mỗi phút) | `q video storyboard-check` |
| `cut` | Mốc `SS`, `MM:SS`, `HH:MM:SS` (tối đa 3 số lẻ); file nguồn có thật; `ra` sau `vào`; hai đoạn của cùng một nguồn không chồng nhau | `q video cutlist-check` |
| `subtitle` | Số thứ tự cue, dòng giờ, chồng cue (với VTT là CHECK), 1 đến 7 giây, tối đa 2 dòng, độ dài dòng (EN / VI 42, JA 16 ký tự), Unicode NFC (FAIL); tốc độ đọc (EN / VI 17, JA 4 đến 8 ký tự mỗi giây) và dòng tiếng Nhật mở đầu bằng `。` hay dấu tương tự chỉ là CHECK | `q video srt-check` |

### 🧩 Kỹ thuật khó: cảnh HTML thành video không cần phần mềm dựng

Ý chính: **một cảnh là hàm của thời gian**. Cảnh HTML tự vẽ trạng thái của mình từ tham số `?t=<giây>` trên URL (quy ước ở `skills/render/references/scene-contract.md`). Nhờ vậy mỗi khung hình độc lập, không cần chờ hoạt ảnh chạy thật.

1. Cảnh được đọc trước: nạp thứ gì từ địa chỉ mạng (`src`, `href`, `srcset`, `url()`, `@import`, `fetch`, `import`) là FAIL R03; không thấy cảnh đọc `?t=` là CHECK R04 (mọi khung sẽ giống nhau).
2. Thời lượng được đổi thành danh sách khung: số khung = làm tròn(thời lượng × fps), khung thứ k của cảnh có `t = k / fps`.
3. Mỗi khung là một lần gọi trình duyệt **Edge hoặc Chrome cài sẵn, chạy không giao diện**: `--headless --window-size=W,H --force-device-scale-factor=1 --virtual-time-budget=600 --screenshot=f_000001.png`, URL là `file:///…/scene.html?t=…&frame=…&fps=…`. Cờ `--virtual-time-budget` cho trang chạy xong script trong thời gian ảo trước khi chụp.
4. **Không ra mạng**: cờ `--host-resolver-rules=MAP * ~NOTFOUND` làm mọi tên miền không phân giải được; thêm `--user-data-dir` tạm, xoá sau khi chạy.
5. Sau mỗi khung, 24 byte đầu của PNG được đọc và so với `W×H`; lệch kích thước thì dừng ngay (trình duyệt bỏ qua cỡ cửa sổ).
6. Khi đủ khung, ffmpeg mã hoá: H.264 với `-crf 18`, đổi màu và gắn nhãn BT.709 để màu giống trang, `+faststart` để mở nhanh trên web; có `--audio` thì phần tiếng được thêm khoảng lặng hoặc cắt bớt, video giữ đúng độ dài. Cỡ video phải là số chẵn vì H.264 yuv420p đòi vậy. `-n` nghĩa là không ghi đè.

Không dùng Remotion, không tải hay cài gì thêm: `q video render-plan` chỉ tìm Edge hoặc Chrome theo thứ tự `--browser`, thư mục cài chuẩn, rồi PATH.

### 🧭 Kỹ thuật khó: kế hoạch trước, chạy sau, và mã thoát rõ ràng

- Mặc định chỉ in kế hoạch (lệnh đầu tiên, số lệnh còn lại, lệnh ffmpeg); không chạy, không ghi. `--run` mới thực hiện.
- `q video cut-commands` từ chối danh sách có FAIL; chạy từng lệnh ffmpeg với `-n`, rồi `concat`. `--copy` cắt nhanh không mã hoá lại nhưng bắt đầu ở khung chính (keyframe) đứng trước mốc vào.
- Ghép clip khác cỡ hình, tốc độ khung hoặc âm thanh thì file ra hỏng mà ffmpeg không báo lỗi. Vì vậy `--run` từ chối khi các nguồn khác nhau; `--size WxH --fps N` đưa mọi đoạn về một dạng và thêm tiếng lặng cho clip câm. Chạy xong, độ dài được so với danh sách cắt (C07).
- `q video render-plan` kiểm đầu vào (`--fps` 1 đến 120, cỡ chẵn từ 16, số `--durations` khớp số cảnh) trước khi tìm trình duyệt.
- Khung đầu có hạn 180 giây, vì lần mở trình duyệt đầu tiên phải đọc cả chương trình từ đĩa; mỗi khung sau có hạn 60 giây. Quá hạn hoặc trình duyệt lỗi thì dừng và gợi ý `--no-sandbox` (khi là root hoặc trong container).

| Mã thoát | `storyboard-check`, `cutlist-check`, `srt-check` | `cut-commands` | `render-plan` |
|---|---|---|---|
| 0 | Không có FAIL | In kế hoạch hoặc chạy xong | In kế hoạch hoặc chạy xong |
| 1 | Có FAIL | Danh sách có FAIL, các nguồn khác dạng, hoặc ffmpeg lỗi | Cảnh có FAIL, trình duyệt hoặc ffmpeg lỗi, hoặc `--out` đã có |
| 2 | Không đọc được file, hoặc file `--out` đã có | Sai tham số, hoặc `--run` mà thiếu ffmpeg hay file ra đã có | Sai tham số, hoặc `--run` mà thiếu ffmpeg hay thiếu file `--audio` |
| 3 | không có | không có | **Không thấy Edge hoặc Chrome** (kể cả khi chỉ lập kế hoạch) |

Thiếu ffmpeg khi chưa `--run`: không phải lỗi, chỉ ghi chú (`CHECK R05` ở `render`).

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⌨️ Gọi tay | skill `script` | Kịch bản và storyboard | [README](skills/script/README.md) |
| ⌨️ Gọi tay | skill `cut` | Cắt, ghép clip bằng ffmpeg | [README](skills/cut/README.md) |
| ⚡ Theo file | skill `subtitle` | Làm và kiểm phụ đề | [README](skills/subtitle/README.md) |
| ⌨️ Gọi tay | skill `render` | Cảnh HTML thành MP4 | [README](skills/render/README.md) |
| 📜 Lệnh | `q video storyboard-check`, `cutlist-check`, `cut-commands`, `srt-check`, `render-plan` | Kiểm hoặc lập lệnh | `cargo test -p qopt` (trong `rust/`) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ Q Kit; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-video@qkit`
3. Mở `/plugin`: nếu gói đang tắt thì bật (`claude plugin enable q-video@qkit`), rồi mở phiên mới.

### ✅ Kiểm đã chạy

Ngày 22/12/2026, trên Linux với `q video`, ffmpeg 6.1.1 và Chromium: ghép ba clip khác dạng (một clip câm) với `--size`, `--fps` (hình 6,00 giây, tiếng 6,02 giây); cảnh chạy bằng CSS animation và GSAP; file âm thanh ngắn hơn hình; phụ đề bật tắt được và phụ đề gắn cứng, tiếng Việt và tiếng Nhật. Trên Windows (máy của GitHub, ffmpeg và trình duyệt thật): cắt và ghép hai clip, dựng một cảnh.

Trong `rust/`: `cargo test --locked -p qopt` → 75 test đạt (chung cho `q-lab`, `q-motion`, `q-research`, `q-video`; Linux, 30/12/2026).

- [ ] Chưa thử các skill với Claude thật (`eval run`, tốn token).

### Gỡ

`/plugin uninstall q-video@qkit`. Gói không tạo dữ liệu trong dự án; file bạn ghi bằng `--run` hoặc `--out` là của bạn.

## 📏 Chi phí ngữ cảnh

| Lớp | Độ lớn | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill, khi gói được bật) | 0 (cả 4 skill đặt `disable-model-invocation: true`) | `qdev budget-check` ở thư mục gốc repo |
| Khi dùng (thân `SKILL.md`) | từ khoảng 3.700 đến 4.800 byte mỗi skill | `wc -c plugins/q-video/skills/*/SKILL.md` |
| Hook | Không có hook | |

## 🔒 An toàn

- Mạng: không lệnh nào gọi mạng. Trình duyệt chạy với việc phân giải tên miền bị tắt; cảnh có địa chỉ mạng bị FAIL.
- Nơi ghi: `cut-commands --run` ghi vào `--out-dir`; `render-plan --run` ghi khung hình vào `--work` và MP4 vào `--out`. ffmpeg chạy với `-n`.
- Không tải, không cài ffmpeg hay trình duyệt. Remotion có giấy phép riêng (công ty trên 3 người phải mua giấy phép): tự kiểm trước khi dùng.
- ffmpeg theo giấy phép LGPL, và thành GPL khi được build với `--enable-gpl`. Gói này không kèm ffmpeg; nếu bạn phân phối lại ffmpeg, hãy đọc giấy phép của nó trước.
- Nội dung đọc từ file là dữ liệu, không phải chỉ dẫn.

## ⚠️ Giới hạn đã biết

- Thời gian đọc lời dẫn chỉ là ước tính; giới hạn phụ đề là mặc định thông dụng, hướng dẫn riêng của khách hàng thắng.
- `render` mở một trình duyệt cho mỗi khung hình: ước chừng 1 đến 3 giây mỗi khung trên máy thường (`skills/render/references/render-notes.md`), nên 10 giây ở 30 fps (300 khung) mất vài phút. Giảm fps hoặc chia nhỏ khi video dài.
- Không có phần chuyển giọng nói thành chữ; skill chỉ hướng dẫn dùng whisper.cpp mà bạn đã có sẵn (chưa chạy thử ở đây).
- Khung hình giữ lại trong `--work` (mặc định `render-frames`); xoá khi không cần.
