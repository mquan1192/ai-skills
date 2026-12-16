Tiếng Việt · [English](auto.en.md)

# Tự động nhắc skill và hook

Một trang của [README](../../README.md) Q Kit.

Từ 2.3, khi việc bạn làm khớp một skill, Claude nhận một dòng nhắc nêu đúng `/<gói>:<skill>`: hỏi về dự án thì `/q-kb:search`, test lỗi thì `/q-code:debug`, vừa ghi file văn bản thì `/q-write:edit`, và vài việc khác (9 mục). Mỗi lượt tối đa một dòng; không khớp thì im lặng. Mặc định bật cả 9 mục; muốn xem hoặc tắt, nói "trạng thái tự động" trong chat.

## Hook chạy khi nào

Bảy gói đăng ký hook: `q-core`, `q-kb`, `q-flow`, `q-write`, `q-design`, `q-review`, `q-code`; bốn gói tùy chọn không có hook. Từ 3.0.0 `q-core` xử lý các sự kiện nhắc (UserPromptSubmit, PostToolUse, PostToolUseFailure); sáu gói còn lại chỉ ghi dấu có mặt lúc mở phiên. Hình dưới cho thấy hook nào chạy ở thời điểm nào trong một phiên.

<!-- diagram made by diagram.py from h5-hooks.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Hook chạy khi nào"
---
flowchart LR
    s1["Mở phiên, clear, compact<br/>• SessionStart<br/>• kb_session.py<br/>• auto.py"]
    s2["Bạn gửi một prompt<br/>• UserPromptSubmit<br/>• auto.py"]
    s3["Claude sắp gọi công cụ<br/>• PreToolUse<br/>• flow_clearguard.py<br/>• (chỉ công cụ clear)"]
    s4["Công cụ chạy xong<br/>• PostToolUse<br/>• auto.py<br/>• (Write, Edit, Bash, PowerShell)"]
    s5["Lệnh Bash bị lỗi<br/>• PostToolUseFailure<br/>• auto.py<br/>• (Bash)"]
    s1 --> s2
    s2 --> s3
    s3 --> s4
    s4 --> s5
    s5 -.-> s2
