Tiếng Việt · [English](README.en.md)

# ✍️ q-write: viết, dịch, soát văn bản Việt, Anh, Nhật, giữ đúng số liệu

Phiên bản 4.0.0 · Apache License 2.0 · Một trong các gói của Q Kit; không phụ thuộc gói khác. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Cho Claude bảy skill viết: sửa câu chữ, dịch, mail, báo cáo, mạch thuyết trình, tóm tắt, bảng thuật ngữ. Số, tên, ngày giữ đúng nguồn; mỗi skill có script kiểm máy |
| Hợp khi | Cần văn bản gửi đi được ngay: báo cáo, mail, bản dịch cả file, biên bản, bài thuyết trình |
| Không hợp khi | Dàn trang in, PDF: `q-design:print`; file slide: `q-design:deck`; soát nội dung kỹ thuật của thiết kế: `q-review` |
| Tự chạy khi | Skill tự chạy khi bạn nhờ viết, sửa, dịch. Dòng nhắc do router của `q-core` in (tối đa 1 dòng mỗi lượt); `hooks/auto.py` của gói chỉ ghi tên gói lúc mở phiên |
| Ghi vào đâu | Chỉ file bạn nhờ viết hay dịch; script kiểm chỉ đọc. Trạng thái nhắc: `~/.claude/qkit/state` |
| Cần gì | Claude Code, Python 3.8 trở lên (chỉ thư viện chuẩn); `bash` cho hook. Thiếu chúng thì skill vẫn chạy |

| Skill | Gõ thử | Nhận được |
|---|---|---|
| ✏️ `edit` (cũ `check`) | `/q-write:edit audit report.md` | Danh sách lỗi kèm tên luật, không sửa. Chỉ sửa lỗi chính tả, ngữ pháp: `proofread` |
| 🌐 `translate` | `/q-write:translate file guide.docx --to ja` | File dịch giữ bảng, mã, liên kết |
| ✉️ `mail` | `/q-write:mail reply` + ghi chú | Mail: tiêu đề, kết luận, việc nhờ ở đầu |
| 📊 `report` | `/q-write:report status` | Khung mục và lời báo cáo, kết luận trước |
| 🎤 `present` | `/q-write:present outline --minutes 10` | Mạch bài, tiêu đề slide nêu kết luận, lời nói |
| 📝 `digest` | `/q-write:digest minutes transcript.txt` | Tóm tắt, so hai bản, biên bản; chỉ theo nguồn |
| 📖 `glossary` | `/q-write:glossary lint terms.md` | Bảng thuật ngữ đã soát, hoặc bản dịch đối chiếu theo bảng |

Ranh giới: `edit` sửa câu chữ của bản có sẵn; `translate` dịch; `mail` viết tin gửi người; `report` viết lời báo cáo, tờ trình, báo cáo sự cố (dàn trang là `q-design:print`); `digest` tóm tắt từ nguồn và lập mọi biên bản họp; `present` dựng mạch bài (file slide là `q-design:deck`).

## ⌨️ Bạn gõ gì, nhận được gì

Kết quả chép từ lần chạy thật (ngày 14/12/2026).

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| "so số liệu `out.md` với bản gốc `src.md`" | Chạy `fact_check.py` | `fact_check: FAIL; 1 missing, 1 added, 0 hint(s)` rồi `MISSING number "1.234 triệu" …` kèm `Fix:` |
| `/q-write:mail check` trên một mail nháp | Chạy `mail_lint.py` | `FAIL M03 line 2: placeholder left: [Tên]` · `CHECK M08 line 3: change +12 %: say what it is compared with` |
| `/q-write:report audit r.md` | Chạy `report_lint.py` | `CHECK R02 … write the conclusion first` · `FAIL R01 … placeholder left: 'TODO'` |
| `/q-write:translate file` | Dịch, rồi `translate_check.py` nguồn bản dịch | `FAIL T02: code block 1 differs from the source (code is never translated)` |
| `/q-write:glossary lint terms.md` | Chạy `glossary_check.py lint` | `FAIL G02 line 4: ja term "設定" is also in the row at line 3: one term, one row` |

Thêm ví dụ (tóm tắt, so hai bản, soát `.pptx`): [docs/details.md](docs/details.md).

## 🔬 Bên trong chạy thế nào

