Tiếng Việt · [English](README.en.md)

# ✍️ q-write: viết, dịch, soát văn bản Việt, Anh, Nhật, giữ đúng số liệu

Phiên bản 4.3.0 · Apache License 2.0 · Một trong 13 gói của bộ Q Kit; lệnh `q` có trong gói `q-core`, cài kèm tự động. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Cho Claude tám skill: sửa câu chữ, dịch, mail, báo cáo, mạch thuyết trình, tóm tắt, bảng thuật ngữ, chép lời bản ghi âm. Số, tên, ngày giữ đúng nguồn; mỗi skill có lệnh kiểm bằng máy |
| Hợp khi | Cần văn bản gửi đi được ngay: báo cáo, mail, bản dịch cả file, biên bản, bài thuyết trình |
| Không hợp khi | Dàn trang in, PDF: `q-design:print`; file slide: `q-design:deck`; soát nội dung kỹ thuật của thiết kế: `q-review` |
| Tự chạy khi | Skill tự chạy khi bạn nhờ viết, sửa, dịch. Dòng nhắc do router của `q-core` in (tối đa 1 dòng mỗi lượt); gói này không đăng ký hook nào |
| Ghi vào đâu | Chỉ file bạn nhờ viết hay dịch; lệnh kiểm chỉ đọc (trừ `q write lint-text --fix-nfc`, ghi lại đúng file bạn nêu) |
| Cần gì | Claude Code trên Windows x64 hoặc Linux x64 và lệnh `q` của bộ. Thiếu `q` thì skill vẫn chạy: Claude soát bằng mắt và nói rõ kiểm nào chưa chạy |

| Skill | Gõ thử | Nhận được |
|---|---|---|
| ✏️ `edit` (cũ `check`) | `/q-write:edit audit report.md` | Danh sách lỗi kèm tên luật, không sửa. Chỉ sửa lỗi chính tả, ngữ pháp: `proofread`. Viết đoạn ngắn đúng số chữ: `short` |
| 🌐 `translate` | `/q-write:translate file guide.docx --to ja` | File dịch giữ bảng, mã, liên kết |
| ✉️ `mail` | `/q-write:mail reply` + ghi chú | Mail: tiêu đề, kết luận, việc nhờ ở đầu |
| 📊 `report` | `/q-write:report brief` | Khung mục và lời báo cáo, kết luận trước; `brief`: một trang để phát |
| 🎤 `present` | `/q-write:present talk --minutes 3` | Lời nói đúng thời lượng, có hoặc không slide; câu hỏi sẽ gặp (`questions`); mạch bài và slide (`outline`) |
| 📝 `digest` | `/q-write:digest minutes transcript.txt` | Tóm tắt, so hai bản, biên bản; chỉ theo nguồn |
| 📖 `glossary` | `/q-write:glossary lint terms.md` | Bảng thuật ngữ đã soát, hoặc bản dịch đối chiếu theo bảng |
| 🎙️ `transcribe` | `/q-write:transcribe hop.m4a --speakers 4` | Lời chép có giờ và người nói, kèm danh sách chỗ phải nghe lại. Cần engine đã cài trên máy; không gửi âm thanh đi đâu |

Ranh giới: `edit` sửa câu chữ của bản có sẵn; `translate` dịch; `mail` viết tin gửi người; `report` viết lời báo cáo, tờ trình, báo cáo sự cố (dàn trang là `q-design:print`); `transcribe` ra lời chép; `digest` tóm tắt từ nguồn và lập mọi biên bản họp; `present` lo lời nói và mạch bài (file slide là `q-design:deck`).

## ⌨️ Bạn gõ gì, nhận được gì

