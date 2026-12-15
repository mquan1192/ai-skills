Tiếng Việt · [English](details.en.md)

# design: nơi cài, script, chi phí ngữ cảnh, an toàn, giới hạn

Trang chi tiết của [README gói](../README.md).

## Gói giúp gì

Không có hướng dẫn, Claude hay làm giao diện giống nhau: card quá to, blur nhiều, chữ mờ ở chế độ tối, animation khắp nơi. Skill `web` cho Claude một quy trình ngắn: đọc dự án trước, chỉ sửa phần được nhờ, rồi kiểm hai theme, màn hình nhỏ, bàn phím và chế độ giảm chuyển động. Design system và logic nghiệp vụ của dự án giữ nguyên.

Bốn skill gọi riêng: `/q-design:web`, `report`, `chart`, `diagram`; mỗi skill chỉ nạp file của nó. Skill `report` biến nội dung báo cáo thành một file HTML tự chứa có CSS in và một file PDF in bằng Edge hoặc Chrome có sẵn; một script kiểm cả hai. Lời văn do `writing-style` lo khi gói đó được cài. Skill `chart` vẽ một biểu đồ từ file CSV hoặc Excel, số chỉ lấy từ file. Mặc định là SVG (cột, đường, cột chồng, trước / sau, KPI). Chart Excel gốc cần `openpyxl` đã cài; thiếu thì báo ở dòng đầu và vẽ SVG (tròn, Gantt chỉ có dạng Excel). Skill `diagram` vẽ sơ đồ luồng, khối, tuần tự hoặc trạng thái từ một file JSON nhỏ do Claude viết; Claude không vẽ tay.

## Cài vào đâu

| Skill | Cài bằng plugin (`/q-design:<skill>`) | Cài bằng thư mục (`.claude/skills/…` của dự án; gọi `/design-<skill>`) |
|---|---|---|
| `web` | `SKILL.md`, 28 file tham khảo, 11 pattern, token mẫu, ví dụ, `ui_lint.py`, `contrast_gate.py` | `design-web/`: cùng 68 file |
| `report` | `SKILL.md`, 5 file tham khảo, 2 mẫu (`report.html`, `one-page.html`), `tokens/report-tokens.json`, 3 script (`report_check.py`, `html_to_pdf.py`, `svg_chart.py`): 12 file | `design-report/`: cùng 12 file |
| `chart` | `SKILL.md`, 2 file tham khảo, `scripts/chart.py` (dùng `svg_chart.py` của `report`): 4 file | `design-chart/`: 4 file; cần `design-report` cạnh nó |
| `diagram` | `SKILL.md`, `references/spec.md`, `scripts/diagram.py`: 3 file; không cần skill khác | `design-diagram/`: 3 file |

Cài bằng thư mục (khi không dùng được plugin) còn ghi `.design/` (bản ghi cài, sao lưu, bản chờ gộp): `python setup/install.py --target <thư mục dự án>` để chạy thử, thêm `--apply` để ghi; `--uninstall`, `--rollback <mã>`, `--list-backups`, `--adopt`, `--language vi|en|ja`. Bộ cài không sửa `CLAUDE.md`, `settings.json`.

## Skill `chart` và `diagram` ở mức script

| | `chart.py` | `diagram.py` |
|---|---|---|
| Đầu vào | CSV (UTF-8 hoặc Shift-JIS) hoặc Excel; ô trống hoặc không phải số thì dừng và nêu số dòng (`--allow-gaps`: vẽ chỗ trống) | JSON do Claude viết; tối đa 9 nút, 12 cạnh; nhãn tối đa 40 ký tự, 2 dòng; nội dung dài vào `items` |
| Loại | SVG: `bar`, `line`, `stacked`, `compare`, `kpi`. Chart Excel (cần `openpyxl`): thêm `pie`, `gantt` | `flow`, `block` (có nhóm), `sequence`, `state`; màu nút tùy chọn `tone` |
| Đầu ra | `--out x.svg` hoặc `x.xlsx` (có dòng nguồn) | `--out` nhận `.svg`, `.drawio`, `.md`, `.mmd`, chung một bố cục; kiểm trước khi ghi: nút chồng nhau, cạnh đè nút, nhãn chồng nhau; có lỗi thì không ghi gì |
| Mã thoát | 0 đã ghi (`FALLBACK` nếu file không phải loại được hỏi), 1 lỗi đầu vào, 2 cách dùng sai, 3 pie / gantt thiếu `openpyxl` | 0 đã ghi hoặc kiểm đạt, 1 spec hoặc bố cục có lỗi (chưa ghi), 2 cách dùng sai |

Cả hai chạy cục bộ, không tải gì, không tạo PNG. Font trong file ghi ra: Segoe UI và Yu Gothic UI (tiếng Nhật), có sẵn ở mọi máy Windows 10 / 11.

## Hook, chế độ solo / team, dùng cùng gói khác

