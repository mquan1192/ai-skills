Tiếng Việt · [English](README.en.md)

# 🎨 design: giao diện web, báo cáo in, biểu đồ và sơ đồ, theo một quy trình rõ ràng

Phiên bản 2.3.1 · Apache License 2.0 · Một trong các gói độc lập của repo này; chạy riêng, không gọi mã gói khác. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Bốn skill: `web` thiết kế và soát giao diện, `report` dựng báo cáo HTML + PDF để in, `chart` vẽ biểu đồ từ CSV / Excel, `diagram` vẽ sơ đồ từ một spec JSON |
| Hợp khi | Dashboard, màn hình ứng dụng, landing page sáng / tối; báo cáo in; biểu đồ có số lấy đúng từ file; sơ đồ luồng, khối, tuần tự, trạng thái cho README hay tài liệu |
| Không hợp khi | Lời văn của giao diện, báo cáo (gói `writing-style`); soát tài liệu thiết kế (gói `review`); gộp, tách, điền PDF |
| Tự chạy khi | Skill tự chạy khi yêu cầu khớp mô tả; hook `auto.py` nhắc `/design:chart`, `/design:diagram` khi bạn nói tới biểu đồ, sơ đồ và nêu bước kế của chuỗi thiết kế |
| Ghi vào đâu | Chỉ file được chỉ định (`--out`, file PDF đích); cài kiểu thư mục còn ghi `.claude/skills/design-*/` và `.design/`; hook ghi trạng thái ở `~/.claude/ai-skills/state` |
| Cần gì | Claude Code, Python 3.8 trở lên (chỉ thư viện chuẩn); PDF cần Edge, Chrome hoặc Chromium đã cài; chart Excel cần `openpyxl` đã cài |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/design:web audit bảng đơn hàng` | Chạy `ui_lint.py`, liệt kê lỗi kèm bằng chứng, chưa sửa code | Dòng `ui_lint: 3 finding(s) in 1 file(s) checked`, rồi mỗi lỗi `file:dòng QLnn …` |
| `/design:web design dashboard sáng / tối` | Dùng stack và token của dự án; token mẫu chỉ khi dự án chưa có | Code giao diện đã kiểm hai theme, màn hình nhỏ, bàn phím, giảm chuyển động |
| `/design:report technical <chủ đề>` | Dựng HTML từ mẫu, in PDF, chạy `report_check.py` | File HTML, file PDF và dòng kết quả kiểm |
| `/design:chart bar hours.csv` | Vẽ biểu đồ cột SVG; ô số thiếu hoặc sai thì dừng, nêu số dòng | `OK: hours.svg (bar, 2 categories, 1 series) · Nguồn: h.csv · …` |
| `/design:diagram flow quy trình đăng ký tài khoản, xuất svg` | Viết spec JSON, chạy `diagram.py`; lỗi thì nêu mã quy tắc và cách sửa | `OK flow: 9 nodes, 10 edges, 0 crossing(s), …` rồi `wrote <tên>.svg` |

Cài bằng `setup/install.py` thì gọi `/design-web` thay cho `/design:web` (tiền tố `design-`).

## 🔬 Bên trong chạy thế nào

![Hình: bốn skill của design và đầu ra của chúng](docs/img/d1-skills-outputs.vi.svg)

Hình vẽ từ spec cùng tên (`docs/img/d1-skills-outputs.vi.json`); hình dưới từ `docs/img/d2-diagram-run.vi.json`, cả hai bằng skill `diagram`.

```mermaid
---
title: "diagram.py vẽ một hình"
---
flowchart TD
    spec[/"Spec JSON do Claude viết<br/>• tối đa 9 nút, 12 cạnh"/]
    s["Kiểm spec S01–S07<br/>• JSON, khóa, giới hạn, nhãn ≤ 40 ký tự"]
    sok{"Spec đạt?"}
    lay["Xếp bố cục<br/>• hướng TB hoặc LR"]
    l["Kiểm bố cục L01–L05<br/>• nút chồng, cạnh đè nút<br/>• nhãn chồng, cạnh trùng"]
    lok{"Bố cục đạt?"}
    fail(["Thoát 1, không ghi gì<br/>• sửa spec theo dòng Fix:"])
    write[("Ghi file của --out<br/>• .svg, .drawio, .md, .mmd<br/>• không ghi đè khi thiếu --force")]
    ok(["Thoát 0"])
    spec --> s
    s --> sok
    sok -->|"có"| lay
    sok -->|"không"| fail
    lay --> l
    l --> lok
    lok -->|"có"| write
    lok -->|"không"| fail
    write --> ok