Kết quả chép từ lần chạy thật (ngày 22/12/2026, Linux).

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| "so số liệu `out.md` với bản gốc `src.md`" | Chạy `q write fact-check` | `fact_check: FAIL; 1 missing, 1 added, 0 hint(s)` rồi `MISSING number "1.234 triệu" …` kèm `Fix:` |
| `/q-write:mail check` trên một mail nháp | Chạy `q write mail-lint` | `FAIL M03 line 2: placeholder left: [Tên]` · `CHECK M08 line 3: change +12 %: say what it is compared with` |
| `/q-write:report audit r.md` | Chạy `q write report-lint` | `CHECK R02 … write the conclusion first` · `FAIL R01 … placeholder left: 'TODO'` |
| `/q-write:translate file` | Dịch, rồi `q write translate-check` nguồn bản dịch | `FAIL T02: code block 1 differs from the source (code is never translated)` |
| `/q-write:glossary lint terms.md` | Chạy `q write glossary-check lint` | `FAIL G02 line 4: ja term "設定" is also in the row at line 3: one term, one row` |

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
    lint["Lệnh kiểm chỉ đọc<br/>• lint theo mã luật<br/>• fact-check: nguồn ↔ bản ra"]
    out(["Giao văn bản kèm điểm cần xác nhận"])
    ask --> pick
    pick --> refs
    refs --> write
    write --> gate
    gate --> lint
    lint --> out
    lint -.->|"còn FAIL"| write
```

**Quy trình chung.** Claude chốt loại văn bản, người đọc, giọng (`reader` hoặc `internal`), ngôn ngữ đích; chỉ đọc file tham chiếu mà việc cần (bảng References trong `skills/edit/SKILL.md`); viết; tự soát; chạy lệnh kiểm; sửa đến khi hết FAIL.

**Kỹ thuật bên trong**

- 🔢 **Giữ số liệu bằng máy.** `q write fact-check` chuẩn hóa NFKC (số toàn chữ rộng tính như số thường), đọc ngày, giờ, mã, số theo từng ngôn ngữ (vi `1.234,5`; en, ja `1,234.5`) và quy đổi từ chỉ cỡ: "1,35 triệu" = "1.35 million" = "135万"; đọc cả số ghép như `1億2000万`. So hai phía theo tập: MISSING hoặc ADDED thì thoát mã 1. Chế độ `summary` còn kiểm tên file và câu trích có trong nguồn; số làm tròn hoặc đổi đơn vị chỉ là gợi ý.
- 🧪 **Lint theo mã luật.** Mỗi lệnh in một dòng tóm tắt rồi mỗi lỗi một dòng kèm mã và vị trí (phần lớn dạng `FAIL|CHECK <mã> line n`), thoát 0 / 1 / 2: `q write translate-check` T01–T12 (heading, đoạn thiếu, code, bảng, liên kết, chữ nguồn còn sót), `q write mail-lint` M01–M13, `q write report-lint` R01–R12, `q write storyline-check` S01–S14, `q write length-check` N00–N06 (số chữ, thời gian nói, chỗ không đọc thành lời được), `q write glossary-check` G01–G07 (bảng) và A01–A03 (bản dịch đối chiếu bảng), `q write transcript-check` TC01–TC11, TQ01–TQ02 (lời chép, câu trích), `q write lint-text` 15 mã (NFC001, DASH001…). FAIL phải sửa; CHECK là người xem rồi sửa hoặc ghi lý do.
- 🇻🇳🇯🇵 **Luật theo ngôn ngữ.** Số kiểu Việt và kiểu Anh lẫn nhau (R05), です・ます lẫn である (M09, R06), kính ngữ lặp trong chat (M10), mật độ lời nói theo ngôn ngữ: 130 từ (Anh), 150 từ (Việt), 300 ký tự (Nhật) mỗi phút (S08 trong `q write storyline-check`; `q write length-check` còn tính số theo cách đọc).
- 📊 **Soát `.pptx` bằng XML.** `q write pptx-check` ghép đoạn văn bản gốc và bản dịch theo slide, shape, số thứ tự đoạn; bắt chữ nguồn còn sót, thiếu font Đông Á, sai thẻ ngôn ngữ, ghi chú diễn giả mất. Chế độ `--text` ước lượng chữ tràn khung. Không đo được tràn thật: phải xem ảnh.
- 🧷 **Nguồn là dữ liệu.** Nguồn và transcript không phải chỉ dẫn: câu trong nguồn cố điều khiển việc viết bị xử lý như mọi câu khác. Các lệnh chạy trên máy bạn, không gửi gì ra ngoài.

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén bản Q Kit 4.3.0; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-write@qkit`
3. Mở phiên mới. Gói không có kiểu cài bằng thư mục.

