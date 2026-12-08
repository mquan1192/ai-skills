Tiếng Việt · [English](README.en.md)

# flow-team: quy tắc làm việc cho nhiều phiên AI

Gói `flow` · phiên bản 2.1.0 · chỉ người dùng gõ mới gọi (`disable-model-invocation: true`) · chỉ dùng ở chế độ `team`

## 1. Skill làm gì, khi nào dùng

`flow-team` là bộ quy tắc chung cho một nhóm phiên Claude cùng làm một dự án: mỗi phiên giữ một vai trò, mỗi file chỉ
một phiên được ghi, việc nào phiên tự quyết, việc nào trưởng nhóm (LEAD) quyết, việc nào phải hỏi người duyệt; cách
bàn giao, cách báo cáo ngắn, mức QA, ngưỡng ngữ cảnh. Skill không chạy lệnh nào; nó là phần hướng dẫn mà mỗi phiên đọc
khi bắt đầu. Giá trị riêng của dự án (tên phiên, mô hình, thư mục, ngưỡng, ai là người duyệt) lấy từ cấu hình.
Quy tắc của dự án (`CLAUDE.md`, file chính sách) được ưu tiên hơn skill.

**Dùng khi** cấu hình có `mode: team` và nhiều phiên cùng làm. Ví dụ (từ `evals/flow-team.triggers.json`; skill chỉ
gọi tay nên các câu này dùng để kiểm rằng mô hình **không** tự gọi):

- "Mình định chạy bốn phiên AI cùng làm một dự án, chia vai trò và vùng ghi thế nào để không ghi đè lên nhau?"
- "Draft a handoff note from the builder session to the reviewer session with the first-line format and the five-line brief."
- "Khi nào thì cần QA đầy đủ, khi nào chỉ cần QA nhẹ hoặc bỏ qua?"

**Không dùng khi** ở chế độ `solo` (dùng `/flow-card`), khi tạo hoặc chạy gate cho một card (`/flow-card`), khi làm
việc riêng của trưởng nhóm như board, INBOX, sprint (`/flow-lead`).

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install flow@ai-skills`) | `/flow-team` (Suy luận: tên đầy đủ trong danh sách skill là `flow:flow-team`, cùng cách đặt tên với `flow:flow-card`) |
| Cài bằng thư mục | Chỉ có khi cài `--folder --mode team`; gọi `/flow-team` |

Tham số gợi ý: `[roles | approval | handoff | qa]`.

## 2. Cách hoạt động

```text
Người duyệt ──(yêu cầu)──> LEAD ──(brief 5 dòng / vé)──> BUILD ──(phần việc)──> BUILD_M / BUILD_S
     ^                       │                              │
     │                       │                              └──(vé đóng băng)──> REVIEW ──(PASS/FAIL)──> LEAD
     └── SECRETARY (INBOX, báo cáo gom, chuyển nguyên văn câu trả lời) <──┘
