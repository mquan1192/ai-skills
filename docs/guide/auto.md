Tiếng Việt · [English](auto.en.md)

# Tự động nhắc skill và hook

Một trang của [README](../../README.md) Q Kit.

Khi việc bạn làm khớp một skill, Claude nhận một dòng nhắc nêu đúng `/<gói>:<skill>`: xin sơ đồ thì `/q-design:diagram`, test lỗi thì `/q-code:debug`, vừa ghi file văn bản thì `/q-write:edit`, và vài việc khác (12 mục). Mỗi lượt tối đa một dòng; không khớp thì im lặng. Mặc định bật 10 mục, tắt `kb-first` và `review`; muốn xem hoặc đổi, nói "trạng thái tự động" trong chat.

## Hook chạy khi nào

Chỉ `q-core` đăng ký hook. Các gói khác không chạy gì: router trong `q-core` đọc xem gói nào đang bật và nhắc thay cho tất cả. Hook gọi chương trình `q` mà `q-core` đã cài. Hình dưới cho thấy hook nào chạy ở thời điểm nào trong một phiên.

<!-- diagram made by q design diagram from h5-hooks.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Hook chạy khi nào"
---
flowchart TD
    s1["Mở phiên, clear, compact, fork<br/>• SessionStart<br/>• q-boot: thiếu hoặc cũ chương trình<br/>• router: trạng thái KB, mục đang tắt"]
    s2["Bạn gửi một prompt<br/>• UserPromptSubmit<br/>• router: một dòng nhắc"]
    s3["Claude sắp gọi công cụ<br/>• PreToolUse<br/>• q hook flow-clearguard<br/>• (chỉ công cụ clear)"]
    s4["Công cụ chạy xong<br/>• PostToolUse<br/>• router: một dòng nhắc<br/>• (Skill, Read, ghi file, shell)"]
    s5["Lệnh shell bị lỗi<br/>• PostToolUseFailure<br/>• router: một dòng nhắc<br/>• (Bash, PowerShell)"]
    s6["Một sub-agent chạy xong<br/>• SubagentStop<br/>• q hook flow-agentlog<br/>• (không in gì)"]
    s1 --> s2
    s2 --> s3
    s3 --> s4
    s4 --> s5
    s5 --> s6
    s6 -.-> s2
