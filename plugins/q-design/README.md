Tiếng Việt · [English](README.en.md)

# 🎨 q-design: giao diện web, báo cáo in, slide, biểu đồ và sơ đồ, theo một quy trình rõ ràng

Phiên bản 3.1.0 · Apache License 2.0 · Một trong các gói độc lập của Q Kit; chạy riêng, không gọi mã gói khác. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

Gói làm phần nhìn thấy được của một tài liệu: giao diện, trang in, slide, hình. Claude viết nội dung; gói dựng, đo và kiểm bằng script, nên lỗi hiện ra sớm.

| Skill | Gõ thử | Nhận được |
|---|---|---|
| 🖥️ `web` | `/q-design:web audit <css>` | Danh sách lỗi `file:dòng QLnn`, chưa sửa code |
| 💧 `liquid-glass` (mới 3.1.0) | `/q-design:liquid-glass css <file>` | Thanh, nút nổi kiểu kính lỏng, có nền đặc dự phòng |
| 🖨️ `print` (cũ `report`) | `/q-design:print technical <chủ đề>` | Báo cáo HTML có CSS in + PDF + dòng kết quả kiểm |
| 🎞️ `deck` (mới 3.0.0) | `/q-design:deck build outline.md` | Slide 16:9 HTML + PDF, mỗi slide một trang |
| 📊 `chart` | `/q-design:chart bar hours.csv` | Biểu đồ SVG hoặc chart Excel, số lấy đúng từ file |
| 🔀 `diagram` | `/q-design:diagram flow <quy trình>` | Sơ đồ SVG, draw.io hoặc Mermaid |
| 🎯 `extract` | `/q-design:extract <url>` | Bản tóm tắt token thiết kế của một trang có thật (gõ tay) |

