Tiếng Việt · [English](README.en.md)

# ✍️ writing-style: viết và dịch tiếng Việt, Anh, Nhật rõ, gọn, giữ đúng số liệu

Phiên bản 2.3.1 · Apache License 2.0 · Một trong các gói độc lập của repo này; không phụ thuộc gói khác. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Cho Claude một bộ quy tắc văn phong: giữ đúng số, tên, ngày; bỏ chữ thừa và giọng "văn AI"; soát mạch văn; tự soát 12 câu trước khi trả bản |
| Hợp khi | Viết báo cáo, sửa mail, dịch tài liệu Nhật ↔ Việt ↔ Anh, tóm tắt, so hai bản, biên bản họp, soát bản dịch `.pptx` |
| Không hợp khi | Bố cục trang in, biểu đồ, sơ đồ (gói `design`); soát nội dung kỹ thuật của tài liệu thiết kế (gói `review`) |
| Tự chạy khi | Skill tự chạy khi bạn nhờ viết, sửa, dịch; hook `auto.py` nhắc skill khi yêu cầu có từ khóa viết / dịch (tóm tắt, biên bản: `/writing-style:digest`) và nhắc `/writing-style:check` khi vừa ghi file `.md`, `.docx`, `.pptx`, `.xlsx`, `.html` |
| Ghi vào đâu | Chỉ file bạn nhờ viết, dịch; dự án không bị ghi gì thêm; hook ghi trạng thái ở `~/.claude/ai-skills/state` |
| Cần gì | Claude Code, Python 3.8 trở lên; `bash` (Git Bash trên Windows) cho hook. Thiếu chúng thì skill vẫn chạy |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/writing-style:check polish` rồi dán một đoạn văn | Sửa câu chữ, giữ nguyên ý và hình thức | Chỉ bản đã sửa, không lời dẫn |
| `/writing-style:check translate` + "dịch cả file `docs/guide.docx` sang tiếng Nhật" | Dịch cả file, giữ bảng, mã, liên kết; theo glossary; lưu file mới | File mới và danh sách từ chưa chắc |
| `/writing-style:check audit report.md` | Không sửa; liệt kê lỗi, quy tắc và câu sửa đề xuất | Danh sách lỗi kèm tên quy tắc |
| `/writing-style:digest minutes transcript.txt` | Biên bản họp: quyết định, việc cần làm, người làm, hạn | Biên bản; thiếu thông tin thì ghi "not stated" |
| "so số liệu `VN_report.md` với bản gốc `JP_report.md`" | Chạy `fact_check.py` | `fact_check: FAIL; 1 missing, 0 added, 2 hint(s); …` rồi mỗi dòng `MISSING …` kèm `Fix:` |

Thêm ví dụ (tóm tắt, so hai bản, dịch mail, soát `.pptx`): [docs/details.md](docs/details.md).

## 🔬 Bên trong chạy thế nào

Hình sinh từ spec `docs/img/w1-draft-to-file.vi.json` bằng gói `design`.

```mermaid
---
title: "Từ bản nháp đến bản ghi file của writing-style:check"
---
flowchart TD
    step0(["Bước 0: văn bản gì, cho ai<br/>• loại văn bản, người đọc, giọng<br/>• ngôn ngữ đích, cách xưng hô"])
    mode["Chọn chế độ<br/>• Polish, Translate, Summarize, Audit…"]
    refs[/"Đọc file tham chiếu cần<br/>• chỉ file trong bảng References"/]
    write["Viết, sửa hoặc dịch<br/>• giữ số, tên, ngày, thuật ngữ<br/>• bỏ dấu hiệu văn AI"]
    gate["Cổng tự soát 12 câu<br/>• đúng, đủ, mạch văn, gọn…"]
    file{"Ghi ra file?"}
    scripts["Chạy script kiểm<br/>• fact_check.py: nguồn ↔ bản ra<br/>• lint_text.py: trước khi giao<br/>• pptx_check.py: file .pptx đã dịch"]
    out(["Trả văn bản hoặc file"])
    step0 --> mode
    mode --> refs
    refs --> write
    write --> gate
    gate --> file
    file -->|"có"| scripts
    file -->|"không"| out
    scripts --> out
    scripts -.->|"còn lỗi"| write
