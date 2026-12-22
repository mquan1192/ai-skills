Tiếng Việt · [English](README.en.md)

# ⚙️ q-core: gói nền của Q Kit, một router nhắc đúng lệnh cho mọi gói

Phiên bản 4.0.0 · Apache License 2.0 · Gói nền của bộ Q Kit (mới ở 3.0.0). Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Mang theo chương trình `q` mà skill của các gói khác gọi. Nhận mọi sự kiện hook của Claude Code bằng **một** tiến trình, rồi nhắc Claude đúng lệnh `/q-gói:skill` (tối đa một dòng mỗi lượt) cho các gói Q Kit đang bật. Thêm 4 lệnh gõ tay: tìm skill hợp việc, xem trạng thái, khám lỗi, lập kế hoạch cài |
| Hợp khi | Bạn dùng gói Q Kit nào có lệnh `q` (kiểm, đo, dựng file); bạn muốn dòng nhắc tự động; bạn muốn biết vì sao một dòng nhắc không hiện |
| Không hợp khi | Bạn không dùng gói Q Kit nào khác. Mọi gói khác khai báo cần `q-core`: Claude Code cài nó cùng gói đầu tiên, không bỏ riêng nó được |
| Tự chạy khi | Mỗi sự kiện: mở phiên, gửi prompt, sau khi dùng công cụ, lệnh shell lỗi, sub-agent xong việc. 4 skill chỉ chạy khi bạn gõ |
| Ghi vào đâu | `bin/` trong thư mục của gói (chương trình `q`). File trạng thái `<claude home>/qkit/state/` (khóa mục, giờ, số lượt; không lưu prompt). Skill: không ghi gì |
| Cần gì | Claude Code trên Windows x64 hoặc Linux x64; không cần Python. **Windows cần Git for Windows**. macOS và Linux arm64: ở lại Q Kit 3.1.0 |

| Skill | Gõ thử | Nhận được |
|---|---|---|
| 📋 `help` | `/q-core:help tôi muốn dịch một file` | Tối đa 5 skill hợp việc, mỗi skill một dòng; không nêu việc thì ra cả danh sách theo gói |
| 📡 `status` | `/q-core:status` | Router, gói đang bật, công tắc nhắc, kết quả selftest |
| 🩺 `doctor` | `/q-core:doctor` | Khám chỉ đọc; mỗi `WARN` kèm lệnh sửa; dòng cuối `doctor: OK` |
| 🧰 `setup` | `/q-core:setup` | Kế hoạch cài và gỡ từng bước kèm lệnh; bạn đồng ý bước nào Claude mới chạy bước đó |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| "dịch mail này sang tiếng Nhật" (không gõ lệnh) | Router khớp nhóm dịch | Claude nhận một dòng nhắc nêu `/q-write:translate` |
| `/q-core:status` | Chạy `q core status` | `router: q-core enabled; selftest OK 3 ms (register ok, line ok, once ok, turn ok)` |
| `/q-core:doctor` | Chạy `q doctor` | `OK   program   the program bin/linux-x64/q is the published one (SHA-256)` … `doctor: OK` |
| "tắt nhắc tự động mục review" | Chạy `q auto off review` | Mục `review` tắt ở phạm vi người dùng; các mục khác giữ nguyên |
| `/q-core:setup` | Chạy `q core setup` | `1. [todo] check the installs` … `setup: plan only, nothing written` |

## 🔬 Bên trong hoạt động thế nào

![Router q-core: sự kiện của Claude Code, một tiến trình router đọc trạng thái và luật, khớp thì in một dòng nhắc, không khớp hoặc lỗi thì im lặng](../../docs/img/h11-router.vi.svg)

```mermaid
---
title: "Một phiên có q-core"
---
sequenceDiagram
    participant cc as Claude Code
    participant bo as boot/q-boot
    participant rt as q hook (router)
    participant st as File trạng thái
    cc->>bo: SessionStart
    bo->>bo: thiếu q thì tải, kiểm SHA-256
    bo->>rt: chạy router
    cc->>rt: prompt, sau công cụ
    rt->>rt: lấy khóa sự kiện
    rt->>st: đọc gói đang bật, mục đã nhắc
    rt-->>cc: tối đa 1 dòng /q-gói:skill
    Note over rt: lỗi, quá 2 giây, sub-agent: im lặng, thoát 0
```

**Công nghệ:** một chương trình Rust duy nhất tên `q`, không cần Python hay thư viện ngoài. Kho mã chỉ chứa `boot/` (script tải và bảng SHA-256), không chứa file chạy.

**Kỹ thuật chính:**

