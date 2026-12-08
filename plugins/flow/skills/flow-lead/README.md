Tiếng Việt · [English](README.en.md)

# flow-lead: việc của phiên trưởng nhóm và thư ký

Gói `flow` · phiên bản 2.1.0 · chỉ người dùng gõ mới gọi (`disable-model-invocation: true`) · chỉ dùng ở chế độ `team`

## 1. Skill làm gì, khi nào dùng

`flow-lead` hướng dẫn phiên trưởng nhóm (LEAD) và phiên thư ký (SECRETARY) làm phần việc điều phối: giữ bảng việc
(board), INBOX và backlog; nhận yêu cầu và giao việc bằng brief ngắn; chọn mức việc và mức QA; báo cáo cho người duyệt
bằng một bảng; chạy sprint một tuần (kế hoạch, báo cáo tuần, retro); quyết khi nào dọn phiên. Trưởng nhóm không làm
việc chuyên môn của phiên khác và không sửa file dùng chung (việc đó thuộc DOCS). Skill giả định đã đọc `/flow-team`.

**Dùng khi** cấu hình có `mode: team` và bạn đang ở phiên LEAD (hoặc SECRETARY). Ví dụ (từ
`evals/flow-lead.triggers.json`; skill chỉ gọi tay nên các câu này dùng để kiểm rằng mô hình **không** tự gọi):

- "Lập kế hoạch sprint một tuần cho nhóm, gồm việc ưu tiên, người nhận và mức QA cho từng việc."
- "Batch the session reports into one hourly summary that only keeps what the approver must see."
- "Chuẩn bị buổi retro: gom các điểm tốt, điểm chưa tốt và đề xuất thay đổi quy trình."

**Không dùng khi** ở chế độ `solo`, khi chạy gate hay release một card (`/flow-card`), khi chỉ cần tra quy tắc chung
của nhóm (`/flow-team`), khi chỉ sửa câu chữ một báo cáo (skill `writing-style`).

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install flow@ai-skills`) | `/flow-lead` (Suy luận: tên đầy đủ trong danh sách skill là `flow:flow-lead`, cùng cách đặt tên với `flow:flow-card`) |
| Cài bằng thư mục | Chỉ có khi cài `--folder --mode team`; gọi `/flow-lead` |

Tham số gợi ý: `[board | inbox | sprint | retro | clear-session]`.

## 2. Cách hoạt động

**File của trưởng nhóm** (thư mục `paths.lead`, mặc định `lead/`; khuôn trong `templates/lead/`):

| File | Nội dung |
|---|---|
| `board.md` | Khối "Sprint này" ở đầu, rồi bảng `TASK . Việc . Phụ trách . Trạng thái . QA . Vùng ghi . Next . Cập nhật`. Trạng thái chỉ `todo / doing / waiting / review / done / blocked` |
| `INBOX.md` | SECRETARY ghi (không có thì LEAD). Chỉ việc cần người duyệt, 3 nhóm: người duyệt tự làm, người duyệt trả lời, chỉ để biết. Mỗi dòng một mã `INBOX-NN` |
| `backlog.md` | `BACKLOG-YYYYMMDD-NN`, chỉ lời nguyên văn của người duyệt. Không ai tự làm; chỉ khi được yêu cầu LEAD mới tìm hướng làm (kế hoạch, chưa viết code) |
| `tasks/` | Một brief cho mỗi việc (5 dòng đầu như `/flow-team` § 4) |
| `sprint/` | `SPRINT-YYYY-Www.md` (báo cáo tuần), `RETRO-YYYY-Www.md` (retro) |

**Nhận và giao việc** (`SKILL.md` § 2):

1. Một yêu cầu của người duyệt = một TASK; các bước con là mốc bên trong.
2. Trước mỗi lần giao, đo ngữ cảnh của phiên nhận. Vượt `context.warn_tokens` và việc mới không liên quan: phiên đó ghi
   ghi chú hàng đợi, xin clear, nhận việc sau.
3. Viết brief tối đa 8 dòng: 5 dòng đầu (TASK, PART, vùng ghi, đầu vào kèm phiên bản, điều kiện xong) cộng các quyết
   định. Brief trỏ tới file, không chép nội dung.
4. Chọn mức việc (`QUICK` / `DOC` / `CARD`) và mức QA (`NO-QA` / `LIGHT` / `FULL`), ghi cả hai lên board.
5. Gắn nhãn: `CLEAR` cho BUILD hoặc mô hình rẻ hơn; `DESIGN` / `RESEARCH` cho phiên nghiên cứu kèm tài liệu; `HARD` cho
   mô hình mạnh nhất. Việc máy móc (đếm, quét, chạy script kiểm) giao cho sub-agent nhỏ.
6. Trước QA, so `[DONE]` của người làm với brief; thiếu thì trả lại. Trước khi đưa người duyệt, kiểm tên file, phiên
   bản, card khớp file thật, bằng script in kết quả ngắn (số lượng, cỡ, SHA-256).

**Báo cáo cho người duyệt** (`SKILL.md` § 3): mỗi lần một bảng, mỗi việc một dòng; sau bảng tối đa 1 đến 2 dòng.

```text
| Task | Work | Progress | To do |
|---|---|---|---|
| TASK-YYYYMMDD-01 | Xuất số liệu tháng | todo -> doing 09:10 -> review 10:40 | Người duyệt: xem file, trả lời #1 |
```

Cột Progress là chuỗi bước kèm giờ bắt đầu (`HH:MM`, thêm `dd/mm` nếu cũ hơn hôm nay), chỉ dùng trạng thái của board;
đọc đồng hồ trước, không đoán giờ. Cột To do chỉ ghi việc người duyệt phải làm, kèm mã (`#1`, `CONFIRM-...`), hoặc `-`.