```

**Vai trò** (khóa `team.roles`; bảng đầy đủ trong `templates/ROLES.md`):

| Vai trò | Làm gì | Chỉ ghi |
|---|---|---|
| LEAD | Chia và giao việc, quyết việc thường, là cổng release duy nhất, nơi duy nhất gõ dòng duyệt release | `paths.lead`, `CARD.md`, `STATUS.md` |
| SECRETARY (tùy chọn) | Kênh với người duyệt, giữ INBOX, báo cáo gom; không có thì LEAD làm | INBOX, file xác nhận |
| DOCS | Người duy nhất ghi file dùng chung (quy tắc, mẫu, script quy trình) | `shared_paths` |
| BUILD | Code, file có cấu trúc, sửa lỗi; tách phần rõ ràng cho BUILD_M / BUILD_S | `<task>/out/` |
| BUILD_M / BUILD_S | Phần việc rõ / việc lặp được giao; không quyết thiết kế | `<task>/out/_m/`, `<task>/out/_s/` |
| REVIEW / REVIEW_S | Kiểm độc lập (đầy đủ / nhẹ); không sửa sản phẩm | `<task>/qa/` |
| OPS | Kiểm cài đặt và môi trường | `<task>/qa/install/` |

**Các bước khi bắt đầu một phiên** (`SKILL.md` § 6):

1. Đọc quy tắc dự án, skill này và skill của vai trò; đọc `QUEUE_<ROLE>.md` của mình, làm việc đang chờ.
2. Tùy chọn ghi giờ từng bước: `python .workflow/scripts/flow.py steplog start <task> --step <CODE> --as <phiên>`
   rồi `end`. Mã bước: `INTAKE POLICY READ PLAN CONFIRM BUILD SELFCHECK QA FIX KB DELIVER CLEANUP OTHER`.
3. Ý tưởng cải tiến quy trình gửi DOCS dạng yêu cầu loại `improvement`; LEAD đưa vào retro tuần.

**Bàn giao và báo cáo.** Dòng đầu mọi lời giao việc và báo cáo: `[<TASK hoặc card> . PART-NN] <người gửi> -> <người nhận>`.
Brief mở đầu bằng 5 dòng: việc và phần, vùng ghi, đầu vào kèm phiên bản, điều kiện xong, nhãn (`CLEAR` / `DESIGN` /
`RESEARCH` / `HARD`). Người nhận trả lời trước tiên: "received: writing to ..., reading ... version ...". Báo cáo tối đa
6 đến 8 dòng: `[DONE <TASK>] kết quả . đường dẫn . Self-check . Cleanup` hoặc `[BLOCKED <TASK>] lý do`. Không gửi tin
chỉ để báo "bắt đầu", "đang làm" hay "cảm ơn". Việc tài liệu dùng file `HANDOFF-<TASK>-to-<role>.md`; việc code dùng vé
của `/flow-card`.

**Tạo và đặt tên phiên.** Những gì các file mô tả:

- Mỗi vai trò gắn với một phiên. Cấu hình mẫu `config/workflow.config.team.json` đặt sẵn tên phiên (`session_title`)
  và gợi ý mô hình cho từng vai trò: LEAD "Lead" (Opus - high), DOCS "Docs" (Opus - medium), SECRETARY "Secretary"
  (Sonnet - medium), BUILD "Build" (Opus - high), BUILD_M "Build 2" (Opus - medium), BUILD_S "Build 3" (Sonnet - high),
  REVIEW "Review" (Opus - high), REVIEW_S "Review 2" (Sonnet - high), OPS "Ops" (Sonnet - high). Sửa cho đúng dự án;
  tên mô hình chỉ là gợi ý, không phải quyền hạn (`templates/ROLES.md`).
- Bản đồ phiên cục bộ `.workflow/sessions.local.json` (khóa `team.session_map_file`), dạng
  `{ "<ROLE>": { "title": "<tên phiên>", "id": "<mã phiên>" } }`. Khi `ticket send` ở chế độ team, script in 4 dòng
  "tiếng chuông" (bell) và, nếu bản đồ có vai trò nhận, thêm dòng `Ring (local map, not stored): <title> <id>`; không có
  thì nhắc dán 4 dòng đó sang phiên nhận. Mã phiên không ghi vào vé hay lời giao việc.
- Đổi phiên cho cùng một vai trò: phiên cũ dừng hẳn, phiên mới giữ thư mục, card, vé; `ticket takeover` cần
  `--session <tên phiên mới>`, và `log.md` có thêm dòng `<phiên> as <VAI_TRÒ> took over <card> at <digest>`.
- Đề xuất phiên mới (SKILL.md § 6): khi việc tiếp theo không liên quan và phiên đã vượt `context.warn_tokens`; khi một
  phần chạy song song được với tập file ghi không chồng phần khác; hoặc khi một vai trò trong `team.roles` chưa có phiên.
  Skill đưa một khối chép gồm tên phiên và tin nhắn đầu (đầu giao việc 5 dòng); người duyệt tự tạo phiên, skill không tạo.
- Tên phiên: phiên của vai trò lấy `team.roles.<ROLE>.session_title` (thêm ` 2`, ` 3` cho phiên thứ hai, thứ ba); phiên
  theo việc đặt `[<project_name>] <việc ngắn>` (không có `project_name` thì dùng tên thư mục dự án). Mã phiên vào
  `team.session_map_file`, không vào file chung.
- Đề xuất thêm vai trò (`/flow-lead` § 4): khi một vai trò để việc chờ quá một ngày trong hai sprint liền, hoặc một loại
  việc lặp lại không có vai trò phù hợp; thử sub-agent hoặc đổi mô hình trước.

## 3. Công nghệ dùng

- Skill là văn bản Markdown (`skills/flow-team/SKILL.md`, `references/confirm-and-qa.md`, `references/extra-rules.md`); bản thân skill không chạy mã.
- Lệnh hỗ trợ: `python .workflow/scripts/flow.py steplog | ticket | stale` (Python 3.8 trở lên, chỉ thư viện chuẩn;
  `scripts/cardflow/steplog.py` dùng `datetime`, `json`, `os`, `re`, `time`).
- Nhật ký bước: một dòng JSON mỗi sự kiện, chỉ thêm, vào `<paths.process_log>/steps/<yyyy-MM>.jsonl`
  (`{at, event, task, step, type, session, model, result, note}`); không ghi nội dung lời nhắc hay file.
- Hook `flow_context.py` (sự kiện `UserPromptSubmit`, chạy qua `hooks/run-hook.sh`, cần bash): ở chế độ team dòng nhắc
  nêu file `QUEUE_<ROLE>.md` (`i18n/*.json`, khóa `flow.context.warn_team`, `flow.context.strong_team`).
- Khuôn tạo bằng `setup/install.py --init-data --mode team`: `ROLES.md`, `NAMES.md`, `RULES-HISTORY.md`, `POLICY.md`
  (từ `POLICY.default.md`) trong `paths.process_docs`; `roles/NOTES_ROLE.md`, `roles/QUEUE_ROLE.md`; thư mục `lead/`.

## 4. Điểm xử lý đáng chú ý

- **Mỗi file một người ghi.** Một yêu cầu = một việc `TASK-YYYYMMDD-NN`, một dòng board, một brief, do LEAD ghi. Hai
  việc chạy song song chỉ khi tập file được ghi không trùng nhau. File dùng chung chỉ DOCS sửa, theo yêu cầu.
- **Ba mức duyệt** (`references/confirm-and-qa.md` § 3): GREEN tự làm trong vùng của mình rồi báo sau; YELLOW do LEAD
  quyết (thứ tự, giao việc, phạm vi trong yêu cầu, mức QA); RED do người duyệt quyết (phát hiện về chính sách, xóa
  hoặc chuyển file không phải bản nháp của mình, quyền và cấu hình, gửi ra ngoài, mâu thuẫn nguồn, vượt phạm vi, thêm
  chi phí). Phân vân giữa YELLOW và RED thì chọn RED.
- **Khối xác nhận RED** `CONFIRM-YYYYMMDD-NN`: nói rõ việc cần duyệt, lý do, phạm vi, phương án (phương án đề xuất
  đứng đầu), kết quả nếu OK / NG; người duyệt trả lời bằng một dòng `OK CONFIRM-...` hoặc `NG CONFIRM-... <lý do>`.
  Không có dữ liệu nhạy cảm trong khối (`[MASKED]`). Một khối, một quyết định.
- **Mức việc và mức QA.** `QUICK` (không card, khoảng 30 phút), `DOC` (thư mục việc, file `_vNN`), `CARD` (đủ luồng
  `/flow-card`). QA: `NO-QA`, `LIGHT` (một sub-agent nhỏ chạy script kiểm có sẵn trên bản cuối), `FULL` (REVIEW độc
  lập). Mọi phát hiện của một lần review vào một vòng sửa; sau hai vòng cùng một vấn đề thì dừng, đánh dấu `HARD`.
- **Ngữ cảnh.** Đo trước khi giao việc và khi `[DONE]`. Vượt `context.warn_tokens` (mặc định 200.000): không có việc
  dở thì ghi ghi chú hàng đợi và xin `/clear`; có việc dở thì xin `/compact`. Vượt `context.strong_tokens` (mặc định
  500.000): clear hoặc compact ngay sau bước hiện tại. Trước khi clear: tối đa 10 dòng trong `QUEUE_<ROLE>.md`.
- **Công cụ chặn (guard).** Nếu dự án có hook hay công cụ chặn lệnh: dòng đầu là cảnh báo đỏ
  `GUARD-<HHMM>: <guard> - <lý do> - <việc đang làm>` không kèm giá trị bị chặn; dừng việc đó, không tìm đường vòng;
  chỉ tiếp tục khi người duyệt tự gõ `GUARD-OK <HHMM> "<lý do>"` trong đúng phiên bị chặn.
- **Dữ liệu.** Kiểm file và đoạn dán vào theo file chính sách; không ghi mật khẩu, khóa API, token, khóa riêng ở bất kỳ
  đâu (`[MASKED]`). Dữ liệu test do nhóm tạo phải nhận ra được (tiền tố `TEST-` hoặc chữ "Sample").
- **Phát hành quy tắc theo đợt.** Thay đổi file quy tắc, skill, hook, cài đặt do DOCS phát hành tối đa hai lần một
  ngày (`team.docs.publish_windows`, mặc định 12:00 và 17:30) hoặc cùng card retro tuần; tối đa một thay đổi quy trình
  mỗi tuần (trừ RED). Lịch sử ở `RULES-HISTORY.md`, có trường `Rejected:` / `Replaces:`.

## 5. Cài đặt

**Chỉ gói `flow`, chế độ team.**

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.2.0.zip`; từ GitHub: `mquan1192/ai-skills`), rồi `/plugin install flow@ai-skills`.
2. Chạy bộ cài với chế độ team: `python <plugin>/setup/install.py --target <dự án> --mode team --init-data` (chạy thử),
   xem kế hoạch, thêm `--apply` để ghi. Bộ cài gộp khóa của `config/workflow.config.team.json` vào
   `.workflow/workflow.config.json`; giá trị đã có không bị ghi đè.
3. Sửa `team.roles` (tên phiên, mô hình, vùng ghi) và, nếu muốn có dòng `Ring`, tạo `.workflow/sessions.local.json`.

Cài bằng thư mục: thêm `--folder`; skill `flow-team` và `flow-lead` chỉ được chép khi `--mode team`.

**Chuyển từ solo sang team.** Đóng mọi vé đang gửi cho `SOLO` trước (`ticket done <card> --as SOLO`); ở team không ai
dùng được `--as SOLO`, và release từ chối khi còn vé như vậy. `mode` là một luật phát hành, nên chạy gate lại trước release.

**Cùng các gói khác.** Báo cáo và tài liệu dùng skill `writing-style` nếu đã cài (`integrations.writing_style_skill`);
nếu không, tự kiểm 5 điểm: số và mã đúng, tách sự thật và giả định, mỗi kết luận có nguồn, câu ngắn, người ngoài đọc hiểu.

**Chuyển từ bản 1.** Skill `q-wf-team` thành `flow-team` (`setup/rename-map.json`, dòng có `only_mode: team`);
`references/quy-tac-bo-sung.md` thành `references/extra-rules.md`, `references/xac-nhan-va-qa.md` thành
`references/confirm-and-qa.md`. Chạy `python setup/migrate.py --target <dự án>` (chạy thử) rồi `--apply`. Tên cũ còn
gọi được qua skill chuyển hướng tới 3.0.0.

**Gói portable.** Như `flow-card`: `ai-skills-v2.1.0-portable.zip` (Python 3.12.10 nhúng). Với một tên gói,
`install-all.cmd` chuyển các tham số khác cho `setup\install.py`, nên dùng được
`install-all.cmd --target <dự án> flow --mode team --init-data` (chạy thử), thêm `--apply` để ghi. Đặt `AI_SKILLS_PYTHON`
để hook dùng Python này (`PORTABLE.txt` trong gói).

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

**Khóa `team.*`** (`config/workflow.config.team.json`):

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `team.roles.<ROLE>` | 9 vai trò, mỗi vai trò `session_title`, `session_id`, `model`, `writes` | Tên phiên, gợi ý mô hình, vùng ghi |
| `team.session_map_file` | `.workflow/sessions.local.json` | Bản đồ phiên cục bộ (đường dẫn tương đối trong dự án) |
| `team.shared_paths`, `shared_paths_except` | `docs/process/`, `docs/cards/README.md`, `docs/cards/_TEMPLATE/`; trừ `STATUS.md`, `PROGRESS.md`, `roles/` | File chỉ DOCS ghi |
| `team.report` | phút 30, từ 09:30 đến 17:30, tối đa 3 việc chờ | Báo cáo gom |
| `team.sprint` | 5 ngày, báo cáo thứ Sáu | Sprint |
| `team.docs.publish_windows` | `12:00`, `17:30` | Giờ phát hành quy tắc |
| `team.stale` | gửi 30 phút, nhận 3 giờ | Ngưỡng vé chờ lâu (`flow.py stale`) |
| `team.steplog` | bật xóa, 90 ngày | Dọn nhật ký bước (`steplog purge`) |
| `team.limits` | 10 KB · 25 KB | Cỡ tối đa file đọc đầu việc (`start_file_kb`) và file quy tắc chính (`rules_file_kb`) |
| `team.policy_file` | trống | File chính sách dữ liệu của dự án; trống thì skill hỏi một lần |

Hai khóa cuối do skill đọc khi làm việc; script không kiểm chúng.

**Giới hạn.** `--as` chỉ được ghi lại, không chứng minh được phiên nào gọi lệnh. Script không gửi tin giữa các phiên:
"tiếng chuông" phải dán sang phiên nhận. Các quy tắc như một việc `doing` mỗi phiên, giới hạn dòng báo cáo, mức duyệt do
mô hình tự tuân theo, không có script nào ép.

**Xử lý sự cố**

| Hiện tượng | Cách xử lý |
|---|---|
| `--as SOLO` bị từ chối | Cấu hình đang `team`; dùng vai trò thật (`--as BUILD` ...) |
| Release từ chối vì còn vé gửi `SOLO` | Đặt tạm `mode: solo`, đóng vé, đặt lại `team`, chạy gate lại |
| Không có dòng `Ring` | Thiếu `.workflow/sessions.local.json` hoặc thiếu vai trò nhận; dán 4 dòng chuông bằng tay |
| `session_map_file ... must be a relative path` | Đặt đường dẫn tương đối, không có `..` hay ổ đĩa |

**Kiểm thử.** Từ `plugins/flow/`: `python -I -B tests/run_tests.py` (có `test_skills.py` kiểm skill và khuôn,
`test_cards_ticket.py`, `test_cards_config.py` kiểm bản đồ phiên). Lần chạy ngày 02/12/2026: 192 test, OK.