```

1. `web` đọc dự án trước, chỉ sửa phần được nhờ; `skills/web/scripts/ui_lint.py` dò 22 quy tắc CSS / HTML (mã `QLnn`), `contrast_gate.py` kiểm tương phản các cặp màu được nêu.
2. `report` dựng một file HTML tự chứa có CSS in từ mẫu; `html_to_pdf.py` in PDF bằng trình duyệt có sẵn sau khi chặn mọi tải từ mạng; `report_check.py` kiểm cả HTML và PDF.
3. `chart` đọc CSV (UTF-8 hoặc Shift-JIS) hoặc Excel; ô trống hay không phải số thì dừng và nêu số dòng. `chart.py` vẽ SVG qua `svg_chart.py` của `report`, hoặc chart Excel khi có `openpyxl`.
4. `diagram` nhận spec JSON do Claude viết; `diagram.py` kiểm spec (S01–S07), xếp bố cục, kiểm bố cục (L01–L05) rồi mới ghi file. Có lỗi thì thoát 1, không ghi gì.
5. Chi tiết script, nơi cài và bảng an toàn đầy đủ: [docs/details.md](docs/details.md). Giới hạn chi tiết: [docs/limitations.md](docs/limitations.md).

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `web` | Thiết kế, soát, hoàn thiện giao diện web; giữ design system của dự án | [README skill](skills/web/README.md) |
| ⚡ Tự chạy | skill `report` | Báo cáo in: bố cục trang, bảng, biểu đồ tĩnh; HTML có CSS in, PDF, kiểm | [README skill](skills/report/README.md) |
| ⚡ Tự chạy | skill `chart` | Biểu đồ cột, đường, KPI từ CSV / Excel ra SVG hoặc chart Excel; số lấy đúng từ file | [SKILL.md](skills/chart/SKILL.md) |
| ⚡ Tự chạy | skill `diagram` | Sơ đồ flowchart, khối, tuần tự, trạng thái ra SVG, draw.io, Mermaid; kiểm bố cục trước khi ghi | [SKILL.md](skills/diagram/SKILL.md) |
| 🪝 Hook | `hooks/auto.py` | Tối đa 1 dòng mỗi lượt, chỉ khi khớp; dùng chung cả bộ | [Tự động nhắc skill](../../docs/guide/auto.md) (trên GitHub) |
| 📜 Script | `ui_lint.py`, `contrast_gate.py` (`web`) | Lint CSS / HTML / JSX / TSX; kiểm độ tương phản màu | [README skill](skills/web/README.md) |
| 📜 Script | `html_to_pdf.py`, `report_check.py`, `svg_chart.py` (`report`) | In PDF bằng Edge / Chrome có sẵn; kiểm báo cáo; biểu đồ SVG tĩnh | [README skill](skills/report/README.md) |
| 📜 Script | `chart.py` (`chart`), `diagram.py` (`diagram`) | Vẽ biểu đồ; vẽ sơ đồ (các hình của README này vẽ bằng nó) | [docs/details.md](docs/details.md) |
| 📜 Script | `setup/install.py`, `setup/migrate.py` | Cài kiểu thư mục; chuyển từ bản 1 | [docs/details.md](docs/details.md) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.3.1.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install design@ai-skills`
3. Mở phiên mới. Máy không dùng được plugin: giải nén `design-v2.3.1.zip`, chạy `python setup/install.py --target <thư mục dự án>` (chạy thử), thêm `--apply` để ghi.

Cập nhật: `/plugin marketplace update ai-skills`, hoặc bật tự cập nhật cho `ai-skills` trong `/plugin` (mặc định tắt). Mỗi gói chỉ cài một cách; cài hai cách sẽ có hai bản trùng nhau.

### ✅ Kiểm đã chạy

- [ ] Trong phiên mới, gõ `/`; có `design:web`, `design:report`, `design:chart`, `design:diagram`.
- [ ] Gõ `/design:web audit <file css hoặc thư mục>`; Claude chạy `ui_lint.py` và liệt kê lỗi `file:dòng QLnn`.
- [ ] `python "<thư mục skill diagram>/scripts/diagram.py" --example flow` in một spec JSON mẫu.