**Sprint một tuần** (`SKILL.md` § 4):

```mermaid
flowchart LR
    A["Thứ Hai: kế hoạch<br/>tối đa 3 mục tiêu"] --> B["Hằng ngày: báo cáo gom, INBOX"]
    B --> C["Thứ Sáu chiều: hỏi ý retro"]
    C --> D["Thứ Sáu cuối ngày:<br/>SPRINT-...md + RETRO-...md"]
    D --> E["Người duyệt chọn → một card retro-YYYY-Www,<br/>một dòng duyệt, DOCS cài"]
```

**Dọn phiên trước việc mới** (`SKILL.md` § 5): cùng TASK hoặc cùng nguồn thì giữ phiên; không liên quan và mới 1 đến
2 việc thì giao luôn; từ 3 việc khác nhau, hoặc ngữ cảnh đã bị tóm tắt, hoặc vượt `context.warn_tokens` thì clear trước;
phiên có việc `doing` hoặc `waiting` thì không clear, dùng phiên khác; việc gấp hoặc RED thì bỏ qua bước clear và ghi
"clear skipped (urgent)" lên board.

**Hằng ngày** (`SKILL.md` § 6): lần đầu trong ngày chạy `python .workflow/scripts/flow.py trash purge` (xóa hẳn mục
trong thùng rác quá 7 ngày) và xóa mục "Done today" cũ trong INBOX; việc không cập nhật một ngày làm việc thì hỏi người
phụ trách; `flow.py stale` liệt kê vé chờ quá lâu.

**Đề xuất phiên mới.** Thêm vai trò chỉ khi một vai trò để việc chờ quá một ngày trong hai sprint liền, hoặc một loại
việc lặp lại không có vai trò phù hợp; thử sub-agent hoặc đổi mô hình trước. Khi nào đề xuất một phiên và đặt tên ra sao:
`/flow-team` § 6 (tên vai trò từ `team.roles.<ROLE>.session_title`, phiên theo việc `[<project_name>] <việc ngắn>`;
người duyệt tự tạo phiên).

## 3. Công nghệ dùng

- Skill là văn bản Markdown (`skills/flow-lead/SKILL.md`), không chạy mã riêng.
- Lệnh dùng tới: `flow.py trash purge`, `flow.py stale`, `flow.py board`, `flow.py steplog report`, `flow.py release`
  (Python 3.8 trở lên, chỉ thư viện chuẩn; `scripts/cardflow/`).
- `steplog report [<task>] [--type <type>] [--from yyyy-MM-dd] [--to yyyy-MM-dd] [--csv <path>]` cho số liệu tuần từ
  `<paths.process_log>/steps/<yyyy-MM>.jsonl` (`scripts/cardflow/steplog.py`).
- Khuôn file: `templates/lead/board.md`, `INBOX.md`, `backlog.md`, `sprint/SPRINT-YYYY-Www.md`, `sprint/RETRO-YYYY-Www.md`,
  chép bằng `setup/install.py --init-data --mode team`.

## 4. Điểm xử lý đáng chú ý

- **Một bảng cho mỗi báo cáo.** Không báo lại bước hay đường dẫn người duyệt đã nhận; một dòng chỉ ghi phần đổi từ lần
  báo trước. LEAD không báo riêng cho từng `[DONE]` của phiên khác, mà chờ đợt báo cáo kế tiếp (trừ RED).
- **Báo cáo gom.** SECRETARY gom theo phút `team.report.batch_minute` trong khung `report.from` đến `report.to` (mặc
  định phút 30, 09:30 đến 17:30), chỉ khi có điều mới. Tối đa `report.max_waiting_items` (mặc định 3) việc chờ người
  duyệt cùng lúc; phần còn lại xếp hàng trong INBOX.
- **Lỗi trong báo cáo ghi thành bảng** ngay dưới bảng báo cáo, mỗi lỗi một dòng, cột `# | Chỗ | Hiện tại | Sai vì | Cần làm`
  (báo cáo EN: `# | Where | Now | Wrong because | To do`). Ví dụ trong skill:
  `| 1 | .workflow/workflow.config.json, key warn_tokens | "x" | not a number | set a number, e.g. 200000 |`.
