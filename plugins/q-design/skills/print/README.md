Tiếng Việt · [English](README.en.md)

# print: báo cáo in được, HTML và PDF, có lệnh kiểm

Skill của gói `q-design`, phiên bản 4.3.0. Đường dẫn trong README này tính từ thư mục skill (`plugins/q-design/skills/print/`), trừ khi ghi rõ khác.

## 1. Skill làm gì, khi nào dùng

`print` biến nội dung báo cáo thành một file HTML tự chứa có CSS in, và một file PDF in bằng Edge, Chrome hoặc Chromium đã có trên máy. Biểu đồ là SVG tĩnh vẽ từ file CSV. Lệnh `q` kiểm file HTML và PDF trước khi giao. Skill quyết báo cáo trông thế nào trên trang giấy; skill không viết hay sửa lời văn.

| Phần | Ai quyết |
|---|---|
| Lời văn, lập luận, khung nội dung, cách viết số trong câu | Skill viết (ví dụ `/q-write:report`) khi đã cài; nếu không, câu ngắn, đơn giản |
| Vị trí trên trang, bảng, hình, chú thích, số trang, lề, ngắt trang | Skill này |
| Màu, font, khoảng cách | `tokens/report-tokens.json` |
| Biểu đồ tròn, Gantt, KPI, trước / sau | Skill `chart` (`/q-design:chart`) |
| Slide 16:9 | Skill `deck` (`/q-design:deck`) |
| Dashboard tương tác, màn hình ứng dụng, landing page | Skill `web` (`/q-design:web`) |
| Sửa file Word / Excel / PowerPoint có sẵn, điền form PDF, gộp PDF | Công cụ tài liệu khác; skill này chỉ ghi HTML và PDF |

Ví dụ câu kích hoạt (`plugins/q-design/evals/print.triggers.json`):
- "Làm giúp mình báo cáo tình hình tháng 11 dạng một trang, in A4 được, có bảng số liệu chính"
- "Từ file sales.csv vẽ biểu đồ cột doanh thu theo tháng để chèn vào báo cáo, xuất SVG tĩnh"
- "Bảng trong báo cáo bị cắt đôi giữa hai trang khi in, chỉnh ngắt trang lại giúp mình"
- "Turn these notes into a one-page status report I can hand over on paper."

| Cách cài | Lệnh gọi |
|---|---|
| Plugin | `/q-design:print [one-page\|status\|technical\|data\|chart\|pdf\|check] [file hoặc chủ đề]` |
| Cài kiểu thư mục | `/design-print …` (skill ở `.claude/skills/design-print/`) |

Không có tham số thì skill tự chọn chế độ theo yêu cầu.

## 2. Cách hoạt động

```
nội dung + file CSV
   │ 1. khung: người đọc, mục đích, loại báo cáo, ngôn ngữ, đầu ra
   │ 2. nội dung: giữ nguyên số, ngày, tên, thuật ngữ
   │ 3. chép templates/report.html hoặc one-page.html vào thư mục đầu ra của bạn
   │ 4. biểu đồ: q design svg-chart → SVG đặt thẳng trong <figure>
   │ 5. q design report-check báo cáo HTML   (sửa mọi FAIL, xem mọi CHECK)
   │ 6. q design html-to-pdf                 (dừng nếu có H08 / H12; trình duyệt bị chặn mạng)
   │ 7. q design report-check file PDF + danh sách kiểm của người đọc
   ▼ 8. báo: file đã ghi, loại báo cáo, đã kiểm gì, chưa kiểm gì, điểm mở
```

| Loại báo cáo | Các phần theo thứ tự | Độ dài |
|---|---|---|
| Một trang (`one-page.html`) | Bối cảnh · Hiện trạng · Mục tiêu · Phân tích · Hành động · Theo dõi | Đúng 1 trang, khổ ngang |
| Tình hình | Tóm tắt · Tiến độ so với kế hoạch (bảng) · Rủi ro và vấn đề · Kỳ tới | 1–3 trang |
| Kỹ thuật (`report.html`) | Tóm tắt · Mục đích và phạm vi · Phương pháp và dữ liệu · Kết quả · Kết luận và bước tiếp · Phụ lục | 3–20 trang |
| Số liệu | Tóm tắt · Số chính (3–6) · Mỗi nhóm số một mục · Định nghĩa và nguồn | 2–10 trang |

