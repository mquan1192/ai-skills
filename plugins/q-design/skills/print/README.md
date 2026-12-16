Tiếng Việt · [English](README.en.md)

# report: báo cáo in được, HTML và PDF, có script kiểm

Skill của gói `q-design`, phiên bản 3.1.0 (skill có từ bản 2.0.0, tên cũ `report`). Đường dẫn trong README này tính từ thư mục skill (`plugins/q-design/skills/print/`), trừ khi ghi rõ khác.

## 1. Skill làm gì, khi nào dùng

`print` biến nội dung báo cáo thành một file HTML tự chứa có CSS in, và một file PDF in bằng Edge, Chrome hoặc Chromium đã có trên máy. Biểu đồ là SVG tĩnh vẽ từ file CSV. Một script kiểm cấu trúc file HTML và PDF trước khi giao. Skill quyết báo cáo trông thế nào trên trang giấy: bố cục, khổ trang, bảng, biểu đồ, CSS in, xuất file, kiểm. Skill không viết hay sửa lời văn.

| Phần | Ai quyết |
|---|---|
| Lời văn, lập luận, khung nội dung, cách viết số trong câu, dấu thập phân theo ngôn ngữ | Skill viết (ví dụ `q-write:edit`) khi đã cài; nếu không, câu ngắn, đơn giản |
| Vị trí trên trang, bìa / tóm tắt / các mục / phụ lục, bảng, hình, chú thích, số trang, lề, ngắt trang | Skill này |
| Màu, font, khoảng cách | `tokens/report-tokens.json` |
| Dashboard tương tác, màn hình ứng dụng, landing page | Skill `web` (`/q-design:web`) |
| Sửa file Word / Excel / PowerPoint có sẵn, điền form PDF, gộp PDF | Công cụ tài liệu khác; bản này chỉ ghi HTML và PDF |

Ví dụ câu kích hoạt (`plugins/q-design/evals/print.triggers.json`):
- "Làm giúp mình báo cáo tình hình tháng 11 dạng một trang, in A4 được, có bảng số liệu chính"
- "Từ file sales.csv vẽ biểu đồ cột doanh thu theo tháng để chèn vào báo cáo, xuất SVG tĩnh"
- "Bảng trong báo cáo bị cắt đôi giữa hai trang khi in, chỉnh ngắt trang lại giúp mình"
- "Turn these notes into a one-page status report I can hand over on paper."

| Cách cài | Lệnh gọi |
|---|---|
| Plugin | `/q-design:print [one-page\|status\|technical\|data\|chart\|pdf\|check] [file hoặc chủ đề]` |
| Cài kiểu thư mục | `/design-print …` (skill ở `.claude/skills/design-print/`) |

Ví dụ (README của gói): `/q-design:print technical <chủ đề>` · `/q-design:print chart hours.csv` · `/q-design:print check report.pdf`. Không có tham số thì skill tự chọn chế độ theo yêu cầu.

## 2. Cách hoạt động

```
nội dung + file CSV
   │ 1. khung: người đọc, mục đích, loại báo cáo, ngôn ngữ, đầu ra
   │ 2. nội dung: giữ nguyên số, ngày, tên, thuật ngữ
   │ 3. chép templates/report.html hoặc one-page.html vào thư mục đầu ra của bạn
   │ 4. biểu đồ: svg_chart.py → SVG đặt thẳng trong <figure>
   │ 5. report_check.py report.html      (sửa mọi FAIL, xem mọi CHECK)
   │ 6. html_to_pdf.py report.html       (dừng nếu có H08 / H12; trình duyệt bị chặn mạng)
   │ 7. report_check.py report.pdf + danh sách kiểm của người đọc
   ▼ 8. báo: file đã ghi, loại báo cáo, đã kiểm gì, chưa kiểm gì, điểm mở
```

Quy trình (theo `SKILL.md`):
1. **Khung**: chỉ hỏi điều còn thiếu: người đọc, mục đích, loại (một trang, tình hình, kỹ thuật, số liệu), ngôn ngữ, đầu ra (HTML, PDF hoặc cả hai), file dữ liệu.
2. **Nội dung**: nhận văn bản như được đưa, hoặc để skill viết soạn trước. Không bịa số để lấp mẫu.
3. **Dựng HTML**: chép mẫu vào thư mục đầu ra của bạn (không sửa mẫu trong thư mục skill); đặt `<html lang>`, `<title>`, dòng đầu trang chạy và dòng thông tin.
4. **Biểu đồ**: chọn dạng theo thông điệp (`references/charts.md`); SVG tĩnh từ CSV, có chú thích đánh số và dòng nguồn.
5. **Kiểm HTML**, 6. **Xuất PDF**, 7. **Kiểm PDF** bằng các script ở mục 3. Không tìm thấy trình duyệt → giao file HTML và nói rõ.
8. **Báo cáo bàn giao**: file đã ghi, đã kiểm gì (dòng kết quả của script), chưa kiểm gì (ví dụ "chưa xem bố cục").

