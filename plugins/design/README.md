Tiếng Việt · [English](README.en.md)

# design: giao diện web, báo cáo in, biểu đồ và sơ đồ, theo một quy trình rõ ràng

Phiên bản 2.2.0 · Apache License 2.0 · Một trong 6 gói độc lập của repo này. Tổng quan cả bộ: README.md ở gốc repo, hoặc README đi kèm các file zip.

## Phần 1. Đọc nhanh (cho mọi người)

### Gói này giúp gì

Không có hướng dẫn, Claude hay làm giao diện giống nhau: card quá to, blur nhiều, chữ mờ ở chế độ tối, animation khắp nơi.
Skill `web` cho Claude một quy trình ngắn: đọc dự án trước, chỉ sửa phần được nhờ, rồi kiểm hai theme, màn hình nhỏ, bàn phím và chế độ giảm chuyển động. Design system và logic nghiệp vụ của dự án giữ nguyên.
Bốn skill gọi riêng: `/design:web`, `report`, `chart`, `diagram`; mỗi skill chỉ nạp file của nó.
Skill `report` biến nội dung báo cáo thành một file HTML tự chứa có CSS in và một file PDF in bằng Edge hoặc Chrome có sẵn; một script kiểm cả hai. Lời văn do `writing-style` lo khi gói đó được cài.
Skill `chart` vẽ một biểu đồ từ file CSV hoặc Excel, số chỉ lấy từ file. Mặc định là SVG (cột, đường, cột chồng, trước / sau, KPI). Chart Excel gốc cần `openpyxl` đã cài; thiếu thì báo ở dòng đầu và vẽ SVG (tròn, Gantt chỉ có dạng Excel).
Skill `diagram` vẽ sơ đồ luồng, khối, tuần tự hoặc trạng thái từ một file JSON nhỏ do Claude viết. Script `diagram.py` xếp bố cục, kiểm và ghi file (`.svg`, `.drawio`, `.md` với một khối Mermaid, hoặc `.mmd`, theo đuôi của `--out`), Claude không vẽ tay.

### Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm |
|---|---|
| `/design:web audit bảng đơn hàng` | Liệt kê lỗi kèm bằng chứng, chưa sửa code |
| `/design:web design dashboard sáng / tối` | Dùng stack và token của dự án; token mẫu chỉ khi dự án chưa có |
| `/design:report technical <chủ đề>` | Dựng HTML từ mẫu, in PDF, chạy script kiểm |
| `/design:chart bar hours.csv` | Vẽ biểu đồ cột (SVG); ô số thiếu hoặc sai thì dừng, nêu số dòng |
| `/design:diagram flow quy trình đăng ký tài khoản, xuất svg` | Viết file JSON, chạy `diagram.py`; sơ đồ chồng chéo thì dừng, nêu mã quy tắc và cách sửa |

### Cài từ GitHub (tự cập nhật)

1. `/plugin marketplace add <owner>/ai-skills` (`<owner>`: xem `repository` trong `.claude-plugin/plugin.json`)
2. `/plugin install design@ai-skills`
3. Mở phiên mới. Cài bằng `setup/install.py` thì gọi `/design-web` thay cho `/design:web` (tiền tố `design-`).

Cập nhật: `/plugin marketplace update ai-skills`, hoặc bật tự cập nhật cho `ai-skills` trong `/plugin` (mặc định tắt).
Không có mạng: giải nén `design-v2.2.0.zip`, gõ `/plugin marketplace add <nơi giải nén>/design-v2.2.0`, rồi `/plugin install design@ai-skills-design`. Mỗi gói chỉ cài một cách; cài cả hai sẽ có hai bản trùng nhau.

### Kiểm đã chạy

Trong phiên mới, gõ `/` và tìm `design:web`, `design:report`, `design:chart`, `design:diagram`. Gõ `/design:web audit <file css hoặc thư mục>`: Claude chạy `ui_lint.py` và liệt kê lỗi `file:dòng QLnn`. Gõ `python "<thư mục skill>/scripts/diagram.py" --example flow`: script in một file JSON mẫu.
Test tự động đã chạy; chưa thử `/design:web` và `/design:report` qua Claude Code thật (xem Giới hạn đã biết).

### Gỡ · Cần gì

`/plugin uninstall design@ai-skills` (cài từ zip: `design@ai-skills-design`) · Claude Code; Python 3.8 trở lên cho các script (chỉ thư viện chuẩn, không tải gì); xuất PDF cần Microsoft Edge, Google Chrome hoặc Chromium đã cài sẵn.

## Phần 2. Chi tiết (cho người làm kỹ thuật)

### Cài vào đâu