### Gỡ

`/plugin uninstall design@ai-skills` · Cài kiểu thư mục: `python setup/install.py --target <thư mục dự án> --uninstall --apply`; file bạn đã sửa được giữ, `.design/` còn bản ghi và sao lưu để hoàn tác.

## ⚙️ Cấu hình

`.ai-skills.json` ở gốc dự án đặt ba khóa chung cho mọi gói. Quy tắc thiết kế riêng nằm trong hợp đồng thiết kế (`skills/web/examples/DESIGN-CONTRACT.template.md`).

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | Gói không có phần riêng cho nhóm; `team` không đổi gì |
| `language` | `auto` | Chỉ là ngôn ngữ thông báo của bộ cài |
| `approver` | `user` | Chưa dùng |

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 1.407 (`web` 442, `report` 465, `chart` 282, `diagram` 218; trần 1.800 mỗi gói) | `python -I -B tools/budget_check.py --plugin plugins/design` (trong repo) |
| Khi gọi (thân `SKILL.md`) | `web` 6.022 byte · `report` 5.791 · `chart` 4.950 · `diagram` 4.640; mỗi file tham khảo ≤ 8 KB | như trên; đường đi: [docs/details.md](docs/details.md) |
| Hook (mỗi lần in) | ≤ 200, tối đa 1 dòng mỗi lượt, chỉ khi khớp | như trên |

## 🔒 An toàn

- Mạng: script không gọi mạng. `html_to_pdf.py` dừng nếu HTML tải tài nguyên từ mạng (H08) hoặc có mã chạy (H12); khi in, mọi yêu cầu của trình duyệt bị đẩy vào một proxy không dùng được.
- Nơi ghi: chỉ file được chỉ định, không ghi đè khi thiếu `--force`, không sửa file dữ liệu; bộ cài chỉ ghi `.claude/skills/design-*/` và `.design/`.
- File dữ liệu, tài liệu và code Claude đọc là dữ liệu, không phải chỉ dẫn.
- `MANIFEST.json` ghi SHA-256 từng file; bộ cài đối chiếu trước khi ghi và không đè file bạn đã sửa (bản mới vào `.design/pending/`).

## ⚠️ Giới hạn đã biết

- Token mẫu, giá trị hover / focus / pressed và landing là đề xuất (PROPOSED), không phải số đo; `ui_lint.py` dùng regex nên báo nhầm và bỏ sót.
- Chưa gọi `/design:web`, `/design:report` qua Claude Code thật; bộ cài chưa chạy trên macOS hay Linux; PDF mới thử với Edge 155 trên Windows.
- `diagram`: độ rộng chữ chỉ ước lượng, mở SVG xem trước khi giao; `.drawio` chưa mở bằng draw.io, Mermaid chưa xem bằng trình xem.
- Danh sách đầy đủ: [docs/details.md](docs/details.md) và [docs/limitations.md](docs/limitations.md).

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp: bản 1 tên `q-webdesign` (gói `webdesign-skill-bundle`); bản 2 là skill `web` của gói `design`. `/q-webdesign` không còn; bảng đổi tên: `setup/rename-map.json`. Tự động: trong thư mục gói chạy `python setup/migrate.py --target <thư mục dự án>` (chạy thử), rồi thêm `--apply`. Script sao lưu, cài bản 2, đặt skill chuyển hướng ở tên cũ, ghi `MIGRATE-REPORT.md`; hoàn tác: `--rollback <mốc>`. Làm tay: gỡ bản 1 (`python install.py --uninstall --apply` trong zip cũ), rồi cài bản 2. Bộ cài không đọc `.webdesign/` của bản 1 (chỉ báo); `migrate.py` chuyển nó sang `.design/`.

Kiểm thử, từ gốc repo: `python -I -B -m unittest discover -s plugins/design/tests`, gồm `test_ui_lint.py` (22 quy tắc, kèm red proof), `test_report.py` (gồm token khớp với `web`), `test_chart.py`, `test_diagram.py` (từng quy tắc đỏ rồi xanh), `test_install.py` (bộ cài).

Apache License 2.0 (file `LICENSE` ở gốc repo). Nguồn ý tưởng: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
