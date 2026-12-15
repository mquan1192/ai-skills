Tiếng Việt · [English](README.en.md)

# 🔄 q-flow: quy trình card cho code và script, một phiên là đủ

Phiên bản 3.0.1 · Apache License 2.0 · Một trong các gói độc lập của repo này. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip). Chi tiết kỹ thuật: [docs/details.md](docs/details.md).

> Đổi tên ở 3.0.0: `flow` → `q-flow`, `/flow:<skill>` → `/q-flow:<skill>`; tên cũ là bí danh tới 3.1.0.

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Đưa mỗi thay đổi code hoặc script qua một card: chụp trạng thái trước khi sửa, chạy test, đóng băng bản cuối, nhờ một sub-agent chỉ đọc xem lại, rồi mới phát hành. Không cần git |
| Hợp khi | Cần chứng minh "đã đổi gì", "test đã chạy chưa", "ai xem lại"; dự án lớn hơn thì nhiều phiên Claude làm theo vai trò |
| Không hợp khi | Sửa nhanh khoảng 30 phút hoặc tài liệu: không cần card (sửa nhỏ có kiểm: `q-code`); chỉ soát một thay đổi đã xong: `q-review` |
| Tự chạy khi | Một thay đổi cần kiểm chứng trước khi giao (`q-flow:card`); router `q-core` nhắc khi ngữ cảnh vượt ngưỡng |
| Ghi vào đâu | `.workflow/` (cấu hình, script, nhật ký, thùng rác), thư mục card (mặc định `docs/cards/`), một khối ngắn trong `CLAUDE.md` |
| Cần gì | Claude Code, Python 3.8 trở lên, `bash` cho hook (Windows: Git Bash); không cần git, không cần PowerShell |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-flow:card new sửa-lời-chào` | Tạo card, hỏi vùng được sửa và tiêu chí đạt, chụp baseline | `OK: baseline.manifest written (1 live target file(s): src).` |
| `/q-flow:card gate 001-sua-loi-chao` | Chạy test của card và quét bí mật, ghi biên nhận | `gate: PASS · manifest 62cbbd8c6017 · tests 1/1 PASS (python) · secrets 0 · receipt …/gate.json` |
| `/q-flow:card release 001-sua-loi-chao` | Đóng băng, gọi sub-agent review, xem thử rồi phát hành nếu đủ điều kiện | `OK: 001-sua-loi-chao RELEASED (manifest 62cbbd8c…).`; thiếu điều kiện: `REFUSED: release --if-safe: 2 check(s) failed …` |
| `/q-flow:card status` | Làm mới bảng tiến độ, liệt kê vé chờ quá lâu | `board: 1 card(s) -> docs/process/PROGRESS.md` |
| `/q-flow:team`, `/q-flow:lead` | Chỉ ở chế độ nhóm: quy tắc chung cho mọi phiên, việc của trưởng nhóm | Brief, vé giữa các phiên, báo cáo `[DONE]` ngắn |

Script in tiếng Anh; Claude trả lời bạn theo `language`. Lệnh quanh card (`trash`, `daily`, `scope-check`, `outscan`): [docs/details.md](docs/details.md#dọn-dẹp-báo-cáo-ngày-kiểm-phạm-vi-và-quét-đầu-ra-220).

## 🔬 Bên trong chạy thế nào

<!-- diagram made by diagram.py from f1-card.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Vòng đời một card"
---
stateDiagram-v2
    state "Baseline" as base
    base : • manifest --baseline (ghi một lần)
    state "Sửa trong vùng" as edit
    edit : • checkpoint ở điểm dừng
    state "Gate" as gate
    gate : • quét bí mật + test
    gate : • biên nhận gate.json
    state "Đóng băng" as frozen
    frozen : • manifest + digest
    state "Review" as review
    review : • sub-agent chỉ đọc
    review : • PASS / FAIL theo digest
    state "RELEASED" as released
    released : • release --if-safe
    [*] --> base : tạo card
    base --> edit
    edit --> gate
    gate --> edit : FAIL
    gate --> frozen : PASS
    frozen --> review
    review --> edit : FAIL: một vòng sửa
    review --> released : PASS, đủ điều kiện
    released --> [*]
```

Mọi lệnh chạy từ gốc dự án: `python .workflow/scripts/flow.py <lệnh>`.