- **Dòng duyệt release** chỉ gõ trong phiên LEAD. Nhiều card chờ release: LEAD chuẩn bị một dòng duyệt nêu mọi đường
  dẫn bảo vệ, rồi chép vào Decisions của từng card. Việc chờ release ghi ở cột To do câu cần gõ và yêu cầu câu đó nêu
  manifest digest; quyền production vẫn là KHÔNG đến khi người duyệt gõ.
- **Quyết định thường (YELLOW)** như tên, nguồn dữ liệu, bố cục nhỏ do LEAD quyết và liệt kê trong INBOX "chỉ để
  biết". Chỉ hỏi người duyệt khi đổi phạm vi, rủi ro RED hoặc gửi ra ngoài. Câu hỏi liệt kê phương án kèm ưu / nhược,
  phương án đề xuất đứng đầu, đánh số `#1`, `#2`.
- **Retro.** Một card `retro-YYYY-Www` gom mọi thay đổi quy tắc hoặc skill, một dòng duyệt `IDEA-...`; tối đa một thay
  đổi quy trình mỗi tuần (trừ RED); lịch sử trong `RULES-HISTORY.md`. Việc chưa xong chuyển sang sprint sau với cùng mã TASK.
- **Compact khoảng 200.000 token:** đặt `context.warn_tokens` là 200000 trong `.workflow/workflow.config.json`; người
  duyệt tự gõ `/compact`.

## 5. Cài đặt

**Chỉ gói `flow`, chế độ team.**

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.2.0.zip`; từ GitHub: `mquan1192/ai-skills`), rồi `/plugin install flow@ai-skills`.
2. `python <plugin>/setup/install.py --target <dự án> --mode team --init-data` (chạy thử), xem kế hoạch, thêm `--apply`.
   Lệnh này tạo thư mục `lead/` với các khuôn trên; file có sẵn không bị ghi đè.
3. Mở phiên LEAD (và SECRETARY nếu dùng), gõ `/flow-team` rồi `/flow-lead`.

Cài bằng thư mục: thêm `--folder`; skill `flow-lead` chỉ được chép khi `--mode team`.

**Cùng các gói khác.** Báo cáo dùng skill `writing-style` nếu đã cài. Có thư mục `.qkb/` thì tra thông tin bằng
`kb-search` trước. Không cài thì flow vẫn chạy đủ.

**Chuyển từ bản 1.** Skill `q-wf-lead` thành `flow-lead` (`setup/rename-map.json`, dòng có `only_mode: team`). Chạy
`python setup/migrate.py --target <dự án>` (chạy thử) rồi `--apply`; tên cũ còn gọi được qua skill chuyển hướng tới 3.0.0.

**Gói portable.** `ai-skills-v2.1.0-portable.zip`: `install-all.cmd --target <dự án> flow --mode team --init-data`
(chạy thử), thêm `--apply` để ghi; `setx AI_SKILLS_PYTHON "<thư mục>\python\python.exe"` để hook dùng Python đi kèm.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

**Khóa dùng tới** (`.workflow/workflow.config.json`):

| Khóa | Mặc định | Dùng cho |
|---|---|---|
| `approver` | `owner` | Người duyệt |
| `paths.lead` | `lead` | Thư mục trưởng nhóm |
| `context.warn_tokens`, `strong_tokens` | 200.000, 500.000 | Quyết định clear / compact |
| `team.report.batch_minute`, `from`, `to`, `max_waiting_items` | 30, `09:30`, `17:30`, 3 | Báo cáo gom |
| `team.sprint.length_days`, `report_day` | 5, `Friday` | Sprint |
| `team.stale.sent_minutes`, `accepted_hours` | 30, 3 | `flow.py stale` |
| `team.steplog.purge_enabled`, `purge_days` | `true`, 90 | `steplog purge` |
| `trash.keep_days` | 7 (`scripts/cardflow/trash.py`; không có trong file cấu hình mẫu) | Hạn khôi phục thùng rác |

**Giới hạn.** Lịch sprint, khung giờ báo cáo, số dòng báo cáo do mô hình tự tuân theo; không có bộ hẹn giờ hay script
nào gửi báo cáo tự động. Số liệu tuần lấy từ script (`steplog report`) hoặc sub-agent nhỏ.

**Xử lý sự cố**

| Hiện tượng | Cách xử lý |
|---|---|
| Thư mục `lead/` chưa có | Chạy lại bộ cài với `--init-data --mode team --apply` |
| `stale` không liệt kê gì | Card đã `RELEASED` / `CANCELLED` bị bỏ qua; kiểm ngưỡng `team.stale` |
| `trash purge` không xóa | Mục chưa quá `trash.keep_days`; chạy `trash list` để xem tuổi từng mục |

**Kiểm thử.** Từ `plugins/flow/`: `python -I -B tests/run_tests.py` (có `test_skills.py` kiểm skill và khuôn,
`test_cards_board.py`, `test_cards_stale.py`, `test_cards_steplog.py`, `test_trash.py`); `python -I -B
tests/red_proof_trash.py`. Lần chạy ngày 02/12/2026: 192 test, OK.
