Tiếng Việt · [English](README.en.md)

# ai-skills: sáu gói skill cho Claude Code, dùng riêng hoặc cùng nhau

Phiên bản 2.3.1 · Giấy phép Apache 2.0 · 6 gói · 18 skill · Kho mã trên GitHub: `mquan1192/ai-skills`

## ⏱️ Tóm tắt 2–3 phút

**ai-skills** là 6 gói skill cho Claude Code. Mỗi gói dạy Claude làm một loại việc theo một quy trình có kiểm: tra tri thức dự án, sửa code theo card, viết và dịch, thiết kế, soát, làm code có kỷ luật. Mỗi gói chạy một mình (chế độ `solo`, mặc định); cài nhiều gói thì chúng tự dùng được nhau, không bắt buộc. Nét đứt trong hình là một liên kết như vậy: gói ở trên giao một bước cho gói ở dưới khi gói đó có mặt, nếu không thì tự làm.

![Sáu gói trong một phiên Claude Code, mỗi gói một màu; nét đứt là liên kết giữa các gói](docs/img/h1-plugins.vi.svg)

### 🧭 Bạn cần gì, dùng gói nào

| Bạn muốn | Gói | Gõ thử |
|---|---|---|
| Hỏi về dự án và nhận câu trả lời có nguồn | 📚 `kb` | `/kb:search cổng mặc định là bao nhiêu?` |
| Sửa code có test, có người xem lại, không cần git | 🔄 `flow` | `/flow:card new sửa-lời-chào` |
| Viết, dịch Việt – Anh – Nhật mà không sai số liệu | ✍️ `writing-style` | `/writing-style:check translate` + "dịch mail này sang tiếng Nhật, gửi đối tác" |
| Vẽ sơ đồ, biểu đồ, làm giao diện, xuất báo cáo PDF | 🎨 `design` | `/design:diagram flow quy trình đăng ký tài khoản, xuất svg` |
| Soát tài liệu thiết kế hoặc một thay đổi code | 🔍 `review` | `/review:design basic.md detail.md` |
| Gỡ một lỗi chưa rõ nguyên nhân | 🛠️ `code` | `/code:debug test_total báo sai tổng khi giỏ hàng trống` |

Không cần nhớ lệnh: khi việc bạn làm khớp một skill, Claude nhận một dòng nhắc nêu đúng lệnh (9 mục, mặc định bật cả 9). Mỗi lượt tối đa một dòng; không khớp thì im lặng. Muốn xem hoặc tắt, nói "trạng thái tự động" trong chat.

### Vì sao đáng thử

| Điểm | Cụ thể |
|---|---|
| Ít tốn ngữ cảnh | Cả 6 gói chỉ luôn nạp 3.949 ký tự mô tả (trần 4.000); phần còn lại chỉ nạp khi dùng |
| Không tải gì, không gọi mạng | Chỉ thư viện chuẩn Python; mỗi gói có danh sách SHA-256 từng file |
| Ba ngôn ngữ | Mô tả skill tiếng Việt và Anh kèm từ khóa Nhật; câu nhắc tiếng Việt, Anh, Nhật |
| Cài và gỡ an toàn | Bộ cài chạy thử trước, sao lưu rồi mới ghi; `doctor` kiểm bản cài chỉ bằng đọc |

Chưa có: chỉ chạy trên Claude Code; không có skill tạo file docx / pdf / pptx / xlsx. So sánh với ba bộ skill công khai: [`docs/guide/compare.md`](docs/guide/compare.md).

## 🧭 Một lượt làm việc

<!-- diagram made by diagram.py from h6-turn.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Một lượt làm việc"
---
sequenceDiagram
    participant you as Bạn
    participant cc as Claude Code
    participant hook as Hook auto.py
    participant skill as Skill (SKILL.md)
    participant script as Script Python
    you->>cc: gõ prompt
    cc->>hook: UserPromptSubmit
    Note over hook: không khớp mục nào: im lặng
    hook-->>cc: tối đa 1 dòng nhắc /gói:skill
    cc->>skill: nạp thân SKILL.md
    cc->>script: chạy script của skill
    script-->>cc: kết quả, mã thoát
    cc-->>you: trả lời, kèm kết quả kiểm