1. 📥 **Tải một lần, kiểm rồi mới chạy.** Lúc mở phiên, `boot/q-boot.sh` (Windows không có Git Bash: `boot/q-boot.ps1`) tải đúng file cho máy từ bản phát hành trên GitHub, so SHA-256 với bảng đi kèm gói rồi mới đặt vào `bin/`. Lệch băm thì bỏ file. Các phiên sau không tải nữa. Tải lỗi: một dòng báo, các hook im lặng, một giờ sau mới thử lại.
2. 🔀 **Một tiến trình cho mỗi sự kiện.** Router đọc gói đang bật từ `enabledPlugins` (người dùng, dự án, local; phạm vi gần nhất thắng) rồi quyết định một dòng cho cả bộ. Đo 22/12/2026, Linux, 20 lần, trung vị: khoảng 14 ms mỗi câu nhắc ([số đo](../../docs/guide/internals.md)).
3. 🔒 **Khóa sự kiện.** Router tạo file khóa theo phiên và sự kiện: q-core bật ở hai phạm vi thì tiến trình thứ hai thoát im lặng, vẫn chỉ một dòng.
4. 🎯 **Mười hai mục, số nhỏ thắng.** `kb-first` 1, `debug` 2, `writing-prompt` 3, `figure` 4, `review` 5, `writing-file` 6, `code-check` 7, `kb-fresh` 8, `context` 9, `plugin-hint` 10, `lang-rules` 11, `skill-hint` 12. Nhiều mục cùng khớp thì lấy mục số nhỏ nhất, riêng `skill-hint` được in trước; mục chỉ chạy khi gói của nó đang bật.
5. 🧭 **Chuỗi thiết kế 10 bước.** Prompt có từ thiết kế mở chuỗi: mỗi lượt nhắc bước kế chưa làm; bước xong khi skill được gọi hoặc file được ghi; chuỗi đóng sau `/clear` hoặc khi hết việc thiết kế.
6. 🙋 **Chỉ nhắc khi chính bạn gõ.** Báo cáo của tác vụ nền, tin tự động và sub-agent không nhận dòng nhắc nào.
7. 🎚️ **Công tắc "tắt thắng".** Hai file `qkit.auto.json` (người dùng, dự án); một phạm vi ghi `false` là tắt; file thiếu hoặc hỏng tính là bật.
8. 🛡️ **Không làm hỏng lượt.** Router không chặn công cụ, không gọi mạng hay model, không lưu prompt. Trạng thái theo băm đường dẫn dự án, giữ 50 phiên cuối. Riêng khi q-flow bật, hook chặn việc xóa phiên còn dở (`flow-clearguard`) có thể từ chối một lệnh xóa phiên.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| 🪝 Hook | `hooks/hooks.json` | Mỗi sự kiện một lệnh `q hook …`; mở phiên thì chạy `boot/q-boot` trước | [hooks.json](hooks/hooks.json) |
| ⌨️ Gọi tay | skill `help`, `status`, `doctor`, `setup` | Tìm skill; trạng thái; khám; kế hoạch cài và gỡ | [skills/](skills/) |
| 📜 Lệnh | `q core help`, `q core status`, `q core setup`, `q doctor` | Chỉ đọc, in ra màn hình; thêm `--json` cho máy đọc | `q core --help` |
| 📜 Lệnh | `q auto status`, `q auto on`, `q auto off` | Xem và đổi công tắc nhắc | mục Cấu hình bên dưới |
| 📜 Lệnh | `q setup env`, `q setup plugin design`, `flow`, `kb` | Xem máy và file chạy; cài kiểu thư mục (chạy thử trước) | `q setup --help` |
| 📜 Lệnh | `q setup plan`, `apply`, `rollback` | Cài, nâng, trả lại cả bộ trong một dự án | [install.md](../../docs/guide/install.md) |
| 📥 Tải | `boot/` | Tải và kiểm chương trình `q` | mục Cài bên dưới |

## 📦 Cài, kiểm, gỡ

1. `claude plugin marketplace add mquan1192/ai-skills` (hoặc thư mục đã giải nén zip của bộ)
2. `claude plugin install <gói>@qkit` cho từng gói bạn cần; `q-core` được cài kèm gói đầu tiên. Thêm `--scope project` để cả nhóm dùng chung
3. Mở phiên mới: lần đầu gói tải chương trình `q`. Gõ `/q-core:doctor`.

Máy không ra được GitHub: chép file `q-windows-x64.exe` hoặc `q-linux-x64` của bản phát hành vào một thư mục rồi chạy `sh "<thư mục gói>/boot/q-boot.sh" --from <thư mục đó>`; SHA-256 vẫn được kiểm. Phiên cloud của Claude Code: môi trường phải cho ra `github.com` và `release-assets.githubusercontent.com`; phiên cloud không tự thêm marketplace ghi trong cài đặt của dự án, `/q-core:setup` nêu cách giữ gói cho các phiên sau.