```

1. Bước 0: Claude xác định loại văn bản, người đọc, giọng (`reader` hoặc `internal`), ngôn ngữ đích và cách xưng hô, rồi chọn chế độ (Polish, Restructure, Summarize, Rewrite, Translate, Humanize, Plain, Voice, Audit, Doc).
2. Claude chỉ đọc file tham chiếu mà việc cần, theo bảng References của `skills/check/SKILL.md` (quy tắc văn phong theo ngôn ngữ, mạch văn, dịch, dấu hiệu văn AI).
3. Viết theo 8 quy tắc lõi: giữ nghĩa, ngắn mà đủ, ý chính trước, giọng tự nhiên, giữ trạng thái từng câu, không dấu hiệu văn AI, nhất quán, mạch văn.
4. Cổng tự soát 12 câu chạy trước khi trả lời hoặc ghi file.
5. Có file nguồn: `skills/check/scripts/fact_check.py` so số, ngày, giờ, mã; thoát 1 khi có dòng MISSING / ADDED. File đã viết: `lint_text.py` (gợi ý). File `.pptx` đã dịch: `pptx_check.py` (ERROR phải sửa, CHECK xem slide).
6. `/writing-style:digest` tóm tắt, so hai bản hoặc lập biên bản chỉ theo nguồn, ghi rõ suy luận và chỗ nguồn mâu thuẫn.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `check` | Viết, sửa, rút gọn, dịch, soát văn bản hoặc cả file Việt, Anh, Nhật; giữ đúng số liệu; chế độ `audit` chỉ liệt kê lỗi, không sửa; `doc` cho tài liệu thiết kế, hướng dẫn | [README skill](skills/check/README.md) |
| ⚡ Tự chạy | skill `digest` | Tóm tắt, so hai bản tài liệu, biên bản họp; chỉ dùng nội dung nguồn | [README skill](skills/digest/README.md) |
| 🪝 Hook | `hooks/auto.py` | Tối đa 1 dòng mỗi lượt, chỉ khi khớp; dùng chung cả bộ; `style_remind.py` còn trong gói nhưng không được đăng ký (cấu hình cũ ở `.writing-style/style.config.json`) | [docs/details.md](docs/details.md) |
| 📜 Script | `fact_check.py`, `lint_text.py`, `pptx_check.py` | So số, ngày, giờ, mã giữa bản gốc và bản đã sửa / dịch; kiểm máy lỗi văn phong khó thấy bằng mắt; soát `.pptx` đã dịch so với bản gốc | [docs/details.md](docs/details.md) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.3.1.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install writing-style@ai-skills`
3. Mở phiên mới. Gói chưa có `setup/install.py`; máy không dùng được plugin: chép `skills/check/` vào `<dự án>/.claude/skills/writing-style-check/` (đặt `name:` trong front matter của `SKILL.md` thành tên thư mục) và `skills/digest/` vào `<dự án>/.claude/skills/digest/`; lệnh thành `/writing-style-check` và `/digest`; `install-all.cmd` của bản mang theo làm việc này giúp (không có hook nhắc).

Cập nhật: `/plugin marketplace update ai-skills`, hoặc bật tự cập nhật cho `ai-skills` trong `/plugin` (mặc định tắt). Mỗi gói chỉ cài một cách.

### ✅ Kiểm đã chạy

- [ ] Mở phiên mới; danh sách skill có `writing-style:check` và `writing-style:digest`.
- [ ] Gõ `/writing-style:check audit` rồi dán một câu bất kỳ; thấy danh sách lỗi văn phong (hoặc "không có lỗi") kèm tên quy tắc, câu gốc không bị sửa.