```

1. Bạn gửi prompt. Hook `auto.py` xét 9 mục của các gói đang có mặt và đưa Claude tối đa một dòng nêu `/<gói>:<skill>`; hook không gọi model, không lưu prompt.
2. Claude gọi skill: tự chọn theo mô tả, hoặc bạn gõ lệnh. Lúc này thân `SKILL.md` mới được nạp; `references/` chỉ nạp khi bước đó cần.
3. Skill chạy script cho phần máy kiểm được, ví dụ `fact_check.py` so số, ngày, mã giữa bản gốc và bản dịch.
4. Claude trả lời kèm kết quả kiểm. Sau khi công cụ chạy, hook có thể nhắc bước kế: vừa ghi file văn bản thì cổng tự soát, vừa sửa code thì checklist `/code:change`, lệnh test lỗi thì `/code:debug`.

## 📦 Cài và kiểm

1. Giải nén `ai-skills-v2.3.1.zip` vào một thư mục cố định, rồi trong Claude Code gõ: `/plugin marketplace add <thư mục đó>` (từ GitHub: `/plugin marketplace add mquan1192/ai-skills`)
2. Cài gói cần dùng, ví dụ: `/plugin install writing-style@ai-skills`

Máy không dùng được plugin thì cài kiểu chép thư mục, theo hình dưới; máy Windows x64 không có Python dùng `ai-skills-v2.3.1-portable.zip`. Từng bước: [`docs/guide/install.md`](docs/guide/install.md). Đang dùng bản cũ (tên skill đổi ở 2.3): [`UPGRADING.md`](UPGRADING.md).

<!-- diagram made by diagram.py from h2-install.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Chọn cách cài"
---
flowchart TD
    q1{"Dùng được plugin?"}
    mk["/plugin marketplace add"]
    inst["/plugin install #lt;gói#gt;@ai-skills"]
    q2{"Máy có Python?"}
    setup["setup/install.py<br/>• chạy thử<br/>• rồi --apply"]
    port["install-all.cmd (gói portable)<br/>• chạy thử<br/>• rồi --apply"]
    check(["Mở phiên mới: gõ / tìm skill"])
    q1 -->|"có"| mk
    mk --> inst
    q1 -->|"không"| q2
    q2 -->|"có"| setup
    q2 -->|"không"| port
    inst --> check
    setup --> check
    port --> check
```

Cần gì để chạy:

| Thành phần | Cần |
|---|---|
| Python | 3.8 trở lên cho hook, bộ cài và script của `flow`, `writing-style`, `design`, `review`, `code`; `kb` cần 3.10 trở lên có SQLite FTS5. Máy Windows x64 không có Python: dùng gói portable |
| bash (cho hook) | macOS, Linux: có sẵn. Windows: cần Git for Windows (Git Bash) |
| PowerShell | Không cần (từ 2.1) |
| Quyền admin, mạng | Không cần |

### ✅ Kiểm đã chạy

- [ ] Mở phiên mới, gõ `/` và thấy tên skill của gói (ví dụ `writing-style:check`).
- [ ] Làm mục "Kiểm đã chạy" trong README của gói: mục đó ghi kết quả bạn sẽ thấy.
- [ ] Hook im lặng mà không rõ vì sao: chạy `python -I -B <gói>/lib/aiskills/doctor.py --root .`; dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.

## 🧩 Sáu gói

Ký hiệu: ⚡ skill tự chạy khi việc khớp · ⌨️ chỉ chạy khi bạn gõ lệnh · "Tự nhắc khi": mục của hook `auto.py`.

**📚 `kb`: tri thức dự án** · [README gói](plugins/kb/README.md)
- Làm gì: trả lời câu hỏi về dự án từ kho tri thức (KB), luôn ghi nguồn; giữ KB khớp với tài liệu gốc
- Skill: ⚡ `search`, `index` · ⌨️ `update`, `request`
- Tự nhắc khi: prompt hỏi về dự án; vừa giải nén zip vào thư mục nguồn (cần `kb.config.json`)
- Ghi vào: `.qkb/` của dự án
- Cài: plugin hoặc `setup/install.py`; Python 3.10 có SQLite FTS5

**🔄 `flow`: quy trình card** · [README gói](plugins/flow/README.md)
- Làm gì: chia việc thành card có phạm vi, kiểm tự động, review và phát hành có kiểm soát
- Skill: ⚡ `card` · ⌨️ `team`, `lead`
- Tự nhắc khi: ngữ cảnh vượt ngưỡng (mặc định 200.000 và 500.000 token)
- Ghi vào: `.workflow/` của dự án
- Cài: plugin hoặc `setup/install.py`

**✍️ `writing-style`: văn phong và dịch** · [README gói](plugins/writing-style/README.md)
- Làm gì: viết và dịch tiếng Việt, Anh, Nhật theo một văn phong rõ, gọn; tóm tắt, so sánh tài liệu, lập biên bản họp
- Skill: ⚡ `check`, `digest`
- Tự nhắc khi: prompt nói tới dịch, viết báo cáo, tóm tắt; vừa ghi file văn bản (`.md`, `.docx`…)
- Ghi vào: không ghi gì vào dự án ngoài file bạn nhờ
- Cài: plugin, hoặc chép thư mục skill