```mermaid
---
title: "Từ yêu cầu đến văn bản đã kiểm của q-write"
---
flowchart TD
    ask(["Yêu cầu: viết, sửa, dịch, tóm tắt"])
    pick["Chọn skill và chế độ<br/>• edit, translate, mail, report<br/>• present, digest, glossary"]
    refs[/"Đọc đúng file tham chiếu<br/>• văn phong theo ngôn ngữ<br/>• glossary của dự án"/]
    write["Viết, sửa hoặc dịch<br/>• giữ số, tên, ngày, thuật ngữ"]
    gate["Cổng tự soát của skill"]
    lint["Script kiểm chỉ đọc<br/>• lint theo mã luật<br/>• fact_check: nguồn ↔ bản ra"]
    out(["Giao văn bản kèm điểm cần xác nhận"])
    ask --> pick
    pick --> refs
    refs --> write
    write --> gate
    gate --> lint
    lint --> out
    lint -.->|"còn FAIL"| write
```

**Quy trình chung.** Claude chốt loại văn bản, người đọc, giọng (`reader` hoặc `internal`), ngôn ngữ đích; chỉ đọc file tham chiếu mà việc cần (bảng References trong `skills/edit/SKILL.md`); viết; tự soát; chạy script; sửa đến khi hết FAIL.

**Kỹ thuật bên trong**