```

| Hook | Gói | Sự kiện | Làm gì | Im lặng khi |
|---|---|---|---|---|
| `kb_session.py` | `q-kb` | SessionStart (startup, clear, compact) | Một dòng trạng thái KB: chỉ mục cũ hoặc chưa có, nguồn mới chưa nạp, yêu cầu đang mở | Không có gì cần làm; dự án không có `.qkb/` |
| `auto.py` (qua `run-hook.sh`) | 7 gói có hook | SessionStart | `q-core`: chỉ in khi có mục tự động bị tắt. Sáu gói còn lại (`--register`): ghi dấu "gói này có mặt", không in gì | Mọi mục đang bật |
| `auto.py` | `q-core` | UserPromptSubmit | Chọn một dòng nhắc nêu đúng `/<gói>:<skill>` cho việc trong prompt (mục 1, 3, 4, 5, 9 của mục "Tự động"); không gọi model, không lưu prompt | Prompt trống hoặc bắt đầu bằng `/`; không mục nào khớp; mục đó đã nhắc trong lượt này |
| `auto.py` | `q-core` | PostToolUse | Nhắc sau khi ghi file văn bản (mục 6), sửa code (mục 7), giải nén vào thư mục nguồn (mục 8), ghi file BD / DD (mục 5) | Như trên |
| `auto.py` | `q-core` | PostToolUseFailure (Bash) | Lệnh test / build vừa lỗi thì nhắc `/q-code:debug` (mục 2) | Lệnh không phải test / build |
| `flow_clearguard.py` | `q-flow` | PreToolUse (công cụ clear của app desktop) | Hook chặn duy nhất của bộ: chặn khi một phiên định xóa phiên khác, chỉ cho phiên tự xóa chính nó. File cấu hình có mà đọc không được thì coi như bật | Chưa bật trong `.workflow/workflow.config.json` (mặc định tắt) |

Ba hook của 2.2 là `kb_route.py`, `flow_context.py` và `style_remind.py`. Từ 2.3 `auto.py` làm việc của chúng và `hooks.json` không còn đăng ký chúng; file vẫn nằm trong gói. Nếu `.claude/settings.json` của dự án vẫn gọi một trong ba, doctor báo ở dòng `dup` D6.

## Tự động

Từ 2.3, việc nhắc dùng đúng skill do một script chung làm: `lib/aiskills/auto.py` trong mỗi gói. Khi việc bạn đang làm khớp một mục, Claude nhận **một dòng** nêu đúng `/<gói>:<skill>` và kết bằng "luật dự án đứng trên". Hook không chặn công cụ, không gọi mạng, không gọi model, không in và không lưu nội dung prompt.

Từ 3.0.0 chỉ `q-core` đăng ký lệnh cho các sự kiện nhắc: mỗi sự kiện có một tiến trình, tiến trình đó xét mọi mục của các gói đang có mặt và in tối đa một dòng. Sáu gói còn lại chỉ ghi dấu có mặt lúc mở phiên. Hai mục cùng khớp một lượt thì in mục có số nhỏ hơn.

| # | Khóa | Khớp khi | Nhắc dùng | Sự kiện | Cần có |
|---|---|---|---|---|---|
| 1 | `kb-first` | Prompt hỏi về dự án (từ khóa, mã việc trong `kb.config.json`) | `/q-kb:search` | UserPromptSubmit | `kb.config.json` |
| 2 | `debug` | Lệnh test / build vừa thoát với mã khác 0 | `/q-code:debug` | PostToolUseFailure (Bash) | gói `code` |
| 3 | `writing-prompt` | Prompt có "dịch", "翻訳", "translate", "viết báo cáo"…; tóm tắt, biên bản thì nhắc `digest` | `/q-write:edit`, `/q-write:digest` | UserPromptSubmit | gói `writing-style` |
| 4 | `figure` | Prompt có "biểu đồ", "sơ đồ", "chart", "flowchart" | `/q-design:chart`, `/q-design:diagram` | UserPromptSubmit | gói `design` |
| 5 | `review` | Vừa ghi file BD / DD; hoặc prompt có ý gửi ra ngoài (gửi khách, nộp, submit…) | `/q-review:design`, `/q-review:code` | PostToolUse, UserPromptSubmit | gói `review` |
| 6 | `writing-file` | Vừa ghi file `.md`, `.docx`, `.pptx`, `.xlsx`, `.html` (kể cả lệnh shell có đường dẫn đuôi đó) | cổng tự soát của `/q-write:edit`; nhắc lại một lần ở lượt kế | PostToolUse | gói `writing-style` |
| 7 | `code-check` | Vừa sửa file code | checklist `/q-code:change`; nhắc lại một lần ở lượt kế | PostToolUse | gói `code` |
| 8 | `kb-fresh` | Vừa giải nén zip vào thư mục nguồn | `/q-kb:update` | PostToolUse (Bash) | `kb.config.json` |
| 9 | `context` | Ngữ cảnh vượt ngưỡng nhắc hoặc ngưỡng mạnh của `flow` (mặc định 200.000 và 500.000 token) | `/compact`, `/clear` | UserPromptSubmit | gói `flow` |

**Mặc định bật cả 9 mục.** Không có file bật / tắt, thiếu khóa hoặc file hỏng thì mục đó coi như bật; doctor (nhóm `auto`) báo file hỏng.

**Luật im lặng.** Hook thoát 0 và không in gì khi:

1. `enabled` là `false` hoặc mục khớp đang tắt;
2. phiên là sub-agent;
3. thiếu thứ ở cột "Cần có";
4. không mục nào khớp;
5. mục đó đã nhắc trong lượt này;
6. có lỗi bất kỳ, hoặc chạy quá 2 giây.

Ngoại lệ: câu bạn hỏi về chính phần tự động ("trạng thái tự động", "tắt tự động"…) luôn được trả lời, kể cả khi `enabled` là `false`.

**Xem, bật, tắt bằng chat.** Nói "trạng thái tự động", hoặc "bật" / "tắt" kèm "tự động" (tiếng Anh: "auto status", "turn off auto"). Hook in một dòng chứa đúng lệnh; Claude chạy lệnh đó và trả lời một, hai câu từ kết quả `--json`. Phạm vi mặc định là `user`; Claude hỏi lại trước khi ghi phạm vi dự án vì đó là file dùng chung. Gõ tay cũng được:

```text
python -I -B <gói>/lib/aiskills/auto.py status [--json]
python -I -B <gói>/lib/aiskills/auto.py on  <khóa | all> [--scope user|project] [--json]
python -I -B <gói>/lib/aiskills/auto.py off <khóa | all> [--scope user|project] [--json]
```

**File bật / tắt** `qkit.auto.json` (tên cũ `ai-skills.auto.json` vẫn đọc khi chưa có file mới), hai phạm vi: người dùng (`~/.claude/qkit.auto.json`, hoặc thư mục `CLAUDE_CONFIG_DIR`) và dự án (`<dự án>/.claude/qkit.auto.json`). Một mục chạy khi không phạm vi nào ghi `false` (tắt ở đâu cũng thắng).

```json
{ "schema": 1, "enabled": true, "session_line": true,
  "items": { "kb-first": true, "debug": true, "writing-prompt": true, "figure": true,
             "review": true, "writing-file": true, "code-check": true, "kb-fresh": true,
             "context": true },
  "chains": { "design": true } }
