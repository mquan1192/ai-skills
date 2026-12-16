Tiếng Việt · [English](README.en.md)

# ⚙️ q-core: gói nền của Q Kit, một router nhắc đúng lệnh cho mọi gói

Phiên bản 3.1.0 · Apache License 2.0 · Gói nền của bộ Q Kit (mới ở 3.0.0). Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Nhận mọi sự kiện hook của Claude Code bằng **một** tiến trình, rồi nhắc Claude đúng lệnh `/q-gói:skill` (tối đa một dòng mỗi lượt) cho các gói Q Kit đang bật. Thêm 4 lệnh gõ tay: xem gói, xem trạng thái, khám lỗi, lập kế hoạch cài |
| Hợp khi | Bạn dùng từ hai gói Q Kit trở lên; bạn muốn biết vì sao một dòng nhắc không hiện |
| Không hợp khi | Bạn không muốn dòng nhắc tự động: không cài gói này, các gói khác vẫn chạy skill bình thường |
| Tự chạy khi | Mỗi sự kiện: mở phiên, gửi prompt, sau khi dùng công cụ, lệnh Bash lỗi. 4 skill chỉ chạy khi bạn gõ |
| Ghi vào đâu | File trạng thái `<claude home>/qkit/state/` (khóa mục, giờ, số lượt; không lưu prompt). Skill: không ghi gì |
| Cần gì | Claude Code, Python 3.8 trở lên (chỉ thư viện chuẩn), `bash` (Windows: Git Bash) |

| Skill | Gõ thử | Nhận được |
|---|---|---|
| 📋 `help` | `/q-core:help` | `Q Kit (qkit): 11 plugin(s)` rồi từng gói, skill, `[typed]` = chỉ gõ tay |
| 📡 `status` | `/q-core:status` | Router, gói đang bật, công tắc nhắc, kết quả selftest |
| 🩺 `doctor` | `/q-core:doctor` | Khám chỉ đọc; mỗi `WARN` kèm lệnh sửa; dòng cuối `doctor: OK` |
| 🧰 `setup` | `/q-core:setup` | Kế hoạch cài từng bước kèm lệnh; không ghi gì |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| "dịch mail này sang tiếng Nhật" (không gõ lệnh) | Router khớp nhóm dịch | Một dòng nhắc nêu `/q-write:translate` |
| `/q-core:status` | Chạy `qcore.py status` | `router: q-core enabled; selftest OK 20 ms (register ok, line ok, once ok, turn ok)` |
| `/q-core:doctor` | Khám cài đặt, kể cả router | `OK   router    auto.py selftest passed in 16 ms (…)` rồi `doctor: OK` |
| "tắt nhắc tự động mục review" | Chạy `auto.py off review` | Mục `review` tắt ở phạm vi người dùng; các mục khác giữ nguyên |
| `/q-core:setup` | Lập kế hoạch cài | `1. [todo] check Python and the installs` … `setup: plan only, nothing written` |

## 🔬 Bên trong hoạt động thế nào

![Router q-core: sự kiện của Claude Code, một tiến trình router đọc trạng thái và luật, khớp thì in một dòng nhắc, không khớp hoặc lỗi thì im lặng](../../docs/img/h11-router.vi.svg)

```mermaid
---
title: "Một phiên có q-core"
---
sequenceDiagram
    participant cc as Claude Code
    participant pk as Các gói (q-write, q-kb…)
    participant rt as Router q-core
    participant st as File trạng thái
    cc->>pk: SessionStart
    pk->>st: --register: ghi tên gói, không in
    cc->>rt: SessionStart, prompt, sau công cụ
    rt->>rt: lấy khóa sự kiện (O_EXCL)
    rt->>st: đọc gói đang bật, mục đã nhắc
    rt-->>cc: tối đa 1 dòng /q-gói:skill
    Note over rt: lỗi, quá 2 giây, sub-agent: im lặng, thoát 0
```