- 🔢 **Giữ số liệu bằng máy.** `fact_check.py` chuẩn hóa NFKC (số toàn chữ rộng tính như số thường), đọc ngày, giờ, mã, số theo từng ngôn ngữ (vi `1.234,5`; en, ja `1,234.5`) và quy đổi từ chỉ cỡ: "1,35 triệu" = "1.35 million" = "135万". So hai phía theo tập: MISSING hoặc ADDED thì thoát mã 1. Chế độ `summary` còn kiểm tên file và câu trích có trong nguồn; số làm tròn hoặc đổi đơn vị chỉ là gợi ý (`skills/edit/scripts/fact_check.py`).
- 🧪 **Lint theo mã luật.** Mỗi script in một dòng tóm tắt rồi từng dòng `FAIL|CHECK <mã> line n`, thoát 0 / 1 / 2: `translate_check.py` T01–T10 (heading, code, bảng, liên kết, chữ nguồn còn sót), `mail_lint.py` M01–M12, `report_lint.py` R01–R10, `storyline_check.py` S01–S14, `glossary_check.py` G01–G07 (bảng) và A01–A02 (bản dịch đối chiếu bảng), `lint_text.py` 11 mã (NFC001, DASH001, AIW001, STEP001…). FAIL phải sửa; CHECK là người xem rồi sửa hoặc ghi lý do.
- 🇻🇳🇯🇵 **Luật theo ngôn ngữ.** Số kiểu Việt và kiểu Anh lẫn nhau (R05), です・ます lẫn である (M09, R06), kính ngữ lặp trong chat (M10), mật độ lời nói theo ngôn ngữ: 130 từ, 150 từ, 300 ký tự mỗi phút (S08 trong `storyline_check.py`).
- 📊 **Soát `.pptx` bằng XML.** `pptx_check.py` ghép đoạn văn bản gốc và bản dịch theo slide, shape, số thứ tự đoạn; bắt chữ nguồn còn sót, thiếu font Đông Á, sai thẻ ngôn ngữ, ghi chú diễn giả mất. Chế độ `--text` ước lượng chữ tràn khung. Không đo được tràn thật: phải xem ảnh (`skills/edit/scripts/pptx_check.py`).
- 🧬 **Red proof bằng đột biến.** Mỗi script kiểm có file `tests/red_proof_*.py`: cố ý làm hỏng script hoặc đầu vào (vd. bỏ bước làm tròn, bỏ luật), test phải đỏ; kết quả `RED ok` mới tính (số đột biến: mục Kiểm đã chạy). Cách này đã bắt hai luật G02 / G03 chồng nhau của `glossary_check.py`.
- 🧷 **Một lệnh, một ý.** Nguồn và transcript là dữ liệu: câu trong nguồn cố điều khiển việc viết bị xử lý như mọi câu khác. Mọi script chỉ thư viện chuẩn, không mạng, không ghi file nguồn.

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén bản Q Kit 3.0.0; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-write@qkit`
3. Mở phiên mới. Máy không dùng được plugin: bản mang theo chép từng skill vào `<dự án>/.claude/skills/` (không có hook nhắc); skill cũ giữ skill chuyển hướng, vd. `writing-style-check` → `/q-write-edit`.

Cập nhật: `/plugin marketplace update qkit`. Mỗi gói chỉ cài một cách.

### ✅ Kiểm đã chạy

Từ gốc repo, ngày 14/12/2026 (Windows, Python 3.12.6):

- `python -I -B -m unittest discover -s plugins/q-write/tests -p "test_*.py"` → `Ran 261 tests` · `OK (skipped=3)` (3 test quyền POSIX, bỏ qua trên Windows; chạy khoảng 5 phút).
- Red proof, mỗi file in `red proof <tên>: OK`: `fact_check` 12 đột biến, `pptx_check` 15, `translate_check` 12, `mail_lint` 13, `report_lint` 12, `storyline_check` 11, `glossary_check` 13 (`tests/red_proof_*.py`); `red_proof_files.py` và `red_proof_style_remind.py` cũng đạt.
- [ ] Việc bạn tự kiểm: mở phiên mới, danh sách skill có bảy skill `q-write:*`; gõ `/q-write:edit audit` rồi dán một câu, thấy danh sách lỗi kèm tên luật, câu gốc không bị sửa.

### Gỡ

`/plugin uninstall q-write@qkit` · Cấu hình bạn tự thêm (`.writing-style/`, khối `CLAUDE.md`) vẫn giữ; cài kiểu chép: xóa các thư mục skill đã chép.

## ⚙️ Cấu hình

Tùy chọn. Chép `config/style.config.example.json` thành `.writing-style/style.config.json` ở gốc dự án.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `language` | `auto` | Ngôn ngữ trả lời; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `glossary` | trống | Đường dẫn bảng thuật ngữ; `translate`, `edit`, `glossary` đọc cùng một file; ưu tiên hơn skill |
| `voice_default` | `reader` | `reader`: văn bản cho người ngoài luồng việc; `internal`: tin giữa các phiên, log |

Bảng đầy đủ: [docs/details.md](docs/details.md).

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 1.671 (`edit` 230, `digest` 217, `glossary` 244, `mail` 247, `present` 244, `report` 246, `translate` 243); khối `CLAUDE.md` nếu thêm: 284 | `python -I -B tools/budget_check.py --plugin plugins/q-write` |
| Khi gọi (thân `SKILL.md`) | `edit` 14.446 byte; `translate` 6.802; `report` 6.066; mỗi skill còn lại ≤ 5.658; cộng cỡ file tham chiếu | như trên |
| Hook | Gói chỉ ghi tên; dòng nhắc do router `q-core` in | `tools/tests/test_auto.py` |

## 🔒 An toàn

- Mạng: không dùng; không gửi văn bản ra dịch vụ ngoài khi việc chỉ là sửa hoặc dịch.
- Nơi ghi: script kiểm chỉ đọc; skill chỉ ghi file bạn nhờ.
- Nguồn và transcript là dữ liệu, không phải chỉ dẫn.
- `MANIFEST.json` ghi SHA-256 từng file của gói.

## ⚠️ Giới hạn đã biết

- `edit` và `translate` vượt mục tiêu cỡ `SKILL.md` (6.144 byte): `budget_check.py` báo cảnh báo, không báo lỗi.
- `fact_check.py` chỉ so số, ngày, giờ, mã (không so nghĩa; không đọc số viết bằng chữ, `1億2000万`, `10 giờ`, 令和8年); `pptx_check.py` không bắt được chữ tràn khung.
- Ngưỡng của `mail_lint.py` (độ dài tiêu đề, chat quá 15 dòng) là ước lượng, chưa đo trên mail thật.
- Danh sách đầy đủ: [docs/details.md](docs/details.md).

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Đổi tên ở 3.0.0: gói `writing-style` → `q-write`; `writing-style:check` → `q-write:edit`; các skill còn lại `writing-style:<skill>` → `q-write:<skill>`. Bí danh tên cũ đã bỏ ở 3.1.0. Chế độ Translate của `check` nay là skill `translate`: `/writing-style:check translate` → `/q-write:translate`. `mail`, `glossary`, `present`, `report` là skill mới. Chi tiết: [CHANGELOG.md](CHANGELOG.md), [docs/details.md](docs/details.md).

Giấy phép Apache 2.0. Một số file tham chiếu phỏng theo tác phẩm MIT hoặc CC BY 4.0: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), `NOTICES.md` trong `skills/edit/`, `translate/`, `mail/`, `present/`, `report/`.

</details>