```

| Hook | Sự kiện | Làm gì | Im lặng khi |
|---|---|---|---|
| Bộ dựng `q-boot` | SessionStart (mọi cách mở phiên) | Cài chương trình khi thiếu hoặc cũ: tải một lần, kiểm SHA-256 | Đã có chương trình |
| Router `q hook` | SessionStart (startup, clear, compact, fork) | Một dòng trạng thái KB (bạn cũng thấy): chỉ mục chưa có hoặc cũ, nguồn mới, yêu cầu đang mở; một dòng khi có mục tự động bị tắt | Không có gì cần làm và mọi mục đang bật |
| Router `q hook` | UserPromptSubmit | Chọn một dòng nhắc cho việc trong prompt; không gọi model, không lưu prompt | Prompt trống hoặc bắt đầu bằng `/`; không phải bạn gõ (báo cáo của agent, tin từ phiên khác, thông báo hệ thống); không mục nào khớp; mục đó đã nhắc trong lượt này |
| Router `q hook` | PostToolUse (chỉ `Skill`, `Read`, `Bash`, `PowerShell`, `Write`, `Edit`, `NotebookEdit`) | Nhắc sau khi ghi tài liệu, sửa code hoặc giải nén; ghi bước đã làm của chuỗi thiết kế | Như trên |
| Router `q hook` | PostToolUseFailure (`Bash`, `PowerShell`) | Lệnh test / build vừa lỗi: nêu `/q-code:debug` | Lệnh không phải test / build |
| `q hook flow-clearguard` | PreToolUse (công cụ clear của app desktop) | Hook chặn duy nhất của bộ: chặn khi một phiên định xóa phiên khác, chỉ cho phiên tự xóa chính nó. File cấu hình có mà đọc không được thì coi như bật | Chưa bật trong `.workflow/workflow.config.json` (mặc định tắt) |
| `q hook flow-agentlog` | SubagentStop | Ghi một dòng vào nhật ký agent của `q-flow` | Luôn im lặng: không in gì |

Chưa có chương trình thì mọi hook kết thúc im lặng với mã 0. Trên Windows, hook chạy bằng Git Bash, không có Git Bash thì bằng PowerShell. Lệnh bên trong skill vẫn cần Git Bash.

Nếu `.claude/settings.json` của dự án còn gọi hook nhắc của bản cài thư mục cũ, doctor báo ở dòng `dup` D6 ([`install.md`](install.md)).

## Tự động

Router nhắc Claude dùng đúng skill. Khi việc bạn đang làm khớp một mục, Claude nhận **một dòng** nêu một sự việc và tên đúng `/<gói>:<skill>`, ví dụ:

```text
[qkit] Câu này có vẻ hỏi về dự án. /q-kb:search trả lời từ KB của dự án, kèm nguồn. Quy tắc dự án được ưu tiên.
```

Router không chặn công cụ, không gọi mạng, không gọi model, không in và không lưu nội dung prompt.

Router biết gói nào có mặt nhờ `enabledPlugins` trong settings của người dùng, của dự án và `settings.local.json` (nơi gần nhất quyết định: `false` ở dự án thắng `true` ở người dùng), nhờ các plugin của tài khoản claude.ai, và nhờ bản ghi cài kiểu thư mục (`install-record.json` trong `.qkb`, `.workflow`, `.design`, `.writing-style`). Hai mục cùng khớp một lượt thì in mục có số nhỏ hơn. Mục 12 đưa vào cả một skill, bên cạnh dòng nhắc.

| # | Khóa | Khớp khi | Nhắc dùng | Sự kiện | Cần có |
|---|---|---|---|---|---|
| 1 | `kb-first` (mặc định tắt) | Prompt hỏi về dự án (từ khóa, mã việc trong `kb.config.json`) | `/q-kb:search` | UserPromptSubmit | `kb.config.json` |
| 2 | `debug` | Lệnh test / build vừa thoát với mã khác 0 | `/q-code:debug` | PostToolUseFailure (`Bash`, `PowerShell`) | gói `q-code` |
| 3 | `writing-prompt` | Prompt có "dịch", "翻訳", "translate", "viết báo cáo", "soạn email"… | skill hợp việc của `q-write`, `deck`, `print` của `q-design`; im lặng khi câu nói về code hoặc việc soát, trừ khi nhờ thẳng ("viết mail về bug") | UserPromptSubmit | gói `q-write` |
| 4 | `figure` | Prompt có "biểu đồ", "sơ đồ", "chart", "flowchart" | `/q-design:chart`, `/q-design:diagram` | UserPromptSubmit | gói `q-design` |
| 5 | `review` (mặc định tắt) | Vừa ghi file BD / DD; hoặc prompt có ý gửi ra ngoài (gửi khách, nộp, submit…) | `/q-review:design`, `/q-review:code`, `/q-review:doc` | PostToolUse, UserPromptSubmit | gói `q-review` |
| 6 | `writing-file` | Vừa ghi file `.md`, `.docx`, `.pptx`, `.xlsx` (kể cả lệnh shell có đường dẫn đuôi đó) | `/q-write:edit`; mỗi lần ghi nhắc một lần | PostToolUse | gói `q-write` |
| 7 | `code-check` | Vừa sửa file code | danh sách kiểm của `/q-code:change`; mỗi lần sửa nhắc một lần | PostToolUse | gói `q-code` |
| 8 | `kb-fresh` | Vừa giải nén zip vào thư mục nguồn | `q kb status`; bạn có thể gõ `/q-kb:update` | PostToolUse (Bash) | `kb.config.json` |
| 9 | `context` | Ngữ cảnh vượt ngưỡng nhắc hoặc ngưỡng mạnh của `flow` (mặc định 200.000 và 500.000 token) | `/compact`, `/clear` | UserPromptSubmit | gói `q-flow` |
| 10 | `plugin-hint` | Dự án có file của một ngôn ngữ hoặc framework mà gói dành cho nó đang tắt | cách bật `q-lang` hoặc `q-stack`; mỗi phiên, mỗi gói một lần | UserPromptSubmit | gói đó đang tắt |
| 11 | `lang-rules` | Dự án có code Rust | `q code rules rust`, `/q-code:rust`; mỗi phiên một lần | SessionStart, PostToolUse | gói `q-code` |
| 12 | `skill-hint` | File hợp skill `q-lang`, `q-stack`, `/q-code:go`, `/q-code:cpp` được nêu trong prompt hoặc lệnh shell, được đọc hoặc sửa | cả nội dung skill đó, xem bên dưới | UserPromptSubmit, PostToolUse | gói có skill đó |

**Mặc định bật 10 mục.** `kb-first` và `review` hay nhắc nhầm khi đo nên chờ bạn bật: `q auto on kb-first`. Không có file bật / tắt, thiếu khóa hoặc file hỏng thì mục giữ mặc định; doctor (nhóm `auto`) báo file hỏng.

**Mục 12 đưa vào cả skill.** Gặp file đầu tiên của một loại, router đưa cho Claude nguyên nội dung skill (khoảng 1.500 đến 2.000 token). Mỗi sự kiện một skill, file nêu trước vào trước, framework trước ngôn ngữ (Django: `q-stack:backend`, rồi `q-lang:python`), tối đa năm skill mỗi ngữ cảnh, mỗi skill một lần. File slide, trang in của `/q-design:deck`, `/q-design:print` không kéo theo `q-lang:html`. `/clear`, compact thì đếm lại; sub-agent đếm riêng. Có skill được đưa vào theo câu bạn viết: `q-review:challenge` vào khi bạn viết "phản biện giúp", "phản biện kế hoạch". Skill bạn đã tự gõ thì không đưa lại.

**Không nhắc lặp.** Mỗi lần ghi hoặc sửa chỉ nhắc một lần; ghi file khác ở lượt sau thì nhắc lại cho file đó.

**Mục 10 trong một dự án.** Trong `.qkit.json`, `"plugin_hint": {"enabled": false}` tắt câu gợi ý cho mọi người trong dự án. `"auto_enable": true` trong cùng file thì router tự bật gói đó: lúc mở phiên nó ghi vào `.claude/settings.local.json`, gói có hiệu lực từ phiên sau.

**Cấu hình văn phong của dự án.** Router đọc `.writing-style/style.config.json` của dự án cho mục 3 và 6. File thiếu, hỏng hoặc khóa sai kiểu thì không đổi gì. Tắt một mục trong `qkit.auto.json` thì file này không bật lại được.

| Khóa | Tác dụng |
|---|---|
| `enabled: false` | Tắt mục 3 và 6; các mục khác vẫn chạy |
| `skill_name` | Tên skill thay `/q-write:edit` ở mục 6 và ở nhóm "viết" của mục 3. Nhóm dịch, mail, thuật ngữ, tóm tắt giữ skill của mình. Tên cũ (`writing-style`, `q-writing-style`, `q-doc-edit`) và tên sai dạng bị bỏ qua |
| `prompt_reminder.enabled`, `prompt_reminder.keywords` | Bật / tắt nhắc theo prompt; từ khóa được cộng thêm vào nhóm "viết", từ khóa có sẵn vẫn giữ, khớp nguyên từ |
| `file_reminder.enabled`, `file_reminder.extensions` | Bật / tắt nhắc khi ghi file; danh sách đuôi thay danh sách mặc định, danh sách rỗng thì không nhắc |
| `file_reminder.output_dirs` | Chỉ nhắc khi một thư mục trong danh sách nằm trên đường dẫn file; không có khóa thì nhắc ở mọi thư mục |

Router không đọc `repeat`, `language`, `glossary`, `voice_*`, `project_rules`: mỗi lượt vẫn tối đa một dòng, ngôn ngữ lấy từ `.qkit.json`.

**Luật im lặng.** Hook thoát 0 và không in gì khi:

1. `enabled` là `false` hoặc mục khớp đang tắt;
2. phiên là sub-agent (riêng mục 12 vẫn chạy);
3. thiếu thứ ở cột "Cần có";
4. không mục nào khớp;
5. mục đó đã nhắc trong lượt này;
6. có lỗi bất kỳ, hoặc chạy quá 2 giây.

Ngoại lệ: câu bạn hỏi về chính phần tự động ("trạng thái tự động", "tắt tự động"…) luôn được trả lời, kể cả khi `enabled` là `false`.

**Xem, bật, tắt.** Nói "trạng thái tự động" trong chat (tiếng Anh: "auto status"). Router nêu lệnh `q auto status --json`, chỉ đọc, và lệnh `/q-core:status` mà bạn gõ để xem cách đổi. Hook không bao giờ tự đổi các mục. Các lệnh:

```text
q auto status [--json]
q auto on  <khóa | all> [--scope user|project] [--json]
q auto off <khóa | all> [--scope user|project] [--json]
```

`q auto on all` bật mọi mục, cả hai mục mặc định tắt.

Phạm vi mặc định là `user`. Phạm vi `project` ghi vào file mà cả dự án dùng chung.

**File bật / tắt** `qkit.auto.json` (tên cũ `ai-skills.auto.json` vẫn đọc khi chưa có file mới), hai phạm vi: người dùng (`~/.claude/qkit.auto.json`, hoặc thư mục `CLAUDE_CONFIG_DIR`) và dự án (`<dự án>/.claude/qkit.auto.json`). Một mục chạy khi không phạm vi nào ghi `false` (tắt ở đâu cũng thắng).

```json
{ "schema": 1, "enabled": true, "session_line": true,
  "items": { "kb-first": true, "debug": true, "writing-prompt": true, "figure": true,
             "review": true, "writing-file": true, "code-check": true, "kb-fresh": true,
             "context": true, "plugin-hint": true, "lang-rules": true, "skill-hint": true },
  "chains": { "design": true } }