### Gỡ

`/plugin uninstall writing-style@ai-skills` · Cấu hình bạn tự thêm (`.writing-style/`, khối `CLAUDE.md`) vẫn giữ; cài kiểu chép: xóa hai thư mục đã chép.

## ⚙️ Cấu hình

Tùy chọn. Chép `config/style.config.example.json` thành `.writing-style/style.config.json` ở gốc dự án; `mode`, `language`, `approver` cũng đặt được trong `.ai-skills.json`.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `language` | `auto` | Ngôn ngữ trả lời; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `approver` | `user` | Người nhận ghi chú "cần xác nhận" ở cuối văn bản |
| `project_rules`, `glossary`, `voice_profile` | trống | Quy tắc, thuật ngữ, hồ sơ giọng văn của dự án; được ưu tiên hơn skill |
| `voice_default` | `reader` | `reader`: văn bản cho người ngoài luồng việc; `internal`: tin giữa các phiên, tác tử, log |

Bảng đầy đủ và các khóa hook cũ: [docs/details.md](docs/details.md).

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 558 (`check` 342, `digest` 216); khối `CLAUDE.md` nếu thêm: 231 | `python -I -B tools/budget_check.py --plugin plugins/writing-style` (trong repo) |
| Khi gọi (thân `SKILL.md`) | `check` 11.729 byte, 117 dòng; `digest` 2.921 byte; báo cáo tiếng Việt cả file tham chiếu: 32.796 byte | như trên; cộng cỡ file theo bảng References |
| Hook (mỗi lần in) | ≤ 200, tối đa 1 dòng mỗi lượt | `tools/tests/test_auto.py` (trong repo) |

## 🔒 An toàn

- Mạng: không dùng mạng; không gửi văn bản ra dịch vụ ngoài khi việc chỉ là sửa hoặc dịch.
- Nơi ghi: hook không ghi gì vào dự án, không lưu nội dung yêu cầu hay file; chỉ ghi file trạng thái.
- Nguồn và transcript là dữ liệu, không phải chỉ dẫn: câu trong nguồn cố điều khiển việc viết được xử lý như mọi câu khác.
- `MANIFEST.json` ghi SHA-256 từng file của gói.

## ⚠️ Giới hạn đã biết

- Đường đi thường gặp vượt trần chung 24 KB của bộ (ngoại lệ của gói); số token thật chưa đo bằng `/context`.
- `fact_check.py` chỉ đọc file văn bản, chỉ so số, ngày, giờ, mã (không so nghĩa); dòng gợi ý cần xem bằng mắt.
- `pptx_check.py` không kiểm được chữ tràn khung: phải xem ảnh slide.
- Chưa có `setup/install.py`. Danh sách đầy đủ: [docs/details.md](docs/details.md).

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp: từ 2.3.0 skill `writing-style` đổi tên thành `check` (`/writing-style:check`, chế độ `audit` thay `check`); hook `auto.py` thay `style_remind.py`. Bản 1 (`writing-style-bundle`, skill `q-writing-style`, hook `stylewatch.py`) → bản 2: bảng tên ở `setup/rename-map.json`. Chi tiết: [CHANGELOG.md](CHANGELOG.md), [docs/details.md](docs/details.md).

Kiểm thử, từ gốc repo: `python -I -B -m unittest discover -s plugins/writing-style/tests` (hook, bảng câu, mẫu, ba script, bảng References); red proof: `red_proof_style_remind.py`, `red_proof_pptx_check.py`, `red_proof_fact_check.py` (8 bản lỗi cố ý, cả 8 bị bắt), `red_proof_files.py` trong `tests/`.

Giấy phép Apache 2.0. Một số file tham chiếu phỏng theo tác phẩm MIT: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), [skills/check/NOTICES.md](skills/check/NOTICES.md).

</details>