**🎨 `design`: thiết kế** · [README gói](plugins/design/README.md)
- Làm gì: giao diện web, báo cáo in và PDF, biểu đồ từ CSV / Excel, sơ đồ ra SVG, draw.io, Mermaid
- Skill: ⚡ `web`, `report`, `chart`, `diagram`
- Tự nhắc khi: prompt nói tới biểu đồ, sơ đồ; chuỗi thiết kế 10 bước
- Ghi vào: `.design/` của dự án
- Cài: plugin hoặc `setup/install.py`

**🔍 `review`: soát chỉ đọc** · [README gói](plugins/review/README.md)
- Làm gì: soát tài liệu thiết kế, soát một thay đổi code theo quy tắc dự án và yêu cầu card / ticket; lỗi có mức độ và cách sửa
- Skill: ⚡ `design`, `code`
- Tự nhắc khi: vừa ghi file BD / DD; prompt có ý gửi ra ngoài
- Ghi vào: một file báo cáo; không sửa tài liệu hay code đang soát
- Cài: chỉ bằng plugin

**🛠️ `code`: kỷ luật khi làm code** · [README gói](plugins/code/README.md)
- Làm gì: gỡ lỗi có bằng chứng, thay đổi nhỏ có kiểm, script cho việc lặp lại
- Skill: ⚡ `debug`, `change` · ⌨️ `script`
- Tự nhắc khi: lệnh test / build vừa lỗi; vừa sửa file code
- Ghi vào: chỉ code và script bạn nhờ (`script` chỉ ghi khi có `--apply`)
- Cài: chỉ bằng plugin

## 🔬 Bên trong

Phiên chỉ luôn nạp phần mô tả ngắn của skill; phần còn lại nạp khi cần, nên cài cả 6 gói vẫn tốn ít ngữ cảnh.

![Nạp dần ba tầng: mô tả skill luôn nạp (3.949 / 4.000 ký tự), thân SKILL.md khi gọi skill, references/ khi bước đó cần](docs/img/h7-layers.vi.svg)

| Thành phần | Làm gì | Chi tiết |
|---|---|---|
| 🪝 Hook | Một dòng nhắc mỗi lượt, hoặc chặn một việc nguy hiểm; luôn thoát 0, không làm phiên dừng | [`auto.md`](docs/guide/auto.md) |
| 📜 Script | Chỉ thư viện chuẩn Python, không gọi mạng; kiểm phần máy kiểm được | [`internals.md`](docs/guide/internals.md) |
| 📦 Bộ cài | Chạy thử trước; sao lưu rồi mới ghi; lỗi giữa chừng thì tự hoàn tác | [`install.md`](docs/guide/install.md) |
| 🩺 doctor | Kiểm chỉ đọc: Python, hook, bản cài, cài trùng, tên skill cũ | [`install.md`](docs/guide/install.md) |
| ✅ Kiểm | `tools/check.py` chạy mọi bước kiểm của repo trước khi commit | [`CONTRIBUTING.md`](CONTRIBUTING.md) |

## ⚠️ Giới hạn đã biết

- Hook cần `bash` (Git Bash trên Windows) và Python; thiếu thì skill và lệnh vẫn dùng được, chỉ mất câu nhắc tự động.
- Chỉ bản cài bằng plugin có phần Tự động; bộ cài kiểu thư mục vẫn đăng ký hook nhắc của 2.2.
- `code` và `review` chỉ cài bằng plugin; `writing-style` chưa có bộ cài kiểu thư mục.
- Mục nhắc `debug` cần sự kiện PostToolUseFailure của Claude Code; đã thử trên 2.1.337.
- Dòng nhắc chưa được đo lại bằng model sau lần chỉnh cuối.

## Đọc tiếp

| Bạn cần | Trang |
|---|---|
| 9 mục tự động, luật im lặng, bật / tắt; hook chạy khi nào | [`docs/guide/auto.md`](docs/guide/auto.md) |
| Bộ cài, doctor, gói portable, hook trên Windows | [`docs/guide/install.md`](docs/guide/install.md) |
| Nâng cấp từ bản cũ, tên skill đổi ở 2.3 | [`UPGRADING.md`](UPGRADING.md) |
| Công nghệ bên trong, chi phí ngữ cảnh, cấu hình dùng chung | [`docs/guide/internals.md`](docs/guide/internals.md) |
| So sánh với ba bộ skill công khai | [`docs/guide/compare.md`](docs/guide/compare.md) |
| Cấu trúc repo, kiểm trước khi commit, đóng góp | [`CONTRIBUTING.md`](CONTRIBUTING.md) |
| Thay đổi theo phiên bản; quy tắc cho người bảo trì | [`CHANGELOG.md`](CHANGELOG.md), [`CLAUDE.md`](CLAUDE.md) |

### Giấy phép

Apache License 2.0, toàn văn ở file `LICENSE`.

Copyright 2026 ai-skills contributors