```

**Dòng đầu phiên.** Ở SessionStart (startup, clear, compact, fork), dòng `[qkit] tự động: n / 12 mục bật (tắt: …) · xem / đổi: người dùng hỏi "trạng thái tự động"` chỉ hiện khi có mục bị tắt. Dòng trạng thái KB lúc mở phiên không theo khóa `kb-fresh`.

**Trạng thái chạy** nằm ngoài dự án: `<thư mục Claude>/qkit/state/<mã băm đường dẫn dự án>.json`, giữ 50 phiên gần nhất. File chỉ ghi khóa mục, thời điểm, mã phiên, tên gói có mặt, skill đã đưa cho mỗi ngữ cảnh và bộ đếm lượt; không ghi prompt. Đặt biến `AI_SKILLS_STATE_DIR` để đổi thư mục này (dùng khi chạy thử, để không ghi vào thư mục Claude thật).

**Chuỗi thiết kế 10 bước.** Khi prompt nhờ viết tài liệu thiết kế ("viết DD", "soạn thiết kế chi tiết", "設計書を作成"; không phải soát, dịch hay vẽ hình) và `chains.design` đang bật, hook mở một chuỗi cho phiên đó. Dòng nhắc mang dấu `thiết kế k/10`, chỉ nêu bước kế tiếp chưa xong, thay cho mục 3 đến 6 ở prompt về thiết kế và khi ghi file. Một bước xong khi hook thấy skill tương ứng được gọi hoặc file tương ứng được ghi; bước thiếu điều kiện thì bỏ qua. Chuỗi đóng khi hết phiên, sau `/clear` hoặc sau 10 lượt không có việc thiết kế; compact giữ chuỗi.

<!-- diagram made by q design diagram from h9-design-chain.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Chuỗi thiết kế 10 bước"
---
flowchart TD
    start(["Prompt nói tới thiết kế"])
    s12["Bước 1–2: chuẩn bị<br/>• 1 /q-kb:search · có kb.config.json<br/>• 2 /q-write:edit · trước khi ghi"]
    s36["Bước 3–6: hình, giao diện<br/>• 3 /q-design:diagram<br/>• 4 /q-design:chart · có file CSV<br/>• 5 /q-design:web · có giao diện<br/>• 6 /q-design:print · có in / PDF"]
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
| 4 | Biểu đồ cho số liệu: `/q-design:chart` | có file CSV |
| 5 | Thiết kế, rà giao diện: `/q-design:web` | có giao diện |
| 6 | Bản in / PDF: `/q-design:print` | có giao diện và in / PDF |
| 7 | Soát nhẹ BD / DD vừa ghi: `/q-review:design` (mức `light`) | vừa ghi tài liệu |
| 8 | Tự soát văn phong: `/q-write:edit` | vừa ghi file |
| 9 | Cập nhật DD của module có code vừa sửa | sửa code, có bảng module ↔ DD |
| 10 | Soát đầy đủ: `/q-review:design` | sắp gửi ra ngoài |

**Giới hạn đã biết.**

- Gửi lại đúng prompt cũ trong 10 giây thì không nhắc lại, và bộ đếm lượt không tăng. Một SessionStart lặp lại (cùng phiên, cùng nguồn) trong 10 giây cũng không nhắc lại.
- Mục 2 dùng sự kiện PostToolUseFailure của Claude Code; bản Claude Code không có sự kiện này thì mục 2 không chạy.
- Bản cài kiểu thư mục không có router riêng: nó chỉ ghi dòng trạng thái KB và hook chặn clear. Các câu nhắc khác cần plugin `q-core`.
- PostToolUse chạy cả với `Read` (chuỗi thiết kế, mục 12): mỗi lần một tiến trình.
- Trên macOS và Linux arm64, hook của 4.0 không làm gì: chưa có chương trình cho hai hệ này.
- Mục 3 đến 5 khớp theo từ, không theo nghĩa. Đo trên câu mới (24/12/2026): câu thường ngày, `writing-prompt` đúng 26 / 27 dòng, `figure` 6 / 6; bộ có một nửa là câu gài bẫy, 27 / 36 và 20 / 22; `review` 6 / 9, `kb-first` khoảng một phần tư; nhiều câu hợp skill không có dòng.
- Mục 12: trang trong `references/` của skill nằm ngoài dự án, nên Claude Code có thể hỏi bạn trước khi Claude đọc.
- Mục 12 chạy thật (24/12/2026, 14 việc code, mỗi việc một lượt, Claude Sonnet, chấm mù): đạt 58 / 58 tiêu chí khi bật, 51 / 58 khi tắt; tiêu chí lấy từ chính quy tắc của skill. Chưa đo thời gian chạy hook trên Windows.