```

**Dòng đầu phiên.** Ở SessionStart (startup, clear, compact), dòng `[qkit] tự động: n / 9 mục bật (tắt: …) · xem / đổi: nói "trạng thái tự động"` chỉ hiện khi có mục bị tắt; dài tối đa 200 ký tự. Trạng thái KB lúc mở phiên do `kb_session.py` của gói `kb` in, không theo khóa `kb-fresh`.

**Trạng thái chạy** nằm ngoài dự án: `<thư mục Claude>/qkit/state/<mã băm đường dẫn dự án>.json`, giữ 50 phiên gần nhất. File chỉ ghi khóa mục, thời điểm, mã phiên, tên gói có mặt và bộ đếm lượt; không ghi prompt. Đặt biến `AI_SKILLS_STATE_DIR` để đổi thư mục này (dùng khi chạy thử, để không ghi vào thư mục Claude thật).

**Chuỗi thiết kế 10 bước.** Khi prompt có một trong "thiết kế", "設計", "BD", "DD", "spec", "màn hình", "kiến trúc" và `chains.design` đang bật, hook mở một chuỗi cho phiên đó. Dòng nhắc mang tiền tố `[thiết kế k/10]`, chỉ nêu bước kế tiếp chưa xong và thay cho dòng của mục 3 đến 6. Một bước xong khi hook thấy skill tương ứng được gọi hoặc file tương ứng được ghi; bước thiếu điều kiện thì bỏ qua. Chuỗi đóng khi hết phiên, sau `/clear` hoặc sau 10 lượt không có việc thiết kế; compact giữ chuỗi.

<!-- diagram made by diagram.py from h9-design-chain.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Chuỗi thiết kế 10 bước"
---
flowchart TD
    start(["Prompt nói tới thiết kế"])
    s12["Bước 1–2: chuẩn bị<br/>• 1 /q-kb:search · có kb.config.json<br/>• 2 /q-write:edit · trước khi ghi"]
    s36["Bước 3–6: hình, giao diện<br/>• 3 /q-design:diagram<br/>• 4 /q-design:chart · có CSV / Excel<br/>• 5 /q-design:web · có giao diện<br/>• 6 /q-design:print · có in / PDF"]
    s79["Bước 7–9: sau khi ghi, sửa<br/>• 7 /q-review:design light · vừa ghi tài liệu<br/>• 8 /q-write:edit · vừa ghi file<br/>• 9 cập nhật DD · sửa code, có bảng module ↔ DD"]
    s10["Bước 10: soát đầy đủ<br/>• /q-review:design · sắp gửi ra ngoài"]
    done(["Chuỗi đóng"])
    start --> s12
    s12 --> s36
    s36 --> s79
    s79 --> s10
    s10 --> done
```

| Bước | Việc | Điều kiện |
|---|---|---|
| 1 | Tra KB: `/q-kb:search` | có `kb.config.json` |
| 2 | Kiểm mẫu tài liệu của dự án: `/q-write:edit` | trước khi ghi tài liệu |
| 3 | Vẽ hình luồng, tuần tự, trạng thái, khối: `/q-design:diagram` | |
| 4 | Biểu đồ cho số liệu: `/q-design:chart` | có CSV / Excel |
| 5 | Thiết kế, rà giao diện: `/q-design:web` | có giao diện |
| 6 | Bản in / PDF: `/q-design:print` | có giao diện và in / PDF |
| 7 | Soát nhẹ BD / DD vừa ghi: `/q-review:design` (mức `light`) | vừa ghi tài liệu |
| 8 | Tự soát văn phong: `/q-write:edit` | vừa ghi file |
| 9 | Cập nhật DD của module có code vừa sửa | sửa code, có bảng module ↔ DD |
| 10 | Soát đầy đủ: `/q-review:design` | sắp gửi ra ngoài |

**Giới hạn đã biết.**

- Gửi lại đúng prompt cũ trong 10 giây thì không nhắc lại, và bộ đếm lượt không tăng. Một SessionStart lặp lại (cùng phiên, cùng nguồn) trong 10 giây cũng không nhắc lại. Khóa cũ hơn 10 giây thì được chiếm lại; hai tiến trình cùng chiếm một khóa quá hạn có một khe tranh chấp rất nhỏ.
- Mục 2 dùng sự kiện PostToolUseFailure của Claude Code; bản Claude Code không có sự kiện này thì mục 2 không chạy. Chưa rõ bản đầu tiên có sự kiện này; đã thử trên 2.1.337.
- Chỉ bản cài bằng plugin dùng `auto.py`. Bộ cài kiểu thư mục (`plugins/q-kb/setup/install.py`, `plugins/q-flow/setup/install.py`) chưa cài `auto.py` và vẫn đăng ký `kb_route.py`, `flow_context.py` như bản 2.2; cài kiểu thư mục thì chưa có phần Tự động.
- Hook chỉ chạy được khi có `bash` (Git Bash trên Windows) và Python; xem [`install.md`](install.md), mục "Gói portable và hook trên Windows".
- Dòng nhắc chưa được đo lại bằng model sau lần chỉnh cuối. Ca thử nằm ở `plugins/<gói>/evals/`, chạy tay bằng `tools/evals/trigger_eval.py`.