**Công nghệ:** Python 3.8 thư viện chuẩn; luật nhắc là dữ liệu JSON (`lib/aiskills/auto.rules.json`); hook gọi qua `hooks/run-hook.sh` (bash). Router Go (`go/bin/q.exe`, 3.0.1): **Go chạy trước (thử nghiệm; red proof 24/24), Python dự phòng**. `q.exe` không nằm trong mã nguồn repo; zip `q-core` của bản phát hành kèm sẵn (Go 1.27.5, SHA-256 `4b9d22b81f2a…` trong `SHA256SUMS.txt` và `lib/aiskills/gorouter.py`). Trên Windows, `hooks/run-hook.sh` kiểm SHA-256 và `q.exe --selftest` ở hook đầu tiên (ghi `go/bin/q.exe.ok`) rồi cho `q.exe` trả lời; thiếu `q.exe`, SHA-256 lạ, selftest hỏng hay `q.exe` lỗi khi chạy thì Python trả lời, không chặn gì. Máy có Go dựng lại bằng `go/build.ps1`. Trên máy đo (đang tải nặng), Go nhanh hơn Python gọi thẳng 1,3–2,1 giây mỗi sự kiện; số này chỉ để so tương đối.

**Kỹ thuật chính** (mỗi ý kèm file nguồn):