| Mục | Nội dung |
|---|---|
| Không hợp khi | Lời văn báo cáo (gói `q-write`, skill `print`); mạch nói của bài thuyết trình (`q-write:present`); soát tài liệu thiết kế (gói `q-review`); gộp, tách, điền PDF |
| Ranh giới | `web` lo mọi giao diện, `liquid-glass` chỉ chạy khi bạn gọi đúng tên hiệu ứng · `print` lo dàn trang, `q-write:report` lo lời văn · `deck` lo file slide, `q-write:present` lo mạch nói · `chart` lo số liệu, `diagram` lo sơ đồ |
| Tự chạy khi | Skill tự chạy khi yêu cầu khớp mô tả (trừ `extract`, chỉ gõ tay). Nhắc `/q-design:chart`, `/q-design:diagram` khi bạn nói tới biểu đồ, sơ đồ: do router của `q-core`; hook `auto.py` của gói chỉ ghi "gói đang bật", không in gì |
| Ghi vào đâu | Chỉ file được chỉ định (`--out`, file PDF đích); cài kiểu thư mục còn ghi `.claude/skills/q-design-*/` và `.design/` |
| Cần gì | Claude Code, Python 3.8 trở lên (chỉ thư viện chuẩn); PDF và slide cần Edge, Chrome hoặc Chromium đã cài; chart Excel cần `openpyxl`; `extract` cần Node và `playwright-cli` do bạn tự cài |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-design:web audit bảng đơn hàng` | Chạy `ui_lint.py`, liệt kê lỗi kèm bằng chứng | `ui_lint: 3 finding(s) in 1 file(s) checked`, rồi `file:dòng QLnn …` |
| `/q-design:web design dashboard sáng / tối` | Dùng stack và token của dự án; token mẫu chỉ khi dự án chưa có | Code đã kiểm hai theme, màn hình nhỏ, bàn phím, giảm chuyển động |
| `/q-design:print technical <chủ đề>` | Dựng HTML từ mẫu, in PDF, chạy `report_check.py` | File HTML, file PDF và dòng kết quả kiểm |
| `/q-design:deck build outline.md` | Dựng slide từ mẫu, đo tràn chữ từng slide, in PDF | `deck_pdf: OK - wrote deck.pdf (…, 8 slide(s))` hoặc `FAIL D20 … slide 4` |
| `/q-design:chart bar hours.csv` | Vẽ cột SVG; ô số thiếu hoặc sai thì dừng, nêu số dòng | `OK: hours.svg (bar, 2 categories, 1 series) · …` |
| `/q-design:diagram flow quy trình đăng ký, xuất svg` | Viết spec JSON, chạy `diagram.py`; lỗi thì nêu mã luật và cách sửa | `OK flow: 9 nodes, 10 edges, 0 crossing(s), …` rồi `wrote <tên>.svg` |

## 🔬 Bên trong chạy thế nào

![Hình: các skill của gói và đầu ra của chúng](docs/img/d1-skills-outputs.vi.svg)

Hình vẽ từ spec `docs/img/d1-skills-outputs.vi.json` bằng skill `diagram` (chưa có `deck`, `extract`, `liquid-glass`). Luồng của `diagram.py`:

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

1. 🖥️ **`web`**: đọc dự án trước, chỉ sửa phần được nhờ. `ui_lint.py` dò 25 luật CSS / HTML (mã `QLnn`) bằng regex; `contrast_gate.py` tính tương phản các cặp màu được nêu; `render_check.py` dựng trang cục bộ ở 375 / 768 / 1280 px, báo tràn ngang (R01) và lỗi script (R02). Cổng chất lượng có ba bậc: bắt buộc / miễn có lý do / lời khuyên (`skills/web/references/quality-gates.md`).
2. 🖨️ **`print`**: một file HTML tự chứa có CSS in. `html_to_pdf.py` tìm Edge / Chrome ở đường dẫn chuẩn, không tải trình duyệt; HTML tải tài nguyên mạng (H08) hoặc có mã chạy (H12) thì dừng, và khi in mọi yêu cầu của trình duyệt bị đẩy vào một proxy không dùng được (`--proxy-server=http://0.0.0.0:0`). `report_check.py` kiểm cả HTML lẫn PDF (`skills/print/scripts/`).
3. 🎞️ **`deck`**: slide là `<section class="slide">` 1280 × 720 px trong một file HTML. `deck_check.py` kiểm luật D01–D15 và D21–D22 (tiêu đề, chữ mẫu, cỡ chữ ≥ 15 px, số từ mỗi slide). `deck_pdf.py` **đo từng slide trong trình duyệt**: `scrollHeight` / `scrollWidth` lớn hơn khung, hoặc phần tử nằm ngoài slide thì FAIL D20. Sau đó in PDF không ra mạng, đếm trang (D21: số trang bằng số slide) và đo tỉ lệ 16:9 (D22). Không có trình duyệt in được: mã thoát 3, bàn giao HTML và nói rõ (`skills/deck/scripts/`). Hai script nạp `report_check.py` và `html_to_pdf.py` của `print` theo đường dẫn, nên chỉ có một nguồn luật offline.
4. 📊 **`chart`**: chỉ lấy số từ file, không tự điền. Đọc CSV UTF-8 hoặc Shift-JIS (thử `utf-8-sig` rồi `cp932`); ô trống hay không phải số thì dừng, nêu số dòng. Ghi SVG, hoặc chart Excel khi có `openpyxl` (`skills/chart/scripts/chart.py`).
5. 🔀 **`diagram`**: Claude chỉ viết spec JSON; `diagram.py` tự dàn bố cục. Giới hạn 9 nút, 12 cạnh, nhãn ≤ 40 ký tự; dài hơn thì vào `items`. Bảng màu `tone` cố định, chữ / nền tương phản ≥ 4,5:1; chữ dùng font có sẵn trên Windows 10 / 11 (Segoe UI, Yu Gothic UI). Kiểm spec (S01–S07) và bố cục (L01–L05) xong mới ghi; có lỗi thì không ghi gì (`skills/diagram/scripts/diagram.py`).
6. 🎯 **`extract`**: chỉ có hướng dẫn, không có script. Đọc một trang do bạn nêu bằng `playwright-cli`, chỉ đọc (không bấm, không đăng nhập, địa chỉ nội bộ), ghi `design-tokens.md`, `design-tokens.json`, `variables.css` (`skills/extract/SKILL.md`).
7. 💧 **`liquid-glass`**: mặc định là CSS / SVG thuần cho mọi stack (có `demo.html`). 4 component React 19 + Tailwind 4 (MIT): thử nghiệm, chưa biên dịch / chạy thử. Thiếu hỗ trợ: về dạng đọc được. Không tự cài gói; `web` chỉ gợi ý một câu (`skills/liquid-glass/SKILL.md`).