Mẫu riêng của người đọc thì mẫu đó thắng. Skill không bịa số để lấp mẫu, không sửa file nguồn của bạn và file trong thư mục skill.

## 3. Công nghệ dùng

Ba lệnh con của `q` (đi cùng gói `q-core`), chạy từ gốc dự án, không tải hay cài gì:

| Lệnh | Việc | Mã thoát |
|---|---|---|
| `q design report-check FILE.html FILE.pdf [--pages N] [--quiet]` | Kiểm HTML (H01–H21) và PDF (P01–P11); in `FAIL\|CHECK\|WAIVED <quy tắc> <file>: <thông báo>` | 0 không có FAIL · 1 có FAIL · 2 lỗi cách dùng |
| `q design html-to-pdf FILE.html [--out FILE.pdf] [--browser PATH] [--timeout 120] [--force] [--net-log FILE.json]` | In PDF bằng trình duyệt không giao diện (headless) | 0 đã ghi · 1 lỗi chuyển · 2 lỗi cách dùng · 3 không có trình duyệt · 4 có H08 / H12, không ghi gì |
| `q design svg-chart --data FILE.csv --type bar\|line\|stacked --x COL --y COL[,COL] --title "…" --out FILE.svg [--unit U] [--source TEXT] [--lang vi\|en\|ja] [--horizontal] [--highlight NAME] [--drop-total] [--hide-title] [--width-mm N] [--height-mm N] [--tokens FILE] [--decimal-comma] [--allow-gaps] [--force]` | Vẽ biểu đồ cột, cột nhóm (nhiều cột `--y`), đường, cột chồng | 0 đã ghi · 1 lỗi dữ liệu (kèm số dòng CSV) · 2 lỗi cách dùng |

- **Trình duyệt**: tìm theo thứ tự `--browser`, biến môi trường `REPORT_BROWSER`, rồi Edge, Chrome, Chromium đã cài.
- **Mẫu**: `templates/report.html`, `templates/one-page.html` (CSS trong `<style>`, `@page`, số trang ở lề).
- **Token in**: `tokens/report-tokens.json` (PROPOSED): màu sao từ bảng màu sáng của skill `web`, cỡ chữ theo pt, trang và khoảng cách theo mm.

## 4. Điểm xử lý đáng chú ý

- **Một file HTML tự chứa**: CSS bên trong, SVG đặt thẳng, không CDN, không web font, không script; font là font đã cài trên máy.
- **Chữ Việt và Nhật**: đặt `lang` cho trang (và cho đoạn khác ngôn ngữ) thì mẫu đổi font, độ cao dòng và cách ngắt dòng: tiêu đề tiếng Việt giãn dòng để dấu không chạm nhau, chữ Nhật dùng font Nhật và ngắt dòng theo luật chặt.
- **Chặn mạng hai lớp khi in**: `html-to-pdf` dừng trước khi mở trình duyệt nếu HTML có tài nguyên từ mạng (H08) hoặc mã chạy (H12); trình duyệt chạy với hồ sơ tạm và không ra được mạng. `--net-log` ghi nhật ký mạng để kiểm.
- **Ghi an toàn**: in ra file tạm, chỉ thay file đích khi file tạm là PDF; không ghi đè khi thiếu `--force`.
- **Số liệu đúng nguồn**: mọi giá trị vẽ là một ô của CSV. Ô trống hoặc không phải số thì dừng và báo số dòng; `--allow-gaps` để thành khoảng hở và ghi rõ ở dòng chú thích dưới hình. Số trên biểu đồ viết theo ngôn ngữ của `--lang` (tiếng Việt `1.234,5`; Anh và Nhật `1,234.5`). Trục cột bắt đầu từ 0, tối đa 6 chuỗi, đường khác nhau cả kiểu nét để đọc được khi in đen trắng.
- **Quy tắc kiểm** (bảng đủ kèm mức và cách sửa: `references/quality-gates.md`):
  - HTML H01–H21: ngôn ngữ, tiêu đề tài liệu, thứ tự đề mục, bảng, chữ thay ảnh, chú thích, tài nguyên mạng, `@page`, mã chạy, khối meta và các phần, class của mẫu, id bị lặp (H18), dòng tổng không bằng tổng của cột (H19), cột câu dài chưa đánh dấu (H20), chữ mẫu của template còn sót (H21); H19 và H20 chỉ CHECK.
  - PDF P01–P11: số trang, ngôn ngữ, tiêu đề, font nhúng, thẻ cho trình đọc màn hình, ô trống thay chữ (P07), chữ tràn ra ngoài trang hoặc bị cắt (P08), chữ Nhật vẽ bằng font Trung hoặc Hàn (P09), ảnh dưới 200 px mỗi inch khi in (P10), chữ số lưu bằng mã riêng nên trình đọc khác chép ra ký tự lạ (P11).