| Loại báo cáo | Các phần theo thứ tự | Độ dài |
|---|---|---|
| Một trang (`one-page.html`) | Bối cảnh · Hiện trạng · Mục tiêu · Phân tích · Hành động · Theo dõi | Đúng 1 trang, khổ ngang |
| Tình hình | Tóm tắt · Tiến độ so với kế hoạch (bảng) · Rủi ro và vấn đề · Kỳ tới | 1–3 trang |
| Kỹ thuật (`report.html`) | Tóm tắt · Mục đích và phạm vi · Phương pháp và dữ liệu · Kết quả · Kết luận và bước tiếp · Phụ lục | 3–20 trang |
| Số liệu | Tóm tắt · Số chính (3–6) · Mỗi nhóm số một mục · Định nghĩa và nguồn | 2–10 trang |

(`references/report-structure.md`; mẫu riêng của người đọc thì mẫu đó thắng.)

Đầu vào: nội dung, file CSV của bạn. Đầu ra: file HTML, PDF, SVG trong thư mục bạn chỉ định. Skill không sửa file nguồn của bạn và file trong thư mục skill.

## 3. Công nghệ dùng

Ba script, chạy từ gốc dự án: `python "<thư mục skill>/scripts/<script>.py" …` (`<thư mục skill>` là "Base directory" Claude Code hiện khi nạp skill; dùng lệnh đầu tiên chạy được trong `python`, `python3`, `py -3`). Cả ba chỉ dùng thư viện chuẩn, Python 3.8 trở lên, không tải hay cài gì.

| Script | Việc | Thư viện chuẩn dùng | Mã thoát |
|---|---|---|---|
| `scripts/report_check.py FILE.html FILE.pdf [--pages N] [--quiet]` | Kiểm cấu trúc HTML (H01–H17: khối meta và các phần, bộ class đóng, miễn trừ có lý do) và PDF (P01–P07); in `FAIL\|CHECK\|WAIVED <quy tắc> <file>: <thông báo>` | `html.parser`, `re`, `zlib` | 0 không có FAIL · 1 có FAIL · 2 lỗi cách dùng |
| `scripts/html_to_pdf.py FILE.html [--out FILE.pdf] [--browser PATH] [--timeout 120] [--force] [--net-log FILE.json]` | In PDF bằng trình duyệt không giao diện (headless) | `subprocess`, `tempfile`, `shutil`, `pathlib`, `importlib.util` | 0 đã ghi · 1 lỗi chuyển · 2 lỗi cách dùng · 3 không có trình duyệt · 4 có H08 / H12, không ghi gì |
| `scripts/svg_chart.py --data FILE.csv --type bar\|line\|stacked --x COL --y COL[,COL] --title "…" --out FILE.svg [--unit U] [--source TEXT] [--lang vi\|en\|ja] [--decimal-comma] [--allow-gaps] [--force]` | Vẽ biểu đồ cột, cột nhóm (nhiều cột `--y`), đường, cột chồng | `csv`, `json`, `math`, `xml.sax.saxutils` | 0 đã ghi · 1 lỗi dữ liệu (kèm số dòng CSV) · 2 lỗi cách dùng |

Khác:
- **Trình duyệt**: Microsoft Edge, Google Chrome hoặc Chromium đã cài. Thứ tự tìm: `--browser`, biến môi trường `REPORT_BROWSER`, Edge, Chrome, Chromium ở đường dẫn cài thường gặp, rồi `PATH` (bỏ qua file trùng tên trong thư mục hiện tại).
- **Mẫu**: `templates/report.html`, `templates/one-page.html` (CSS trong `<style>`, `@page`, hộp lề trang có `counter(page)` / `counter(pages)`).
- **Token in**: `tokens/report-tokens.json` (PROPOSED): màu sao từ bảng màu sáng của skill `web` (khóa `fromWeb`), cỡ chữ theo pt, trang và khoảng cách theo mm.
- **Không có hook.**

## 4. Điểm xử lý đáng chú ý

