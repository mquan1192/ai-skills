Tiếng Việt · [English](README.en.md)

# design: giao diện web và báo cáo in được, theo một quy trình rõ ràng

Phiên bản 2.1.0 · Apache License 2.0 · Một trong 4 gói độc lập của repo này. Tổng quan cả bộ: README.md ở gốc repo, hoặc README đi kèm các file zip.

## Phần 1. Đọc nhanh (cho mọi người)

### Gói này giúp gì

Không có hướng dẫn, Claude hay làm giao diện giống nhau: card quá to, blur quá nhiều, chữ mờ ở chế độ tối, chỗ nào cũng có animation.
Skill `web` cho Claude một quy trình ngắn: đọc dự án trước, chỉ sửa phần được nhờ, rồi kiểm cả hai theme, màn hình nhỏ, bàn phím và chế độ giảm chuyển động trước khi báo xong.
Dự án của bạn giữ nguyên design system và logic nghiệp vụ.
Gói `design` gồm nhiều skill, mỗi skill gọi riêng (`/design:<skill>`) và chỉ nạp file của chính nó; bản này có hai skill: `web` và `report`.
Skill `report` biến nội dung báo cáo thành một file HTML tự chứa có CSS in, và một file PDF in bằng Edge hoặc Chrome đã có trên máy. Biểu đồ là SVG tĩnh vẽ từ file CSV; một script kiểm file HTML và PDF. Lời văn của báo cáo do skill viết (`writing-style`) lo khi gói đó được cài.

### Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm |
|---|---|
| `/design:web audit bảng đơn hàng` | Liệt kê lỗi kèm bằng chứng, chưa sửa code |
| `/design:web design dashboard sáng / tối` | Dùng stack và token của dự án; chỉ dùng token mẫu khi dự án chưa có |
| `/design:web responsive sửa tràn ngang ở 390 px` | Sửa bố cục, giữ thao tác và handler của bảng |
| `/design:web theme sửa tương phản modal ở chế độ tối` | Đo tương phản bằng số, kiểm lại chế độ sáng |
| `/design:report technical <chủ đề>` | Dựng HTML từ mẫu, in PDF, chạy script kiểm |
| `/design:report chart hours.csv` | Vẽ biểu đồ SVG tĩnh; số chỉ lấy từ file |
| `/design:report check report.pdf` | In các dòng FAIL / CHECK kèm mã quy tắc |

**Sơ đồ: hai skill của gói**

```mermaid
flowchart TD
    D["design"] --> W["web<br/>design:web"]
    D --> R["report<br/>design:report"]
    W --> W1["Đọc dự án,<br/>chọn chế độ"]
    W1 --> W2["Sửa nhỏ, nhất quán"]
    W2 --> W3["Kiểm: 2 theme, màn nhỏ,<br/>bàn phím, giảm động"]
    R --> R1["HTML từ mẫu<br/>+ biểu đồ SVG từ CSV"]
    R1 --> R2["report_check.py"]
    R2 --> R3["PDF bằng<br/>Edge hoặc Chrome"]
    R3 --> R4["Kiểm lại PDF"]
```