1. 🔀 **Một tiến trình thay sáu.** Bản 2.x mỗi gói chạy hook riêng cho mỗi sự kiện. Từ 3.0.0 các gói chỉ `--register` lúc mở phiên; router chạy một lần mỗi sự kiện. Đo trên máy thử (14/12/2026, 20 lần, trung vị): 6 tiến trình song song khoảng 1.000–1.400 ms, một tiến trình khoảng 215–330 ms (`hooks/hooks.json`, `lib/aiskills/auto.py`).
2. 🔒 **Khóa sự kiện.** Router tạo file khóa theo phiên và mã sự kiện bằng `O_CREAT | O_EXCL`: q-core bật ở hai phạm vi, hoặc còn gói 2.x cài lẫn, thì tiến trình thứ hai thoát im lặng, vẫn chỉ một dòng (`auto.py`).
3. 🎯 **Chín mục, số nhỏ thắng.** `kb-first` 1, `debug` 2, `writing-prompt` 3, `figure` 4, `review` 5, `writing-file` 6, `code-check` 7, `kb-fresh` 8, `context` 9. Nhiều mục cùng khớp thì lấy mục số nhỏ nhất; mục chỉ chạy khi gói của nó đã ghi tên; đã nhắc trong lượt thì không nhắc lại (`auto.py` `ITEMS`).
4. 🧭 **Chuỗi thiết kế 10 bước.** Prompt có từ thiết kế mở chuỗi: mỗi lượt nhắc bước kế chưa làm (`[thiết kế k/10]`); bước xong khi skill được gọi hoặc file được ghi; chuỗi đóng sau `/clear` hoặc khi hết việc thiết kế (`auto_chain.py`, `auto.chain.json`).
5. 🎚️ **Công tắc "tắt thắng".** Hai file `qkit.auto.json` (người dùng, dự án); một phạm vi ghi `false` là tắt; file thiếu hoặc hỏng tính là bật. Câu hỏi xem / đổi công tắc trong chat luôn có dòng trả lời (`auto.py on|off`).
6. 🛡️ **Không bao giờ làm hỏng lượt.** Không chặn công cụ, không gọi mạng hay model, không in hay lưu prompt. Lỗi, quá 2 giây, sub-agent, gói thiếu: thoát 0, im lặng. Trạng thái theo băm đường dẫn dự án, giữ 50 phiên cuối.
7. 🧪 **selftest trong tiến trình.** `auto.py selftest` chạy một vòng router trong thư mục tạm (ghi tên, một dòng, lặp lại thì im, đếm lượt), in số ms; `status` và `doctor` gọi nó. Lần chạy 14/12/2026: `selftest: OK 32.3 ms`.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| 🪝 Hook | `hooks/hooks.json` | Router: 4 sự kiện, mỗi sự kiện một lệnh `auto.py hook --plugin q-core` | [hooks.json](hooks/hooks.json) |
| ⌨️ Gọi tay | skill `help`, `status`, `doctor`, `setup` | Danh sách gói; trạng thái; khám; kế hoạch cài | [skills/](skills/) |
| 📜 Script | `scripts/qcore.py` | `help`, `status`, `setup`; chỉ đọc | [qcore.py](scripts/qcore.py) |
| 📜 Script | `lib/aiskills/` | Router (`auto.py`, `auto_chain.py`), luật, `doctor.py`, bộ cài chung | [auto.py](lib/aiskills/auto.py) |
| 📜 Script | `go/` | Router Go (`q.exe`, thử nghiệm; dựng bằng `build.ps1`, kiểm bằng `--selftest`) | [BUILD.md](go/BUILD.md) |
| 📜 Script | `lib/aiskills/gorouter.py` | Kiểm `q.exe` trước khi Go trả lời (SHA-256 + selftest), dòng Go của `doctor` | — |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-core@qkit`, rồi các gói bạn cần
3. Mở phiên mới (hook chỉ nạp khi bắt đầu phiên), gõ `/q-core:doctor`.

### ✅ Kiểm đã chạy

Từ gốc repo, ngày 14/12/2026:

- `python -I -B plugins/q-core/tests/test_q_core.py` → `Ran 19 tests` · `OK` (help, status, setup, dòng router của doctor; có ca red proof).
- `python -I -B plugins/q-core/tests/test_go_first.py` (3.0.1, 15/12/2026, có `QKIT_TEST_QEXE`) → `Ran 10 tests` · `OK`: Go trả lời khi không có Python, thiếu `q.exe`, `q.exe` hỏng, `q.exe` lỗi khi chạy, `QKIT_ROUTER=python`, `q.exe.off`.
- `python -I -B plugins/q-core/lib/aiskills/auto.py selftest` → `selftest: OK 32.3 ms (register ok, line ok, once ok, turn ok)`.
- `python -I -B -m unittest discover -s tools/tests -p test_auto.py`: router, `--register`, khóa sự kiện, nhóm translate / mail / glossary, kèm red proof.
- [ ] Việc bạn tự kiểm: mở phiên mới, gõ `/q-core:status`; thấy `router: q-core enabled`.

### Gỡ

`/plugin uninstall q-core@qkit`. Các gói khác vẫn chạy skill, chỉ mất dòng nhắc; `doctor` báo WARN "q-core is not enabled".

## ⚙️ Cấu hình

| Nơi | Việc |
|---|---|
| `~/.claude/qkit.auto.json`, `<dự án>/.claude/qkit.auto.json` | Bật / tắt từng mục; tắt ở một phạm vi là tắt. Lệnh: `auto.py off <mục>`, `auto.py on all`, thêm `--scope project` cho phạm vi dự án |
| `AI_SKILLS_STATE_DIR` | Đổi thư mục trạng thái |
| `QKIT_ROUTER=python`, hoặc file `go/bin/q.exe.off` | Tắt router Go, chỉ dùng Python |

Từ 3.1.0 tên trạng thái là `qkit.auto.json`, `qkit/state/` (và `.qkit.json`, dòng `[qkit]`). Tên cũ (`ai-skills.auto.json`, `ai-skills/state/`) vẫn được đọc khi chưa có file mới; script cài đổi tên file trong dự án, file ở thư mục người dùng không bị đổi tên.

## 📏 Chi phí ngữ cảnh

| Lớp | Số đo | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 0 ký tự (cả 4 skill chỉ gõ tay) | `python -I -B tools/budget_check.py --plugin plugins/q-core` |
| Khi gõ lệnh (thân `SKILL.md`) | `help` 1.295 · `status` 1.438 · `setup` 1.760 · `doctor` 1.957 byte | như trên |
| Hook | tối đa một dòng (≤ 200 ký tự) mỗi lượt | `auto.py status` |

## 🔒 An toàn

- Không gọi mạng, không gọi model, không lưu prompt; file trạng thái chỉ giữ khóa mục, giờ, số lượt.
- Hook không chặn công cụ; lỗi, chậm quá 2 giây hay thiếu Python thì im lặng.
- `setup` chỉ in kế hoạch; lệnh `/plugin …` do bạn gõ.

## ⚠️ Giới hạn đã biết

- Thiếu q-core thì các gói khác không có dòng nhắc (chủ ý ở 3.0.0).
- Router Go là thử nghiệm (red proof 24/24); chỉ Windows. `q.exe` bị thay bằng file có ngày sửa cũ hơn `q.exe.ok` thì không được kiểm lại: xóa `go/bin/q.exe.ok` (`doctor` báo WARN khi SHA-256 lạ).
- Lúc mở phiên, gói ghi tên chậm hơn 0,2 giây thì dòng trạng thái đầu phiên có thể thiếu gói đó; từ prompt đầu tiên router đã thấy đủ.
- `help` chỉ thấy gói nằm cạnh q-core (cùng marketplace). Số đo thời gian là của một máy thử; lần đo lại lúc máy bận bị nhiễu, chưa dùng.

## Chi tiết thêm

Lịch sử: [CHANGELOG.md](CHANGELOG.md). Giấy phép Apache-2.0 (file `LICENSE` ở gốc repo).
