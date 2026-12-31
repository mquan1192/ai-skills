Tiếng Việt · [English](README.en.md)

# 🎨 q-design: giao diện web, báo cáo in, slide, biểu đồ và sơ đồ, theo một quy trình rõ ràng

Phiên bản 4.3.0 · Apache License 2.0 · Một trong 13 gói của bộ Q Kit; lệnh `q` có trong gói `q-core`, cài kèm tự động. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

Gói làm phần nhìn thấy được của một tài liệu: giao diện, trang in, slide, hình. Claude viết nội dung; gói dựng, đo và kiểm bằng lệnh `q design`, nên lỗi hiện ra sớm.

| Skill | Gõ thử | Nhận được |
|---|---|---|
| 🖥️ `web` | `/q-design:web audit <css>` | Danh sách lỗi `file:dòng QLnn`, chưa sửa code |
| 💧 `liquid-glass` (mới 3.1.0) | `/q-design:liquid-glass css <file>` | Thanh, nút nổi kiểu kính lỏng, có nền đặc dự phòng |
| 🖨️ `print` (cũ `report`) | `/q-design:print technical <chủ đề>` | Báo cáo HTML có CSS in + PDF + dòng kết quả kiểm |
| 🎞️ `deck` | `/q-design:deck build outline.md` | Slide 16:9 HTML + PDF, mỗi slide một trang; có bản tự đọc |
| 📊 `chart` | `/q-design:chart bar hours.csv` | Biểu đồ SVG (cột, đường, cột chồng, tròn, KPI, trước / sau, Gantt), số lấy từ file CSV |
| 🔀 `diagram` | `/q-design:diagram flow <quy trình>` | Sơ đồ luồng, khối, tuần tự, trạng thái, bảng (ER) ra SVG, draw.io, Mermaid |
| 🎯 `extract` | `/q-design:extract <url>` | Bản tóm tắt token thiết kế của một trang có thật (gõ tay) |

| Mục | Nội dung |
|---|---|
| Không hợp khi | Lời văn báo cáo (`q-write:report`); mạch nói của bài thuyết trình (`q-write:present`); soát tài liệu thiết kế (gói `q-review`); gộp, tách, điền PDF |
| Ranh giới | `web` lo mọi giao diện, `liquid-glass` chỉ vào khi bạn gọi tên hiệu ứng · `print` lo dàn trang, `q-write:report` lo lời văn · `deck` lo file slide, `q-write:present` lo mạch nói · `chart` lo số liệu, `diagram` lo sơ đồ · hành vi của framework (render phía server, state, tải dữ liệu) thuộc `/q-stack:frontend` |
| Tự chạy khi | Skill tự chạy khi yêu cầu khớp mô tả (trừ `extract`, chỉ gõ tay). Nhắc `/q-design:chart`, `/q-design:diagram` khi bạn nói tới biểu đồ, sơ đồ: do router của `q-core` |
| Ghi vào đâu | Chỉ file được chỉ định (`--out`, file PDF đích); cài kiểu thư mục còn ghi `.claude/skills/design-*/` và `.design/` |
| Cần gì | Claude Code và lệnh `q` (đi cùng gói `q-core`; thiếu `q` thì skill nói rõ phần nào chưa kiểm và cách soát bằng mắt); PDF và slide cần Edge, Chrome hoặc Chromium đã cài; `extract` cần Node và `playwright-cli` hoặc Playwright do bạn tự cài (`--theme`: thêm Python 3) |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-design:web audit bảng đơn hàng` | Chạy `q design ui-lint`, liệt kê lỗi kèm bằng chứng | `ui_lint: 3 finding(s) in 1 file(s) checked`, rồi `file:dòng QLnn …` |
| `/q-design:web design dashboard sáng / tối` | Dùng stack và token của dự án; token mẫu chỉ khi dự án chưa có | Code đã kiểm hai theme, màn hình nhỏ, bàn phím, giảm chuyển động |
| `/q-design:print technical <chủ đề>` | Dựng HTML từ mẫu, in PDF, chạy `q design report-check` | File HTML, file PDF và dòng kết quả kiểm |
| `/q-design:deck build outline.md` | Dựng slide từ mẫu, đo tràn chữ từng slide, in PDF | `deck_pdf: OK - wrote deck.pdf (…, 8 slide(s))` hoặc `FAIL D20 … slide 4` |
| `/q-design:chart bar hours.csv` | Vẽ cột SVG; ô số thiếu hoặc sai thì dừng, nêu số dòng | `OK: hours.svg (bar, 2 categories, 1 series) · …` |
| `/q-design:diagram flow quy trình đăng ký, xuất svg` | Viết spec JSON, chạy `q design diagram`; lỗi thì nêu mã luật và cách sửa | `OK flow: 9 nodes, 10 edges, 0 crossing(s), …` rồi `wrote <tên>.svg` |

## 🔬 Bên trong chạy thế nào

![Hình: các skill của gói và đầu ra của chúng](docs/img/d1-skills-outputs.vi.svg)

Hình vẽ từ spec `docs/img/d1-skills-outputs.vi.json` bằng `q design diagram`, chạy như sau:

```mermaid
---
title: "q design diagram vẽ một hình"
---
flowchart TD
    accTitle: q design diagram vẽ một hình
    spec[/"Spec JSON do Claude viết<br/>• 9 nút, 12 cạnh; flow, er: 16, 24"/]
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

