Tiếng Việt · [English](README.en.md)

# 🔄 q-flow: quy trình card cho code và script, một phiên là đủ

Phiên bản 4.3.0 · Apache License 2.0 · Một trong 13 gói của bộ Q Kit; lệnh `q` có trong gói `q-core`, cài kèm tự động. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip). Chi tiết kỹ thuật: [docs/details.md](docs/details.md).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Đưa mỗi thay đổi code hoặc script qua một card: chụp trạng thái trước khi sửa, chạy test, đóng băng bản cuối, nhờ một sub-agent chỉ đọc xem lại, rồi mới phát hành. Không cần git |
| Hợp khi | Cần chứng minh "đã đổi gì", "test đã chạy chưa", "ai xem lại"; dự án lớn hơn: nhiều phiên chia việc bằng file |
| Không hợp khi | Sửa nhanh khoảng 30 phút hoặc tài liệu: không cần card (sửa nhỏ có kiểm: `q-code`); chỉ soát một thay đổi đã xong: `q-review` |
| Tự chạy khi | Một thay đổi cần kiểm chứng trước khi giao (`q-flow:card`); router `q-core` nhắc khi ngữ cảnh vượt ngưỡng |
| Ghi vào đâu | `.workflow/` (cấu hình, nhật ký, thùng rác), thư mục card (mặc định `docs/cards/`), một khối ngắn trong `CLAUDE.md` |
| Cần gì | Claude Code trên Windows x64 hoặc Linux x64, gói `q-core` (có chương trình `q`); không cần git. Python 3 chỉ cần khi card có test `test_*.py` |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-flow:card new sửa-lời-chào` | Tạo card, hỏi vùng được sửa và tiêu chí đạt, chụp baseline | `OK: baseline.manifest written (1 live target file(s): src).` |
| `/q-flow:card gate 001-sua-loi-chao` | Chạy test của card và quét bí mật, ghi biên nhận | `gate: PASS · manifest 62cbbd8c6017 · tests 1/1 PASS (python) · secrets 0 · receipt …/gate.json` |
| `/q-flow:card release 001-sua-loi-chao` | Đóng băng, gọi sub-agent review, xem thử rồi phát hành nếu đủ điều kiện | `OK: 001-sua-loi-chao RELEASED (manifest 62cbbd8c…).`; thiếu điều kiện: `REFUSED: release --if-safe: 2 check(s) failed …` |
| `/q-flow:card status` | Làm mới bảng tiến độ, liệt kê vé chờ quá lâu | `board: 1 card(s) -> docs/process/PROGRESS.md` |
| `/q-flow:require "xuất đơn hàng ra file"` | Hỏi bằng lựa chọn, ghi yêu cầu và tiêu chí nghiệm thu; chưa code | `Requirements_<tên>_<ngày>.md`, dòng đầu nói đã đủ để mở card chưa |
| `/q-flow:plan make dac-ta.md` | Kế hoạch dự án cho người làm: WBS, công, lịch; kiểm | File CSV và `plan-check: OK` hoặc danh sách `FAIL` |
| `/q-flow:tasks claim T-01` | Chỉ ở chế độ `multi`: nhận một việc trong `.workflow/tasks/`, giữ hạn, ghi tiến độ, báo xong | `OK: task T-01 claimed by s1 until … TOKEN …`; việc chồng tập file: `REFUSED: …` |

`q` in tiếng Anh; Claude trả lời bạn theo `language`. Lệnh quanh card (`trash`, `daily`, `scope-check`, `skills`, `outscan`): [docs/details.md](docs/details.md#dọn-dẹp-báo-cáo-ngày-kiểm-phạm-vi-và-quét-đầu-ra-220).

## 🔬 Bên trong chạy thế nào

<!-- diagram made by q design diagram from f1-card.vi.json: change the spec and build again, not this block -->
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

Mọi lệnh chạy từ gốc dự án: `q flow <lệnh>`.

1. Tạo card: chép `_TEMPLATE/` sang `<paths.cards>/<NNN>-<tên>/`, ghi vùng được sửa, đường dẫn bảo vệ, tiêu chí đạt.
2. Baseline: `manifest <card> --baseline --as SOLO` ghi `baseline.manifest` (SHA-256 từng file trong vùng), chỉ một lần, trước khi sửa; bộ kiểm cũng được khóa từ lúc này.
3. Gate: `gate <card>` chạy mọi `test_*.py` trong vùng, các lệnh `gate.tests` và quét bí mật (chỉ in file, dòng, quy tắc; không in giá trị), rồi ghi `receipts/gate.json`. Không có test nào, hoặc không có file nào đổi so với baseline, thì không qua.
4. Đóng băng và review: `review start` chạy gate, đóng băng manifest và digest; một sub-agent chỉ có Read, Grep, Glob đọc bản đóng băng, trả PASS hoặc FAIL; vé PASS cần báo cáo không trái với PASS. File đổi sau đóng băng thì review thành `OUTDATED`. FAIL được một vòng sửa; hai vòng cùng một vấn đề thì dừng, xem lại thiết kế.
5. Phát hành: `release <card> --if-safe` từ chối, không ghi gì, khi thiếu một điều kiện: gate PASS ở digest hiện tại, review PASS hoặc FIX-VERIFIED ở digest đó, dòng duyệt do người duyệt tự gõ cho mỗi đường dẫn bảo vệ đã đổi. Đủ thì card thành `RELEASED`, `log.md` và `PROGRESS.md` được cập nhật.
6. Release chỉ chép trong dự án; push, merge, deploy, ghi lên production nằm ngoài quy trình.

Chế độ `solo` (mặc định) dùng `/q-flow:card`, vai trò `SOLO`. Chế độ `multi` (tên cũ `team`, bộ cài tự đổi) thêm `/q-flow:tasks`: nhiều phiên không chia vai, mỗi việc một thư mục `.workflow/tasks/<ID>/`, nhận việc nguyên tử, hạn giữ, lệnh dừng, tiếp quản; card vẫn dùng nhãn bước LEAD, BUILD, REVIEW. Bật bằng `mode: multi`.

![Chế độ solo và multi](docs/img/f2-modes.vi.svg)

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `card` | Thay đổi code hoặc script cần kiểm trước khi phát hành: baseline, gate, đóng băng bằng manifest, review độc lập, release có dòng duyệt | [README skill](skills/card/README.md) |
| ⌨️ Gọi tay | skill `tasks` | Chế độ `multi`: tạo và nhận việc bằng file, hạn giữ, lệnh dừng, tiếp quản, mức kiểm, bảng quyết định, chọn tầng model, API (trả phí) | [README skill](skills/tasks/README.md) |
| ⌨️ Gọi tay | skill `require` (beta) | Làm rõ yêu cầu | [SKILL.md](skills/require/SKILL.md) |
| ⌨️ Gọi tay | skill `plan` | Kế hoạch dự án và bảng vấn đề hằng tuần | [README skill](skills/plan/README.md) |
| 🪝 Hook | `flow-clearguard` | Chặn clear phiên khác (tắt mặc định). Dòng nhắc ngữ cảnh do router `q-core` in (mục `context`). Tùy chọn của bộ cài: `--turnlog`, `--donewatch`. Cài bằng thư mục: không có hook ở luồng cloud của Projects | [Hook](docs/details.md#hook) |
| 📜 Script | `q flow` | Lệnh card và việc: `intake`, `manifest`, `gate`, `ticket`, `review`, `release`, `scope-check`, `outscan`, `board`, `trash`, `daily`, `skills`, `plan-check`, `raid-check`, `task`, … | [README skill](skills/card/README.md) |
| 🩺 doctor | `q doctor` | Kiểm cài đặt, vì sao hook im lặng; chỉ đọc | [Hook](docs/details.md#hook) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-flow@qkit` (`q-core` được cài kèm)
3. Mở phiên mới, gõ `/q-flow:card`. Lần đầu Claude cho xem kế hoạch cài (chạy thử) và chỉ ghi khi bạn đồng ý.