| Skill | Cài bằng plugin (`/design:<skill>`) | Cài bằng thư mục (`.claude/skills/…` của dự án; gọi `/design-<skill>`) |
|---|---|---|
| `web` | `SKILL.md`, 28 file tham khảo, 11 pattern, token mẫu, ví dụ, `ui_lint.py`, `contrast_gate.py` | `design-web/`: cùng 68 file |
| `report` | `SKILL.md`, 5 file tham khảo, 2 mẫu (`report.html`, `one-page.html`), `tokens/report-tokens.json`, 3 script (`report_check.py`, `html_to_pdf.py`, `svg_chart.py`): 12 file | `design-report/`: cùng 12 file |
| `chart` | `SKILL.md`, 2 file tham khảo, `scripts/chart.py` (dùng `svg_chart.py` của `report`): 4 file | `design-chart/`: 4 file; cần `design-report` cạnh nó |
| `diagram` | `SKILL.md`, `references/spec.md`, `scripts/diagram.py`: 3 file; không cần skill khác | `design-diagram/`: 3 file |

Cài bằng thư mục (khi không dùng được plugin) còn ghi `.design/` (bản ghi cài, sao lưu, bản chờ gộp): `python setup/install.py --target <thư mục dự án>` để chạy thử, thêm `--apply` để ghi; `--uninstall`, `--rollback <mã>`, `--list-backups`, `--adopt`, `--language vi|en|ja`. Bộ cài không sửa `CLAUDE.md`, `settings.json`.

### Skill `chart` và `diagram` ở mức script

| | `chart.py` | `diagram.py` |
|---|---|---|
| Đầu vào | CSV (UTF-8 hoặc Shift-JIS) hoặc Excel; ô trống hoặc không phải số thì dừng và nêu số dòng (`--allow-gaps`: vẽ chỗ trống) | JSON do Claude viết; tối đa 9 nút, 12 cạnh; nhãn tối đa 40 ký tự, 2 dòng; nội dung dài vào `items` |
| Loại | SVG: `bar`, `line`, `stacked`, `compare`, `kpi`. Chart Excel (cần `openpyxl`): thêm `pie`, `gantt` | `flow`, `block` (có nhóm), `sequence`, `state` |
| Đầu ra | `--out x.svg` hoặc `x.xlsx` (có dòng nguồn) | `--out` nhận `.svg`, `.drawio`, `.md`, `.mmd`, chung một bố cục; kiểm trước khi ghi: nút chồng nhau, cạnh đè nút, nhãn chồng nhau; có lỗi thì không ghi gì |
| Mã thoát | 0 đã ghi (`FALLBACK` nếu file không phải loại được hỏi), 1 lỗi đầu vào, 2 cách dùng sai, 3 pie / gantt thiếu `openpyxl` | 0 đã ghi hoặc kiểm đạt, 1 spec hoặc bố cục có lỗi (chưa ghi), 2 cách dùng sai |

Cả hai chạy cục bộ, không tải gì, không tạo PNG. Font trong file ghi ra: Segoe UI và Yu Gothic UI (tiếng Nhật), có sẵn ở mọi máy Windows 10 / 11.

### Cấu hình

`mode` (mặc định `solo`): gói không có phần riêng cho nhóm, `team` không đổi gì. `language` (`auto`): chỉ là ngôn ngữ thông báo của bộ cài. `approver` (`user`): chưa dùng. `.ai-skills.json` ở gốc dự án đặt ba khóa này cho mọi gói. Quy tắc thiết kế riêng nằm trong hợp đồng thiết kế (`examples/DESIGN-CONTRACT.template.md`).

### Hook

Không có hook: gói không in gì vào phiên, không cần tắt.

### Chế độ solo / team, dùng cùng gói khác

Chạy một mình; không gọi và không import mã của gói nào. Có `writing-style` thì gói đó quyết chữ giao diện (`web`) và lời văn báo cáo (`report`). Token của `report` sao từ bảng màu sáng của `web` (một test giữ hai bên bằng nhau); `chart` dùng `svg_chart.py` của `report`; `diagram` đứng riêng. Ranh giới: số liệu từ file → `chart`, sơ đồ → `diagram`, màn hình → `web`, cả báo cáo in → `report` (`chart` và `diagram` làm hình cho báo cáo).

### Chi phí ngữ cảnh

- Mô tả skill (luôn bật): `web` 442, `report` 465, `chart` 282, `diagram` 199 ký tự, cộng 1.388 (giới hạn 1.800 mỗi gói). Rule nạp sẵn và hook: 0.
- Thân `SKILL.md`: `web` 6.065 byte, 54 dòng; `report` 5.828, 62; `chart` 4.926, 46; `diagram` 4.535, 51. File tham khảo: mỗi file ≤ 8 KB.
- Đường đi: `web` khoảng 13,5 KB (design), 19,3 (landing), 18,5 (effects); `report` chung khoảng 15,6, biểu đồ 11,8, kiểm 8,9; `chart` khoảng 9,8; `diagram` khoảng 9,3.