- **Ngắt trang**: đề mục không đứng cuối trang; dòng bảng, hình, hộp tóm tắt không bị cắt; đầu bảng lặp lại mỗi trang, dòng tổng chỉ in một lần ở cuối bảng. Khổ A4 dọc mặc định, A4 ngang cho loại một trang và bảng rộng. PDF có dấu trang (bookmark) theo đề mục.
- **Bảng nhiều cột**: ô của cột câu dài mang class `text` thì cột đó nhận phần rộng còn trống, các cột ngắn vừa khít giá trị dài nhất và không xuống dòng. Bảng từ 26 dòng có dòng thấp hơn.
- **Số trong bảng**: chỉ làm tròn khi hiển thị, tổng tính từ giá trị chưa làm tròn; giá trị thiếu ghi "–" hoặc "n/a" kèm chú thích, không ghi 0.

## 5. Cài đặt

Cần: Claude Code, gói `q-core` (có lệnh `q`, cài kèm tự động), Edge, Chrome hoặc Chromium để xuất PDF.

1. `/plugin marketplace add mquan1192/ai-skills`
2. `/plugin install q-design@qkit` (`print`, `web` và các skill khác của gói đi cùng nhau)
3. Mở phiên mới; gõ `/`, tìm `q-design:print`.

Không dùng được plugin: `q setup plugin design --target <dự án>` (chạy thử), thêm `--apply` để ghi. Gỡ, hoàn tác, lên từ bản cũ: [README của gói](../../README.md), [UPGRADING](../../../../UPGRADING.md).

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

### Cấu hình
Không có khóa cấu hình riêng. Có thể đặt biến môi trường `REPORT_BROWSER` (đường dẫn trình duyệt).

### Giới hạn (`plugins/q-design/docs/limitations.md` § 5)
- Chỉ ghi HTML và PDF.
- Đã in và xem với Microsoft Edge 155 trên Windows 10 (bản trước) và Chromium 159 trên Linux (22/12/2026). Chưa chạy: macOS, trình duyệt cũ hơn; font mới của mẫu chưa xem trên Windows.
- Đường in qua trình duyệt không hỗ trợ: số trang trong mục lục hoặc tham chiếu chéo, chú thích cuối trang, CMYK, PDF/A, PDF/UA.
- P08 đo điểm bắt đầu của đoạn chữ, không đo độ rộng: nhãn chồng nhau hay bảng bị khung cắt vẫn phải nhìn trang.
- P09 nhận font Trung, Hàn theo tên; font lạ không được báo.
- `svg-chart`: độ rộng nhãn là ước lượng, nhãn danh mục rất dài có thể chồng nhau.
- Linux, tài khoản root: Chromium không chạy với sandbox bật; dùng tài khoản thường.

### Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| `html-to-pdf` thoát mã 3 | Không tìm thấy trình duyệt: cài Edge / Chrome / Chromium, hoặc chỉ đường bằng `--browser` hay `REPORT_BROWSER`. Skill giao file HTML |
| Thoát mã 4, không có PDF | HTML có tài nguyên mạng hoặc mã chạy: chạy `q design report-check` để xem dòng H08 / H12, đưa tài nguyên vào trong file |
| PDF không bị ghi đè | Thêm `--force` |
| P07 báo ô trống | Không font nào trên máy có ký tự đó; đổi font stack hoặc ký tự |
| P09 báo chữ Nhật | Giữ font stack của mẫu, hoặc cài một font Nhật (Noto Sans CJK JP, IPAexGothic) |
| `svg-chart` dừng ở một dòng CSV | Ô trống hoặc không phải số; sửa ô, hoặc dùng `--allow-gaps` / `--decimal-comma` |

### Kiểm thử
- `cargo test --locked -p qdesign` (trong `rust/`): test của các lệnh thiết kế, gồm kiểm báo cáo, biểu đồ, xuất PDF.
- `qdev check`: mọi bước kiểm của repo.
- Câu thử kích hoạt: `plugins/q-design/evals/print.triggers.json`.