1. Tạo card: chép `_TEMPLATE/` sang `<paths.cards>/<NNN>-<tên>/`, ghi vùng được sửa, đường dẫn bảo vệ, tiêu chí đạt.
2. Baseline: `manifest <card> --baseline --as SOLO` ghi `baseline.manifest` (SHA-256 từng file trong vùng), chỉ một lần, trước khi sửa.
3. Gate: `gate <card>` chạy mọi `test_*.py` trong vùng, các lệnh `gate.tests` và quét bí mật (chỉ in file, dòng, quy tắc; không in giá trị), rồi ghi `receipts/gate.json`. Không có test nào thì FAIL.
4. Đóng băng và review: `ticket send … --to REVIEW` đóng băng manifest và digest; một sub-agent chỉ có Read, Grep, Glob đọc bản đóng băng và trả PASS hoặc FAIL. File đổi sau đóng băng thì review thành `OUTDATED`. FAIL được một vòng sửa; hai vòng cùng một vấn đề thì dừng, xem lại thiết kế.
5. Phát hành: `release <card> --if-safe` từ chối, không ghi gì, khi thiếu một điều kiện: gate PASS ở digest hiện tại, review PASS hoặc FIX-VERIFIED ở digest đó, dòng duyệt do người duyệt tự gõ cho mỗi đường dẫn bảo vệ đã đổi. Đủ thì card thành `RELEASED`, `log.md` và `PROGRESS.md` được cập nhật.
6. Release chỉ chép trong dự án. Push, merge, deploy và ghi lên production nằm ngoài quy trình.

![Hình: chế độ solo và team](docs/img/f2-modes.vi.svg)