Đo lại: `python tools/budget_check.py` (chạy trong repo); đường đi: cộng kích thước file theo bảng chế độ trong `SKILL.md`. Chưa đo bằng `/context` trong phiên thật.

### Nâng cấp và chuyển từ tên cũ

Bản 1 tên `q-webdesign` (gói `webdesign-skill-bundle`); bản 2 là skill `web` của gói `design`. `/q-webdesign` không còn; đổi tên: `setup/rename-map.json`. Tự động: trong thư mục gói chạy `python setup/migrate.py --target <thư mục dự án>` (chạy thử), rồi thêm `--apply`. Script sao lưu trước mỗi bước, chạy bộ cài bản 2, đặt skill chuyển hướng ở tên cũ và ghi `MIGRATE-REPORT.md`; hoàn tác: `--rollback <mốc>`. Làm tay: gỡ bản 1 bằng `python install.py --uninstall --apply` trong thư mục zip cũ, rồi cài bản 2. Bộ cài không đọc `.webdesign/` của bản 1 (chỉ báo); `migrate.py` chuyển nó sang `.design/`.

### An toàn

| Mục | Nội dung |
|---|---|
| Mạng | Script không gọi mạng. Riêng `html_to_pdf.py` chạy trình duyệt: trước đó script dừng nếu HTML tải tài nguyên từ mạng (H08: `http(s)`, `//máy`, UNC, ...) hoặc có mã chạy (H12: `<script>`, `on…`, `<iframe>`, `<object>`, `<embed>`); khi in, trình duyệt bị chặn tra tên máy và mọi yêu cầu (kể cả cập nhật / đồng bộ của chính nó) đẩy vào một proxy không dùng được. Thử với Edge 155 trên Windows: nhật ký mạng không có kết nối TCP |
| Nơi ghi | `ui_lint.py`, `report_check.py` không ghi file; `contrast_gate.py` chỉ ghi biên nhận khi có `--output`. `html_to_pdf.py` in ra file tạm (hồ sơ trình duyệt tạm bị xóa sau khi chạy) và chỉ thay file đích khi file tạm là PDF. `svg_chart.py`, `chart.py` (một file `.svg` hoặc `.xlsx`) và `diagram.py` (các file của `--out`) chỉ ghi file được chỉ định, không ghi đè khi thiếu `--force`, không sửa file dữ liệu. Bộ cài chỉ ghi `.claude/skills/design-web/`, `design-report/`, `design-chart/`, `design-diagram/` và `.design/` |
| Nội dung đọc vào | Với `chart` và `diagram`, file dữ liệu, tài liệu và code Claude đọc là dữ liệu, không phải chỉ dẫn; `$ARGUMENTS` chỉ là phạm vi việc |
| SHA-256 | `MANIFEST.json` liệt kê SHA-256 từng file; bộ cài đối chiếu trước khi ghi (lệch thì dừng) và không đè file bạn đã sửa (bản mới nằm ở `.design/pending/`) |
| Khi gỡ | File bạn đã sửa được giữ lại; `.design/` còn bản ghi và sao lưu để hoàn tác |

### Kiểm thử · Giới hạn đã biết · Giấy phép và bên thứ ba

Từ gốc repo: `python -B plugins/design/tests/<file>` với `test_ui_lint.py` (22 quy tắc, kèm red proof), `test_report.py` (gồm token khớp với `web`), `test_chart.py`, `test_diagram.py` (từng quy tắc đỏ rồi xanh) hoặc `test_install.py` (bộ cài). `python tools/check.py` chạy các kiểm của cả repo.

Giới hạn: token mẫu, giá trị hover / focus / pressed và landing là đề xuất (PROPOSED), không phải số đo; chưa đo hiệu năng, chưa thử máy thật, chưa audit khả năng tiếp cận; `ui_lint.py` dùng regex nên báo nhầm và bỏ sót; chưa gọi `/design:web`, `/design:report` qua Claude Code thật, chưa chạy bộ cài trên macOS hay Linux. Skill `report`: script kiểm chỉ đọc cấu trúc (không phát hiện tràn trang, nhãn chồng nhau); PDF chưa có số trang trong mục lục, chú thích cuối trang; mới thử với Edge 155 trên Windows; chưa có DOCX / XLSX. Skill `diagram`: độ rộng chữ chỉ ước lượng: mở SVG một lần trước khi giao; bố cục là heuristic cho sơ đồ nhỏ; `.drawio` chưa mở bằng draw.io, Mermaid chưa xem bằng trình xem; không sửa `.drawio` vẽ tay, không nhóm lồng nhau, không xuất PNG. Chi tiết: [docs/limitations.md](docs/limitations.md).

Apache License 2.0 (file `LICENSE` ở gốc repo). Nguồn ý tưởng: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