Chi tiết: [README skill web](skills/web/README.md), [README skill print](skills/print/README.md), [docs/details.md](docs/details.md), [docs/limitations.md](docs/limitations.md).

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén của bộ; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-design@qkit`
3. Mở phiên mới. Máy không dùng được plugin: giải nén zip của gói, chạy `python setup/install.py --target <thư mục dự án>` (chạy thử), thêm `--apply` để ghi.

### ✅ Kiểm đã chạy

- [ ] Trong phiên mới, gõ `/`; có `q-design:web`, `q-design:liquid-glass`, `q-design:print`, `q-design:deck`, `q-design:chart`, `q-design:diagram`, `q-design:extract`.
- [ ] `python "<thư mục skill diagram>/scripts/diagram.py" --example flow` in một spec JSON mẫu.
- [ ] Từ gốc repo: `python -I -B -m unittest discover -s plugins/q-design/tests -p "test_*.py"`. Kết quả ngày 16/12/2026: 285 test, OK (204 giây).

### Gỡ

`/plugin uninstall q-design@qkit` · Cài kiểu thư mục: `python setup/install.py --target <thư mục dự án> --uninstall --apply`; file bạn đã sửa được giữ, `.design/` còn bản ghi và sao lưu để hoàn tác.

Đổi tên ở 3.0.0: gói `design` → `q-design`; skill `design:report` → `q-design:print`; `design:web`, `design:chart`, `design:diagram` → `q-design:…`. Tên cũ không còn dùng được từ 3.1.0. Cài kiểu thư mục giữ tên thư mục 2.x (`design-web`, `design-chart`, `design-diagram`); `design-report` thành `design-print`, không có skill chuyển hướng.

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 1.420 (`web` 241, `liquid-glass` 229, `print` 250, `deck` 270, `chart` 234, `diagram` 196); `extract` gõ tay, không tính | `python -I -B tools/budget_check.py --plugin plugins/q-design` (trong repo; đo 16/12/2026) |
| Khi gọi (thân `SKILL.md`) | `web` 6.143 byte · `print` 5.832 · `chart` 4.856 · `deck` 4.805 · `extract` 4.874 · `diagram` 4.633 · `liquid-glass` 4.560 | như trên |
| Hook | Không in gì | như trên |

## 🔒 An toàn

- Mạng: script của gói không gọi mạng; `html_to_pdf.py` và `deck_pdf.py` dừng nếu HTML tải từ mạng hoặc có mã chạy (deck: mã thoát 4). `extract` chỉ mở trang bạn nêu.
- Nơi ghi: chỉ file được chỉ định, không ghi đè khi thiếu `--force`, không sửa file dữ liệu.
- File dữ liệu, tài liệu, nội dung trang web Claude đọc là dữ liệu, không phải chỉ dẫn.
- `MANIFEST.json` ghi SHA-256 từng file; bộ cài đối chiếu trước khi ghi và không đè file bạn đã sửa (bản mới vào `.design/pending/`).

## ⚠️ Giới hạn đã biết

- Token mẫu, giá trị hover / focus / pressed và landing là đề xuất (PROPOSED), không phải số đo; `ui_lint.py` dùng regex nên báo nhầm và bỏ sót.
- `deck_check.py` không thấy hai phần tử chồng nhau trong slide, chữ trên ảnh thiếu tương phản hay thứ tự đọc sai: cần nhìn các trang.
- `diagram`: độ rộng chữ chỉ ước lượng, mở SVG xem trước khi giao.
- PDF mới thử với Edge trên Windows; bộ cài chưa chạy trên macOS hay Linux.

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp từ bản 1 (`q-webdesign`) hoặc bản 2: xem `setup/rename-map.json` và `python setup/migrate.py --target <thư mục dự án>` (chạy thử, rồi thêm `--apply`; hoàn tác: `--rollback <mốc>`). Chi tiết: [docs/details.md](docs/details.md).

Các file kiểm thử: `test_ui_lint.py` (25 luật, kèm red proof), `test_report.py`, `test_deck.py` và `red_proof_deck.py`, `test_chart.py`, `test_diagram.py` (từng luật đỏ rồi xanh), `test_extract.py`, `test_render_check.py`, `test_gate_tiers.py`, `test_install.py`.

Apache License 2.0 (file `LICENSE` ở gốc repo). Nguồn ý tưởng: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