### Cài trong 3 bước

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.1.0.zip`; từ GitHub: `<owner>/ai-skills`)
2. `/plugin install design@ai-skills`
3. Mở phiên mới.

### Kiểm đã chạy

Mở phiên mới, gõ `/` rồi tìm `design:web` và `design:report` trong danh sách skill. Gõ `/design:web audit <file css hoặc thư mục>`: Claude chạy `ui_lint.py` và liệt kê lỗi dạng `file:dòng QLnn`.
Test tự động của gói (script, bộ cài) đã chạy, gồm `report_check.py` và `html_to_pdf.py`; chưa thử `/design:web` và `/design:report` qua Claude Code thật ở bản này (xem Giới hạn đã biết).

### Gỡ · Cần gì

`/plugin uninstall design@ai-skills` · Claude Code; Python 3.8 trở lên cho các script (chỉ dùng thư viện chuẩn, không tải gì); xuất PDF cần Microsoft Edge, Google Chrome hoặc Chromium đã cài sẵn.

## Phần 2. Chi tiết (cho người làm kỹ thuật)

### Cài vào đâu

| Nơi ghi | Nội dung |
|---|---|
| Cài bằng plugin: thư mục plugin do Claude Code quản lý | Skill `web`: `SKILL.md`, 28 file tham khảo, 11 pattern, token mẫu, ví dụ, `scripts/ui_lint.py`, `scripts/contrast_gate.py` |
| Cài bằng thư mục: `.claude/skills/design-web/` của dự án | Cùng 68 file của skill |
| Cài bằng plugin: skill `report` | `SKILL.md`, 5 file tham khảo, 2 mẫu (`report.html`, `one-page.html`), `tokens/report-tokens.json`, 3 script (`report_check.py`, `html_to_pdf.py`, `svg_chart.py`): 12 file |
| Cài bằng thư mục: `.claude/skills/design-report/` của dự án | Cùng 12 file của skill `report`; gọi bằng `/design-report` |
| Cài bằng thư mục: `.design/` của dự án | Bản ghi cài, bản sao lưu, bản mới chờ gộp |

Cài bằng thư mục (máy không dùng được plugin): `python setup/install.py --target <thư mục dự án>` để chạy thử, thêm `--apply` để ghi; `--uninstall`, `--rollback <mã>`, `--list-backups`, `--adopt`, `--language vi|en|ja`. Bộ cài không sửa `CLAUDE.md` hay `settings.json`. Cài kiểu này thì skill nằm ở `.claude/skills/design-web/` và gọi bằng `/design-web`.

### Cấu hình

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | Gói không có phần riêng cho nhóm; giá trị `team` không đổi gì |
| `language` | `auto` | Chỉ là ngôn ngữ thông báo của bộ cài; Claude trả lời theo ngôn ngữ bạn viết |
| `approver` | `user` | Chưa dùng |

File chung `.ai-skills.json` ở gốc dự án có thể đặt ba khóa này cho mọi gói. Quy tắc thiết kế riêng của dự án nằm trong file hợp đồng thiết kế (`examples/DESIGN-CONTRACT.template.md`), không phải trong cấu hình.

### Hook

| Sự kiện | Khi nào in | Số ký tự tối đa | Cách tắt |
|---|---|---|---|
| Không có hook | Không bao giờ | 0 | Không cần |

### Chế độ solo / team, dùng cùng gói khác

Chạy một mình, không cần gói khác và không cần phiên khác. Gói không gọi và không import mã của gói nào. Có thể dùng kèm `writing-style`: chữ trên giao diện (`web`) và lời văn báo cáo (`report`) do gói đó quyết khi đã cài; gói này không gọi gói đó. Hai skill của gói dùng chung bảng màu: token của `report` sao từ bảng màu sáng của `web`, và một test của gói giữ hai bên bằng nhau.

### Chi phí ngữ cảnh

| Lớp | Luôn bật | Khi kích hoạt | Cách đo lại |
|---|---|---|---|
| Mô tả skill | `web` 442 ký tự, `report` 471 ký tự (cộng 913 trên giới hạn 1.800 của mỗi gói) | 0 | `python tools/budget_check.py` |
| Rule nạp sẵn, hook | 0 | 0 | `python tools/budget_check.py` |
| Thân `SKILL.md` | 0 | `web`: 6.118 byte, 54 dòng; `report`: 5.600 byte, 61 dòng | `python tools/budget_check.py` |
| File tham khảo | 0 | Mỗi file ≤ 8 KB, đọc theo chế độ | `python tools/budget_check.py` |
| Đường đi thường gặp (`SKILL.md` + file đọc trước) | 0 | khoảng 14 KB (design), 20 KB (landing), 19 KB (effects) | cộng kích thước file theo bảng chế độ trong `SKILL.md` |
| Đường đi của `report` (đọc theo chế độ) | 0 | chung (`SKILL.md` + report-structure + print-layout + tables-numbers) khoảng 15,6 KB; biểu đồ khoảng 11,8 KB; kiểm khoảng 8,4 KB | cộng kích thước file theo bảng chế độ trong `SKILL.md` của `report` |

Chưa đo bằng `/context` trong phiên thật.

### Nâng cấp và chuyển từ tên cũ

Bản 1 tên `q-webdesign` (gói `webdesign-skill-bundle`, thư mục `.claude/skills/q-webdesign/`). Bản 2 là skill `web` của gói `design` (`/design:web`; cài bằng thư mục: `/design-web`); bảng đổi tên nằm ở `setup/rename-map.json`. Chuyển tự động: trong thư mục gói chạy `python setup/migrate.py --target <thư mục dự án>` (chạy thử, chưa ghi gì), rồi thêm `--apply`. Script sao lưu trước mỗi bước, đổi bản ghi cài bản 1 sang bản 2, chạy bộ cài bản 2, đặt skill chuyển hướng ở tên cũ và ghi `MIGRATE-REPORT.md`; hoàn tác: `--rollback <mốc>`. Làm tay thay vào đó: gỡ bản 1 bằng `python install.py --uninstall --apply` trong thư mục zip cũ, rồi cài bản 2. Lệnh `/q-webdesign` không còn; dùng `/design:web`. Thư mục trạng thái của bộ cài là `.design/`; bộ cài không đọc thư mục trạng thái `.webdesign/` của bản 1 (`q-webdesign`) mà chỉ báo một dòng; `migrate.py` chuyển nó sang `.design/`.

### An toàn

| Mục | Nội dung |
|---|---|
| Mạng | Script không gọi mạng; chỉ dùng thư viện chuẩn. Riêng `html_to_pdf.py` chạy trình duyệt: trước khi chạy, script kiểm HTML và dừng nếu HTML tải tài nguyên từ mạng (quy tắc H08: `http(s)`, `//máy`, đường dẫn mạng UNC của Windows, ...) hoặc có mã chạy (H12: `<script>`, thuộc tính `on…`, `<iframe>`, `<object>`, `<embed>`); khi in, trình duyệt bị chặn tra tên máy và mọi yêu cầu bị đẩy vào một proxy không dùng được, cùng với lưu lượng cập nhật / đồng bộ của chính trình duyệt. Đã thử với Edge 155 trên Windows: nhật ký mạng của trình duyệt không có kết nối TCP nào |
| Nơi ghi | `ui_lint.py` không ghi file. `contrast_gate.py` chỉ ghi biên nhận khi có `--output`. `html_to_pdf.py` chạy trình duyệt đã cài ở chế độ không giao diện với thư mục hồ sơ tạm và xóa thư mục đó sau khi chạy; in ra file tạm cạnh file đích, chỉ thay file đích khi file tạm là PDF (in lỗi thì bản cũ còn nguyên); chỉ ghi file PDF được chỉ định và không ghi đè khi thiếu `--force`. `svg_chart.py` chỉ ghi file SVG được chỉ định. `report_check.py` không ghi gì. Bộ cài chỉ ghi `.claude/skills/design-web/`, `.claude/skills/design-report/` và `.design/` |
| SHA-256 | `MANIFEST.json` liệt kê SHA-256 từng file của gói; bộ cài đối chiếu với danh sách này trước khi ghi (lệch thì dừng, chưa ghi gì), lưu SHA-256 vào bản ghi cài và không đè file bạn đã sửa (bản mới nằm ở `.design/pending/`) |
| Khi gỡ | File bạn đã sửa được giữ lại; `.design/` còn bản ghi và bản sao lưu để hoàn tác |