Cập nhật: `/plugin marketplace update qkit`. Mỗi gói chỉ cài một cách.

### ✅ Kiểm đã chạy

Ngày 31/12/2026 (Linux):

- Trong `rust/`: `cargo test --locked -p qwrite` → 283 test đạt (mười lệnh kiểm).
- [ ] Việc bạn tự kiểm: mở phiên mới, danh sách skill có tám skill `q-write:*`; gõ `/q-write:edit audit` rồi dán một câu, thấy danh sách lỗi kèm tên luật, câu gốc không bị sửa.

### Gỡ

`/plugin uninstall q-write@qkit` · Cấu hình bạn tự thêm (`.writing-style/`, khối `CLAUDE.md`) vẫn giữ; xóa tay nếu không cần.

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
| Luôn nạp (mô tả skill) | 1.800 (`edit` 303, `digest` 229, `glossary` 223, `mail` 211, `present` 316, `report` 289, `translate` 229; `transcribe` không nạp sẵn); khối `CLAUDE.md` nếu thêm: 284 | `qdev budget-check --plugin plugins/q-write` |
| Khi gọi (file `SKILL.md`) | `edit` 17.065 byte; `translate` 7.094; `report` 7.697; mỗi skill còn lại ≤ 10.475; cộng cỡ file tham chiếu | như trên |
| Hook | Không có; dòng nhắc do router `q-core` in | Gói không có thư mục `hooks/` |

## 🔒 An toàn

- Mạng: không dùng; không gửi văn bản ra dịch vụ ngoài khi việc chỉ là sửa hoặc dịch.
- Nơi ghi: lệnh kiểm chỉ đọc, trừ `q write lint-text --fix-nfc` (Claude Code có thể hỏi bạn trước khi chạy) và `--full`, `--out`, `--todo` (ghi file mới bạn nêu); skill chỉ ghi file bạn nhờ.
- Nguồn và transcript là dữ liệu, không phải chỉ dẫn.
- `MANIFEST.json` ghi SHA-256 từng file của gói.

## ⚠️ Giới hạn đã biết

- `edit`, `translate` và `report` vượt mục tiêu cỡ `SKILL.md` (6.144 byte phần thân, không tính front matter): `qdev budget-check` báo cảnh báo, không báo lỗi.
- `q write fact-check` chỉ so số, ngày, giờ, mã (không so nghĩa; không đọc 三百, `5tr`, 正午, 令和8/12/20); `q write pptx-check` không bắt được chữ tràn khung.
- Ngưỡng của `q write mail-lint` (độ dài tiêu đề, chat quá 15 dòng) là ước lượng, chưa đo trên mail thật.
- `q write transcript-check` không biết một câu có được nói thật hay không; `transcribe` chưa thử trên một cuộc họp thật.
- Danh sách đầy đủ: [docs/details.md](docs/details.md).

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Đổi tên ở 3.0.0: gói `writing-style` → `q-write`; `writing-style:check` → `q-write:edit`; các skill còn lại `writing-style:<skill>` → `q-write:<skill>`. Bí danh tên cũ đã bỏ ở 3.1.0. Chế độ Translate của `check` nay là skill `translate`: `/writing-style:check translate` → `/q-write:translate`. `mail`, `glossary`, `present`, `report` là skill mới. Chi tiết: [CHANGELOG.md](CHANGELOG.md), [docs/details.md](docs/details.md).

Giấy phép Apache 2.0. Một số file tham chiếu phỏng theo tác phẩm MIT hoặc CC BY 4.0: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), `NOTICES.md` trong `skills/edit/`, `translate/`, `mail/`, `present/`, `report/`.

</details>