- **Một file HTML tự chứa**: CSS bên trong, SVG đặt thẳng, không CDN, không web font, không script, không tải gì từ mạng; font là font đã cài trên máy (`references/print-layout.md`).
- **Chặn mạng hai lớp khi in**: (1) trước khi mở trình duyệt, `html_to_pdf.py` chạy quy tắc H08 (tài nguyên từ mạng: `http(s)`, `//máy`, đường dẫn UNC, `file://máy`, `url()` / `@import` trong CSS, meta refresh) và H12 (mã chạy: `<script>`, thuộc tính `on…`, `javascript:`, `<iframe>`, `<object>`, `<embed>`); có lỗi thì dừng, mã 4. (2) Trình duyệt chạy với hồ sơ tạm, tra tên máy luôn "không tìm thấy" (`--host-resolver-rules=MAP * ~NOTFOUND`), mọi yêu cầu (kể cả loopback) đẩy vào proxy không dùng được, tắt cập nhật, đồng bộ, tiện ích. `--net-log` ghi nhật ký mạng để kiểm.
- **Ghi an toàn**: in ra file tạm cạnh file đích, chỉ thay file đích khi file tạm là PDF; in lỗi thì bản cũ còn nguyên. Không ghi đè PDF có sẵn khi thiếu `--force`. Thư mục hồ sơ tạm bị xóa sau khi chạy. Tắt header / footer mặc định của trình duyệt.
- **Số liệu đúng nguồn** (`svg_chart.py`): mọi giá trị vẽ là một ô của CSV; không điền, không làm tròn thành giá trị mới, không làm mượt. Ô trống hoặc không phải số → dừng và báo số dòng; `--allow-gaps` để trống thành khoảng hở và ghi chú nguồn nói rõ. Dấu thập phân mặc định là `.`; `--decimal-comma` đọc `1234,5`. Dấu phân cách hàng nghìn không được đoán. Trục giá trị của cột và cột chồng bắt đầu từ 0. Tối đa 6 chuỗi; chuỗi đường khác nhau cả kiểu nét để đọc được khi in đen trắng. Mỗi biểu đồ có `<title>`, `<desc>` chứa các số đã vẽ và dòng nguồn (không bao giờ bị bỏ). CSV: UTF-8 (có hoặc không BOM) hoặc Shift-JIS (cp932).
- **Quy tắc kiểm HTML** (`report_check.py`): H01 thiếu `lang` · H02 thiếu `<title>` · H03 nhảy cấp tiêu đề · H04 bảng thiếu `<thead>` / `<th>` · H05 ô gộp trong thân bảng · H06 ảnh thiếu `alt`, SVG thiếu `<title>` · H07 hình / bảng thiếu chú thích (CHECK) · H08 tải từ mạng · H09 thiếu `@page` · H10 `font-family` không kết thúc bằng họ font chung (CHECK) · H11 cột số không căn phải (CHECK) · H12 mã chạy hoặc tài liệu nhúng.
- **Quy tắc kiểm PDF**: P01 không phải PDF (mã hóa: CHECK) · P02 không có trang, hoặc số trang khác `--pages` · P03 thiếu ngôn ngữ (`/Lang`) · P04 thiếu tiêu đề · P05 font không nhúng · P06 PDF không gắn thẻ (yếu cho trình đọc màn hình) · P07 ký tự vẽ bằng glyph thiếu (in ra ô trống). Bộ đọc PDF xử lý đối tượng thường, đối tượng nén và object stream.
- **Ngắt trang** (`references/print-layout.md`): tiêu đề `h1`–`h3` không đứng cuối trang; dòng bảng, hình, hộp tóm tắt không bị cắt; `orphans` / `widows` 3; tiêu đề bảng lặp lại mỗi trang (`thead { display: table-header-group; }`). Khổ A4 dọc mặc định, A4 ngang cho loại một trang và bảng rộng; lề 20 mm trên, 18 mm hai bên, 22 mm dưới.
- **Số trong bảng** (`references/tables-numbers.md`): chỉ làm tròn khi hiển thị, tổng tính từ giá trị chưa làm tròn; giá trị thiếu ghi "–" hoặc "n/a" kèm chú thích, không bao giờ ghi 0; số âm có dấu trừ, không chỉ dùng màu.
- **Nhãn bàn giao**: VERIFIED (đã kiểm bằng script hoặc bằng mắt), INFERRED, UNKNOWN.

## 5. Cài đặt

Cần: Claude Code; Python 3.8+ cho script; Edge, Chrome hoặc Chromium đã cài để xuất PDF.

**Cài riêng gói `q-design`** (`print`, `web` và các skill khác của gói đi cùng nhau):
1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `qkit-v3.1.0.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-design@qkit`
3. Mở phiên mới; gõ `/`, tìm `q-design:print`.