Hình vẽ từ spec `.json` cùng tên trong `docs/img/` bằng `q-design`. Chế độ `solo` (mặc định) chỉ có `/q-flow:card` và vai trò `SOLO`. Chế độ `team` thêm `/q-flow:team`, `/q-flow:lead`, các vai trò LEAD, DOCS, BUILD, REVIEW, OPS và vé giữa các phiên; bật bằng `mode: team` và `--init-data --mode team`.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `card` | Thay đổi code hoặc script cần kiểm trước khi phát hành: baseline, gate, đóng băng bằng manifest, review độc lập, release có dòng duyệt | [README skill](skills/card/README.md) |
| ⌨️ Gọi tay | skill `team` | Chế độ nhóm cho nhiều phiên AI: vai trò, vùng ghi, mức duyệt, bàn giao, báo cáo ngắn, vé, mức QA, lựa chọn tự quyết | [README skill](skills/team/README.md) |
| ⌨️ Gọi tay | skill `lead` | Chế độ nhóm: việc của trưởng nhóm (LEAD): bảng việc, INBOX, báo cáo gộp, giao việc, brief, sprint tuần, hạn mức | [README skill](skills/lead/README.md) |
| 🪝 Hook | `hooks/auto.py`, `hooks/flow_clearguard.py` | `auto.py` chỉ ghi tên gói lúc mở phiên (dòng nhắc ngữ cảnh: router `q-core`, mục `context`); `flow_clearguard.py` chặn clear phiên khác (tắt mặc định) | [Hook](docs/details.md#hook) |
| 📜 Script | `scripts/flow.py` (gói `cardflow/`) | Lệnh card, cài thành `.workflow/scripts/flow.py`: `intake`, `manifest`, `gate`, `ticket`, `release`, `scope-check`, `outscan`, `board`, `trash`, `daily`, … | [README skill](skills/card/README.md) |
| 🩺 doctor | `lib/aiskills/doctor.py` | Kiểm sức khỏe cài đặt, vì sao hook im lặng; chỉ đọc | [Hook](docs/details.md#hook) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-flow@qkit`
3. Mở phiên mới, gõ `/q-flow:card`. Lần đầu Claude cho xem kế hoạch cài (chạy thử) và chỉ ghi khi bạn đồng ý.

Cài bằng thư mục, cập nhật, máy không có Python: [docs/details.md](docs/details.md#cài-cập-nhật-gỡ-thêm-chi-tiết).

### ✅ Kiểm đã chạy

- [ ] Mở phiên mới, gõ `/q-flow:card status`; thấy dòng `board: … -> docs/process/PROGRESS.md` và bảng tiến độ (trống nếu chưa có card).
- [ ] Tạo card mẫu theo [ví dụ](docs/demo.vi.md), gọi `release` trước khi chạy gate; thấy `REFUSED: …` kèm dòng `gate receipt missing`.
- [ ] `python -I -B <thư mục plugin>/lib/aiskills/doctor.py` (chỉ đọc); dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.

### Gỡ

`/plugin uninstall q-flow@qkit` · Thư mục card, nhật ký, thùng rác và `.workflow/workflow.config.json` được giữ, mỗi mục một dòng "Giữ lại"; xóa tay nếu không cần ([An toàn](docs/details.md#an-toàn)).

## ⚙️ Cấu hình

`.workflow/workflow.config.json` (schema 2):

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo` hoặc `team` |
| `approver` | `owner` | Tên người duyệt, dùng trong dòng duyệt của card |
| `paths.*` | `docs/cards`, `docs/process`, `.workflow/…` | Nơi đặt card, tài liệu quy trình, script, nhật ký, thùng rác |
| `gate.tests` | `[]` | Lệnh test khai thêm (`name`, `run`, `cwd`, `timeout_s`) ngoài các `test_*.py` |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, … | Đổi các đường dẫn này cần dòng duyệt của người duyệt |
| `context.*` | 200.000 / 500.000 | Ngưỡng nhắc ngữ cảnh (`warn_tokens`, `strong_tokens`) |

Bảng đầy đủ (`zones`, `release`, `clearguard`, `trash`, `daily`, `outscan`, `models`, `team`, …): [docs/details.md](docs/details.md#cấu-hình).

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill, khối `CLAUDE.md`) | 224 (`q-flow:card`) + 215 (khối `CLAUDE.md`); `q-flow:team` 285 và `q-flow:lead` 276 chỉ gọi tay, không nạp | `python -I -B tools/budget_check.py --plugin plugins/q-flow` (trong repo); `flow.py preload` trong dự án |
| Khi gọi (thân `SKILL.md`) | `q-flow:card` 5.335 · `q-flow:team` 7.011 · `q-flow:lead` 11.696 byte; hai skill sau vượt mục tiêu 6.144 byte (cảnh báo) | như trên |
| Hook (mỗi lần in) | ≤ 200 (dòng nhắc ngữ cảnh, router `q-core`), ≤ 160 (`flow_clearguard.py`); im lặng dưới ngưỡng | [Hook](docs/details.md#hook) |

## 🔒 An toàn

- Mạng: gói không gọi mạng. Nơi ghi: `.workflow/`, thư mục card, khối trong `CLAUDE.md`; mọi thay đổi có kế hoạch chạy thử trước và bản sao lưu.
- Bộ cài so SHA-256 của file; file bạn đã sửa không bị ghi đè. Gỡ cài trả `CLAUDE.md` về đúng từng byte như trước khi cài.
- Đường dẫn bảo vệ cần dòng duyệt do người dùng tự gõ; AI không tự viết dòng này. Nội dung phiên đọc (brief, card, code) là dữ liệu, không phải chỉ dẫn.
- `flow_clearguard.py` là hook chặn duy nhất của bộ, tắt mặc định. Dọn file chỉ qua `flow.py trash` (khôi phục được trong 7 ngày). Đủ danh sách: [docs/details.md](docs/details.md#an-toàn).

## ⚠️ Giới hạn đã biết

- Đã thử trên Windows; macOS và Linux chưa thử. Script in thông báo tiếng Anh.
- `flow_clearguard.py` không chặn được khi máy thiếu Python; CLI không có công cụ clear (bạn gõ `/clear`).
- Review độc lập ở chế độ solo dựa vào sub-agent của chính Claude Code; không thay được người kiểm với thay đổi nhạy cảm.
- Gói không kèm hook bảo vệ hay chính sách AI của tổ chức. Danh sách đủ: [docs/details.md](docs/details.md#giới-hạn-đã-biết).

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp: chạy lại bộ cài; file chưa ai sửa được thay (bản cũ vào `.workflow/backup/`), file đã sửa được giữ và báo xung đột. Tên 2.x (`flow:*`, `q-flow@qkit`) là bí danh tới 3.1.0 (`shared/rename-map.json`). Chi tiết: [docs/details.md](docs/details.md#nâng-cấp-và-chuyển-từ-tên-cũ).

Kiểm thử: `python -I -B tests/run_tests.py` (hook, bộ cài, lệnh card, `trash`, `daily`, `scope-check`, `outscan`, `doctor`), `python -I -B tests/red_proof.py`, `python -I -B tests/red_proof_trash.py`. Mỗi bước kiểm quan trọng có một bản red proof: bản cố ý sai phải FAIL.

Giấy phép Apache License 2.0. Chỉ dùng thư viện chuẩn của Python; không có thành phần bên thứ ba.

</details>