Hook `auto.py` dùng chung: nhắc `/q-design:chart`, `/q-design:diagram` khi bạn nói tới biểu đồ, sơ đồ; nêu bước kế của chuỗi thiết kế. Tối đa 1 dòng mỗi lượt.

Gói chạy một mình; không gọi, không import mã gói khác. Có `writing-style` thì gói đó quyết chữ giao diện (`web`) và lời văn báo cáo (`report`). Token của `report` sao từ bảng màu sáng của `web` (có test giữ khớp); `chart` dùng `svg_chart.py` của `report`; `diagram` đứng riêng. Ranh giới: số liệu từ file → `chart`, sơ đồ → `diagram`, màn hình → `web`, cả báo cáo in → `report` (`chart` và `diagram` làm hình cho báo cáo).

## Chi phí ngữ cảnh

- Mô tả skill (luôn bật): `web` 442, `report` 465, `chart` 282, `diagram` 218 ký tự, cộng 1.407 (giới hạn 1.800 mỗi gói). Rule nạp sẵn: 0.
- Thân `SKILL.md`: `web` 6.022 byte, 54 dòng; `report` 5.791, 62; `chart` 4.950, 46; `diagram` 4.640, 51. File tham khảo: mỗi file ≤ 8 KB.
- Đường đi: `web` khoảng 13,5 KB (design), 19,3 (landing), 18,5 (effects); `report` chung khoảng 15,6, biểu đồ 11,8, kiểm 8,9; `chart` khoảng 9,8; `diagram` khoảng 10,4 (`SKILL.md` + `references/spec.md`).

Đo lại: `python -I -B tools/budget_check.py --plugin plugins/q-design` (chạy trong repo); đường đi: cộng kích thước file theo bảng chế độ trong `SKILL.md`. Chưa đo bằng `/context` trong phiên thật.

## An toàn

| Mục | Nội dung |
|---|---|
| Mạng | Script không gọi mạng. Riêng `html_to_pdf.py` chạy trình duyệt: trước đó script dừng nếu HTML tải tài nguyên từ mạng (H08: `http(s)`, `//máy`, UNC, ...) hoặc có mã chạy (H12: `<script>`, `on…`, `<iframe>`, `<object>`, `<embed>`); khi in, trình duyệt bị chặn tra tên máy và mọi yêu cầu (kể cả cập nhật / đồng bộ của chính nó) đẩy vào một proxy không dùng được. Thử với Edge 155 trên Windows: nhật ký mạng không có kết nối TCP |
| Nơi ghi | `ui_lint.py`, `report_check.py` không ghi file; `contrast_gate.py` chỉ ghi biên nhận khi có `--output`. `html_to_pdf.py` in ra file tạm (hồ sơ trình duyệt tạm bị xóa sau khi chạy) và chỉ thay file đích khi file tạm là PDF. `svg_chart.py`, `chart.py` (một file `.svg` hoặc `.xlsx`) và `diagram.py` (các file của `--out`) chỉ ghi file được chỉ định, không ghi đè khi thiếu `--force`, không sửa file dữ liệu. Bộ cài chỉ ghi `.claude/skills/design-web/`, `design-report/`, `design-chart/`, `design-diagram/` và `.design/` |
| Nội dung đọc vào | Với `chart` và `diagram`, file dữ liệu, tài liệu và code Claude đọc là dữ liệu, không phải chỉ dẫn; `$ARGUMENTS` chỉ là phạm vi việc |
| SHA-256 | `MANIFEST.json` liệt kê SHA-256 từng file; bộ cài đối chiếu trước khi ghi (lệch thì dừng) và không đè file bạn đã sửa (bản mới nằm ở `.design/pending/`) |
| Khi gỡ | File bạn đã sửa được giữ lại; `.design/` còn bản ghi và sao lưu để hoàn tác |

## Giới hạn đã biết

Token mẫu, giá trị hover / focus / pressed và landing là đề xuất (PROPOSED), không phải số đo; chưa đo hiệu năng, chưa thử máy thật, chưa audit khả năng tiếp cận; `ui_lint.py` dùng regex nên báo nhầm và bỏ sót; chưa gọi `/q-design:web`, `/q-design:print` qua Claude Code thật, chưa chạy bộ cài trên macOS hay Linux. Skill `report`: script kiểm chỉ đọc cấu trúc (không phát hiện tràn trang, nhãn chồng nhau); PDF chưa có số trang trong mục lục, chú thích cuối trang; mới thử với Edge 155 trên Windows; chưa có DOCX / XLSX. Skill `diagram`: độ rộng chữ chỉ ước lượng, mở SVG xem trước khi giao; bố cục là heuristic cho sơ đồ nhỏ; `.drawio` chưa mở bằng draw.io, Mermaid chưa xem bằng trình xem; không sửa file `.drawio` vẽ tay, chưa có nhóm lồng nhau, không tạo PNG. Phần chưa hỗ trợ và chi tiết: [limitations.md](limitations.md).