**Cài kiểu thư mục**, từ thư mục gói: `python setup/install.py --target <dự án>` (chạy thử), thêm `--apply`. Skill được chép vào `.claude/skills/design-print/` (14 file), gọi bằng `/design-print`. Trạng thái cài nằm ở `.design/`; bộ cài đối chiếu SHA-256 với `MANIFEST.json`, không sửa `CLAUDE.md` hay `settings.json`. Gỡ: `--uninstall --apply`; hoàn tác: `--rollback <mã>`.

**Cùng các gói khác**: không cần gói khác. Có `q-write` thì lời văn báo cáo do gói đó quyết; skill này không gọi gói đó. Màu in lấy từ bảng màu sáng của skill `web` cùng gói; test giữ hai bên bằng nhau.

**Gói portable (Windows x64)**: `qkit-v3.1.0-portable.zip` có Python 3.12 nhúng và zip của gói; `install-all.cmd --target <dự án> q-design` (chạy thử), thêm `--apply`. Trình duyệt vẫn phải có sẵn trên máy.

**Chuyển từ bản 1**: skill mới ở bản 2.0.0, bản 1 không có skill này. Dự án còn ở bản 1 thì lên 3.0.1 trước, rồi mới lên 3.1.0 ([UPGRADING](../../../../UPGRADING.md)). Từ bản 2.x: `/design:report` thành `/q-design:print`, thư mục `design-report` thành `design-print`.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

### Cấu hình
Không có khóa cấu hình riêng. Có thể đặt biến môi trường `REPORT_BROWSER` (đường dẫn trình duyệt) cho `html_to_pdf.py`. `.qkit.json` (`mode`, `language`, `approver`) không đổi cách skill chạy.

### Giới hạn (`plugins/q-design/docs/limitations.md` § 5)
- Chỉ ghi HTML và PDF; DOCX và XLSX dự kiến ở bản sau; không có kế hoạch cho PowerPoint.
- Mới thử với Microsoft Edge 155 trên Windows 10. Chưa chạy: Chrome, Chromium, macOS, Linux, trình duyệt cũ hơn.
- Đường in qua trình duyệt không hỗ trợ (theo tài liệu công khai, chưa thử): số trang trong mục lục hoặc tham chiếu chéo (`target-counter()`), chú thích cuối trang, CMYK, PDF/A, PDF/UA.
- `report_check.py` đọc cấu trúc, không xem bố cục: không phát hiện chữ tràn, bảng rộng hơn trang, nhãn biểu đồ chồng nhau, nội dung bị cắt. Cần xem các trang.
- H08 không đọc SVG hay ảnh cục bộ mà HTML trỏ tới; lớp chặn mạng của trình duyệt vẫn áp dụng cho chúng. Edge vẫn mở một socket UDP để thử IPv6, không gửi gói nào.
- Hết thời gian chờ: chỉ dừng tiến trình trình duyệt chính; thư mục hồ sơ `report-pdf-*` có thể còn lại trong thư mục tạm.
- `svg_chart.py`: chỉ cột, cột nhóm, đường, cột chồng; độ rộng nhãn là ước lượng, nhãn danh mục rất dài có thể chồng nhau.
- Chưa gọi `/q-design:print` qua Claude Code thật ở bản này.

### Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| `html_to_pdf.py` thoát mã 3 | Không tìm thấy trình duyệt: cài Edge / Chrome / Chromium, hoặc chỉ đường bằng `--browser` hay `REPORT_BROWSER`. Skill giao file HTML |
| Thoát mã 4, không có PDF | HTML có tài nguyên mạng hoặc mã chạy: chạy `report_check.py` để xem dòng H08 / H12, đưa tài nguyên vào trong file |
| PDF không bị ghi đè | Thêm `--force` |
| P07 báo ô trống | Không font nào trên máy có ký tự đó; đổi font stack hoặc ký tự |
| `svg_chart.py` dừng ở một dòng CSV | Ô trống, không phải số, hoặc có dấu phân cách hàng nghìn; sửa ô, hoặc dùng `--allow-gaps` / `--decimal-comma` |

### Kiểm thử
Từ gốc repo:
- `python -B plugins/q-design/tests/test_report.py`: cấu trúc skill, token khớp với `web`, mọi quy tắc của `report_check.py`, `svg_chart.py`, xuất PDF khi có trình duyệt. Không có trình duyệt thì ca xuất PDF bị bỏ qua và in lý do; đặt `REPORT_SKIP_BROWSER=1` để bỏ qua có chủ đích.
- `python -B plugins/q-design/tests/test_install.py`: bộ cài.
- `python tools/check.py`: mọi bước kiểm của repo.
- Câu thử kích hoạt bằng tay (so với `web` và `q-write`): `plugins/q-design/tests/report_triggers.json`, `plugins/q-design/evals/print.triggers.json`.