### ✅ Kiểm đã chạy

Ngày 22/12/2026, trên Linux x64, chương trình `q` dựng từ mã nguồn:

- `q core status` → `router: q-core enabled; selftest OK 3 ms (register ok, line ok, once ok, turn ok)`.
- `q doctor` → `doctor: OK`, kể cả hàng `program` (SHA-256) và `router`.
- Mở phiên, gửi prompt "dịch mail này sang tiếng Nhật" vào `q hook --plugin q-core` → một dòng nêu `/q-write:translate`.
- Trên máy Windows và Linux của GitHub: chương trình khởi động, cài mới, nâng từ 3.1.0 và quay lại, với chương trình đã dựng.
- Claude Code 2.1.355, marketplace là thư mục: cài `q-write` thì `q-core` được cài kèm; gỡ riêng `q-core` thì `q-write` báo `failed to load`.
- [ ] Chưa thử: tải thật từ trang Release, và Claude Code trên một máy Windows của người dùng.
- [ ] Việc bạn tự kiểm: mở phiên mới, gõ `/q-core:status`; thấy `router: q-core enabled`.

### Gỡ

Gỡ các gói khác trước, rồi `claude plugin uninstall q-core@qkit` (thêm đúng `--scope` lúc cài). Gỡ gói cuối với `--prune` thì `q-core` được cài kèm cũng đi theo. Gói còn lại mà thiếu `q-core` thì Claude Code không nạp. Còn lại trong `<claude home>`: `qkit/state/` và `qkit.auto.json`, xóa tay được.

## ⚙️ Cấu hình

| Nơi | Việc |
|---|---|
| `~/.claude/qkit.auto.json`, `<dự án>/.claude/qkit.auto.json` | Bật / tắt từng mục; tắt ở một phạm vi là tắt. Lệnh: `q auto off <mục>`, `q auto on all`, thêm `--scope project` cho phạm vi dự án |
| `<dự án>/.qkit.json` | `"plugin_hint": {"enabled": false}`: thôi gợi ý bật gói (mục 10). `"auto_enable": true`: router tự bật gói hợp dự án trong `.claude/settings.local.json` |
| `AI_SKILLS_STATE_DIR` | Đổi thư mục trạng thái |
| `QKIT_BIN_SOURCE` | Nơi tải `q` khác mặc định: địa chỉ hoặc thư mục; SHA-256 vẫn được kiểm |
| `QKIT_BOOT=off` | Không tải gì lúc mở phiên |

Từ 3.1.0 tên trạng thái là `qkit.auto.json`, `qkit/state/`. Tên cũ (`ai-skills.auto.json`, `ai-skills/state/`) vẫn được đọc khi chưa có file mới.

## 📏 Chi phí ngữ cảnh

| Lớp | Số đo | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 0 ký tự (cả 4 skill chỉ gõ tay) | `q lab skill-lint plugins/q-core` |
| Khi gõ lệnh (`SKILL.md`) | `help` 1833 · `status` 1945 · `setup` 3476 · `doctor` 3639 byte | `wc -c plugins/q-core/skills/*/SKILL.md` |
| Hook | tối đa một dòng (≤ 200 ký tự) mỗi lượt | `q auto status` |

## 🔒 An toàn

- Chỉ `boot/` và lệnh `q setup fetch` (khi bạn gõ) dùng mạng, và chỉ để tải chương trình `q` từ bản phát hành; file sai SHA-256 không bao giờ được chạy. Router không gọi mạng, không gọi model, không lưu prompt.
- Router không chặn công cụ (trừ `flow-clearguard`); lỗi, quá 2 giây hay thiếu `q`: thoát 0, im lặng.
- `setup` in kế hoạch; mọi lệnh cài, gỡ chỉ chạy khi bạn đồng ý từng bước.

## ⚠️ Giới hạn đã biết

- Chưa tải được chương trình `q` thì không có dòng nhắc; skill vẫn chạy và nói rõ kiểm nào chưa chạy. Cài kiểu thư mục thì có bản `q` riêng trong dự án.
- 4.0 chỉ chạy trên Windows x64 và Linux x64. Máy khác ở lại 3.1.0: [UPGRADING.md](../../UPGRADING.md).
- Tác vụ hẹn giờ có nội dung là chữ thường thì router không phân biệt được với lời bạn gõ.
- `help` chỉ thấy gói nằm cạnh q-core (cùng marketplace). Số đo thời gian là của một máy thử.

## Chi tiết thêm

Lịch sử: [CHANGELOG.md](CHANGELOG.md). Giấy phép Apache-2.0 (file `LICENSE` ở gốc repo).