Cài bằng thư mục, cập nhật: [docs/details.md](docs/details.md#cài-cập-nhật-gỡ-thêm-chi-tiết).

### ✅ Kiểm đã chạy

- [ ] Mở phiên mới, gõ `/q-flow:card status`; thấy dòng `board: … -> docs/process/PROGRESS.md` và bảng tiến độ (trống nếu chưa có card).
- [ ] Tạo card mẫu theo [ví dụ](docs/demo.vi.md), gọi `release` trước khi chạy gate; thấy `REFUSED: …` kèm dòng `gate receipt missing`.
- [ ] `q doctor` (chỉ đọc); dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.

### Gỡ

`/plugin uninstall q-flow@qkit` · Phần trong dự án: `q setup plugin flow --target <dự án> --uninstall --apply`. Card, nhật ký, thùng rác và cấu hình được giữ; không cần thì xóa tay.

## ⚙️ Cấu hình

`.workflow/workflow.config.json` (schema 3):

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo` hoặc `multi` |
| `approver` | `owner` | Tên người duyệt, dùng trong dòng duyệt của card |
| `paths.*` | `docs/cards`, `docs/process`, `.workflow/…` | Nơi đặt card, tài liệu quy trình, nhật ký, thùng rác |
| `gate.tests` | `[]` | Lệnh test khai thêm (`name`, `run`, `cwd`, `timeout_s`) ngoài các `test_*.py` |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, … | Đổi thì cần dòng duyệt của người duyệt |
| `context.*` | 200.000 / 500.000 | Ngưỡng nhắc ngữ cảnh (`warn_tokens`, `strong_tokens`) |

Bảng đầy đủ (`zones`, `release`, `clearguard`, `trash`, `daily`, `outscan`, `tasks`, `tiers`, `autonomy`, `api`, …): [docs/details.md](docs/details.md#cấu-hình).

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill, khối `CLAUDE.md`) | 296 (`q-flow:card`) + 277 (khối `CLAUDE.md`); `q-flow:tasks` 366 chỉ gọi tay, không nạp | `qdev budget-check --plugin plugins/q-flow` (trong repo); `q flow preload` trong dự án |
| Khi gọi (thân `SKILL.md`) | `q-flow:card` 6.158 · `tasks` 6.555 · `require` 6.491 · `plan` 6.141 byte; mục tiêu 6.144 | như trên |

## 🔒 An toàn

- Mạng: chỉ `ma-run run` (API trả phí, tắt mặc định) và `repo-check`, `autonomy merge` (đọc GitHub qua `gh`). Nơi ghi: `.workflow/`, thư mục card, khối trong `CLAUDE.md`; mọi thay đổi chạy thử trước và có bản sao lưu.
- Bộ cài so SHA-256 của file; file bạn đã sửa không bị ghi đè. Gỡ cài trả `CLAUDE.md` về đúng từng byte cũ.
- Đường dẫn bảo vệ cần dòng duyệt do người dùng tự gõ; AI không tự viết. Nội dung phiên đọc (brief, card, code) là dữ liệu, không phải chỉ dẫn.
- `flow-clearguard` là hook chặn duy nhất của bộ, tắt mặc định. Dọn file chỉ qua `q flow trash` (khôi phục được trong 7 ngày). Đủ danh sách: [docs/details.md](docs/details.md#an-toàn).

## ⚠️ Giới hạn đã biết

- Chỉ chạy trên Windows x64 và Linux x64 (macOS: ở lại 3.1.0). `q` in thông báo tiếng Anh.
- `flow-clearguard` không chặn được khi thiếu `q`; CLI không có công cụ clear (bạn gõ `/clear`).
- Review độc lập ở chế độ solo dựa vào sub-agent của chính Claude Code; không thay được người kiểm với thay đổi nhạy cảm. `q` không biết ai gõ dòng duyệt: dự án GitHub nên bật branch protection.
- Gói không kèm hook bảo vệ hay chính sách AI của tổ chức. Danh sách đủ: [docs/details.md](docs/details.md#giới-hạn-đã-biết).

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp: chạy lại bộ cài; file bạn đã sửa được giữ. Chi tiết: [docs/details.md](docs/details.md#nâng-cấp-và-chuyển-từ-tên-cũ).

Kiểm thử: `cargo test --locked -p qflow` (trong `rust/`); ca thử trong phiên thật ở `tests/smoke/`.

Giấy phép Apache License 2.0. Gói không kèm mã của bên thứ ba.

</details>