### Kiểm thử · Giới hạn đã biết · Giấy phép và bên thứ ba

Chạy từ gốc repo: `python -B plugins/design/tests/test_ui_lint.py` (22 quy tắc của `ui_lint.py`, hai script, kèm red proof), `python -B plugins/design/tests/test_report.py` (skill `report`: quy tắc của script kiểm, script biểu đồ, xuất PDF khi có trình duyệt, token khớp với `web`) và `python -B plugins/design/tests/test_install.py` (bộ cài). `python tools/check.py` chạy các kiểm của cả repo, gồm test của mọi gói.

Giới hạn: mọi token mẫu, giá trị hover / focus / pressed và giá trị landing là đề xuất (PROPOSED), không phải số đo; chưa đo hiệu năng, chưa thử trên thiết bị thật, chưa audit đầy đủ khả năng tiếp cận; `ui_lint.py` dùng regex nên có báo nhầm và bỏ sót; chưa gọi `/design:web` và `/design:report` qua Claude Code thật và chưa chạy bộ cài trên macOS hay Linux. Skill `report`: script kiểm chỉ đọc cấu trúc, không xem bố cục (không phát hiện tràn trang, nhãn chồng nhau); PDF từ trình duyệt không có số trang trong mục lục và không có chú thích cuối trang; mới thử với Edge 155 trên Windows; chưa có DOCX / XLSX ở bản này. Chi tiết: [docs/limitations.md](docs/limitations.md).

Giấy phép Apache License 2.0 (file `LICENSE` ở gốc repo). Các nguồn ý tưởng: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