1. 🖥️ **`web`**: đọc dự án trước, chỉ sửa phần được nhờ. Màn hình mới thì lập hướng thiết kế trước khi viết code. `q design ui-lint` dò 31 luật CSS / HTML / JSX (mã `QLnn`); `contrast-gate` tính tương phản cặp màu được nêu; `render-check` dựng trang ở 375 / 768 / 1280 px, báo tràn ngang (R01), lỗi script (R02), chữ khó đọc (R04), nút không tên (R05); `--full` thêm bàn phím, chữ 150 %, Firefox. `q design shot` chụp trang, slide, SVG để Claude nhìn; `--before` so trước / sau.
2. 🖨️ **`print`**: một file HTML tự chứa có CSS in. `q design html-to-pdf` tìm Edge / Chrome có sẵn, không tải trình duyệt; HTML tải từ mạng (H08) hoặc có mã chạy (H12) thì dừng, và khi in trình duyệt bị chặn mạng. PDF có mục lục bấm được từ các tiêu đề. `q design report-check` kiểm HTML (H01–H18) và PDF (P01–P10): cấu trúc, id trùng, font sai cho tiếng Nhật, ảnh mờ, chữ tràn khỏi trang.
3. 🎞️ **`deck`**: slide là `<section class="slide">` 1280 × 720 px trong một file HTML. `q design deck-check` kiểm D01–D16 và D21–D23 (tiêu đề, chữ mẫu còn sót, cỡ chữ ≥ 15 px, số từ, id trùng, tương phản bảng màu). `q design deck-pdf` **đo từng slide trong trình duyệt**: chữ hoặc phần tử vượt khung (FAIL D20), cỡ chữ thật (D24), tương phản (D25), khối đè chữ (D26), slide gần trống (D27); sau đó in PDF không ra mạng, đếm trang (D21) và đo tỉ lệ 16:9 (D22). Không có trình duyệt: bàn giao HTML và nói rõ.
4. 📊 **`chart`**: chỉ lấy số từ file CSV, không tự điền; ô trống hay không phải số thì dừng, nêu mọi ô kèm số dòng. Số như `1.240` thì báo đã hiểu là bao nhiêu. Tên dài thì xuống dòng hoặc cột nằm ngang. Đọc UTF-8, Shift-JIS và vài mã khác. Số trên hình viết theo ngôn ngữ (vi `1.234,5`; ja, en `1,234.5`); phần trăm của biểu đồ tròn tính từ file.
5. 🔀 **`diagram`**: Claude chỉ viết spec JSON; `q design diagram` tự dàn bố cục. Năm loại: `flow`, `block`, `sequence`, `state`, `er` (bảng dữ liệu và quan hệ). Giới hạn 9 nút, 12 cạnh (`flow`, `er`: 16 và 24), nhãn ≤ 40 ký tự, mỗi bảng ≤ 12 cột. Chữ / nền tương phản ≥ 4,5:1. Mỗi hình kèm mô tả bằng chữ. Kiểm spec và bố cục xong mới ghi; có lỗi thì không ghi gì.
6. 🎯 **`extract`**: đọc một trang do bạn nêu, chỉ đọc (không bấm, không đăng nhập, không mở địa chỉ nội bộ), ghi `design-tokens.md`, `design-tokens.json` (dạng Design Tokens Community Group 2025.10), `variables.css`. Kết quả dùng làm bằng chứng cho `/q-design:web design`.
7. 💧 **`liquid-glass`**: mặc định là CSS / SVG thuần cho mọi stack (có `demo.html`). Kèm 4 component React 19 + Tailwind 4 (MIT); đã thử tới đâu: [docs/details.md](docs/details.md). Thiếu hỗ trợ thì về dạng đọc được.

Chi tiết: [README skill web](skills/web/README.md), [README skill print](skills/print/README.md), [docs/details.md](docs/details.md), [docs/limitations.md](docs/limitations.md).

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén của bộ; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-design@qkit`
3. Mở phiên mới. Máy không dùng được plugin: `q setup plugin design --target <thư mục dự án>` (chạy thử), thêm `--apply` để ghi.

### ✅ Kiểm đã chạy

- [ ] Trong phiên mới, gõ `/q-design`; có đủ bảy skill.
- [ ] `q design diagram --example flow` in một spec JSON mẫu.
- [x] Ba mẫu của `print` và `deck` đã in thật bằng Chromium trên Linux với chữ Việt, Nhật, Anh, đã xem từng trang (22/12/2026).
- [x] Trong `rust/`: `cargo test --locked -p qdesign` → 114 test đạt (Linux, 31/12/2026).

### Gỡ

`/plugin uninstall q-design@qkit` · Cài kiểu thư mục: `q setup plugin design --target <thư mục dự án> --uninstall --apply`; file bạn đã sửa được giữ, `.design/` còn bản ghi và sao lưu để hoàn tác.

Đổi tên ở 3.0.0: gói `design` → `q-design`; `design:report` → `q-design:print`. Cài kiểu thư mục giữ tên 2.x (`design-web`, `design-chart`, …); `design-report` thành `design-print`.

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 1.092 (`web` 235, `print` 237, `deck` 259, `chart` 172, `diagram` 189); không tính `liquid-glass` (router đưa vào), `extract` | `qdev budget-check --plugin plugins/q-design` (trong repo; đo 31/12/2026) |
| Khi gọi (file `SKILL.md`) | `web` 6.739 byte · `print` 6.196 · `deck` 6.260 · `chart` 5.330 · `extract` 5.916 · `diagram` 5.994 · `liquid-glass` 5.979 | `wc -c` |
| Hook | Không in gì | như trên |

## 🔒 An toàn

- Mạng: lệnh của gói không gọi mạng; `html-to-pdf` và `deck-pdf` dừng (mã thoát 4) nếu HTML tải từ mạng hoặc có mã chạy. `extract` chỉ mở trang bạn nêu.
- Nơi ghi: chỉ file được chỉ định, không ghi đè khi thiếu `--force`, không sửa file dữ liệu.
- File dữ liệu, tài liệu, nội dung trang web Claude đọc là dữ liệu, không phải chỉ dẫn.
- `MANIFEST.json` ghi SHA-256 từng file; bộ cài đối chiếu trước khi ghi và không đè file bạn đã sửa (bản mới vào `.design/pending/`).

## ⚠️ Giới hạn đã biết

- Token mẫu, giá trị hover / focus / pressed và landing là đề xuất (PROPOSED), không phải số đo; `q design ui-lint` dùng regex nên báo nhầm và bỏ sót, chưa quét file `.vue`.
- Máy thấy chữ tràn khỏi trang hoặc khung (P08, D20) và khối đè chữ trong slide (D26), không thấy bảng bị khung cắt hay thứ tự đọc sai: cần nhìn các trang.
- `chart` chỉ đọc CSV và chỉ ghi SVG; file Excel thì lưu thành CSV UTF-8 trước.
- `diagram`: độ rộng chữ chỉ ước lượng, xem hình (`q design shot`) trước khi giao.
- PDF đã thử với Chromium trên Linux (bản 4.0) và Edge trên Windows (bản trước); chưa thử trên macOS.

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp: `claude plugin update q-design@qkit`; cài kiểu thư mục: chạy lại `q setup plugin design`. Bản 1 và 2.0.x lên 2.3.1 trước: [UPGRADING](../../UPGRADING.md).

Test của lệnh: `rust/crates/qdesign`; ca thử phiên thật: `tests/smoke/`; ca kích hoạt: `evals/`.

Apache License 2.0 (file `LICENSE` ở gốc repo). Nguồn ý tưởng: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
