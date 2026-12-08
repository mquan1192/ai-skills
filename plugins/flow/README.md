Tiếng Việt · [English](README.en.md)

# flow: quy trình card cho code và script, một phiên là đủ

Phiên bản 2.2.0 · Apache License 2.0 · Một trong 6 gói độc lập của repo này. Tổng quan cả bộ: README.md ở gốc repo, hoặc README đi kèm các file zip.

## Phần 1. Đọc nhanh (cho mọi người)

### Gói này giúp gì

Khi nhờ Claude sửa code hoặc script, bạn muốn biết chính xác "đã đổi gì", "test đã chạy chưa" và "ai xem lại". Gói này
buộc mỗi thay đổi đi qua một card: chụp trạng thái trước khi sửa, sửa tại chỗ, chạy test, đóng băng bản cuối, nhờ một
sub-agent chỉ đọc xem lại, rồi mới cho phát hành. Không cần git. Mặc định chỉ một phiên Claude làm hết các bước.
Khi dự án lớn hơn, bạn bật chế độ nhóm: một trưởng nhóm giao việc cho nhiều phiên, một phiên khác kiểm tra.
Bản 2.2.0 thêm bốn lệnh cho việc quanh card (dọn dẹp, báo cáo ngày, kiểm phạm vi, quét đầu ra), quy tắc ghi lựa chọn tự quyết, mức QA và độ dài báo cáo gọn hơn. Chi tiết nằm ở Phần 2.

### Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm |
|---|---|
| `/flow-card new sửa-lời-chào` | Tạo card, chụp baseline, hỏi vùng được sửa và tiêu chí đạt |
| `/flow-card gate 001-sua-loi-chao` | Chạy test của card và quét bí mật, ghi biên nhận PASS hoặc FAIL |
| `/flow-card release 001-sua-loi-chao` | Đóng băng, gọi sub-agent review, xem thử rồi phát hành nếu đủ điều kiện |
| `/flow-card status` | Hiện bảng tiến độ các card và vé chờ quá lâu |
| `/flow-team`, `/flow-lead` | Chỉ ở chế độ nhóm: quy tắc chung cho mọi phiên, việc của trưởng nhóm |

### Cài từ GitHub (tự cập nhật)

1. `/plugin marketplace add <owner>/ai-skills` (`<owner>`: xem `repository` trong `.claude-plugin/plugin.json`)
2. `/plugin install flow@ai-skills`
3. Mở phiên mới, gõ `/flow-card`. Lần đầu Claude cho bạn xem kế hoạch cài (chạy thử, chưa ghi gì) và chỉ ghi khi bạn đồng ý.

Cập nhật: `/plugin marketplace update ai-skills`, hoặc bật tự cập nhật cho `ai-skills` trong `/plugin` (mặc định tắt).
Không có mạng: giải nén `flow-v2.2.0.zip`, gõ `/plugin marketplace add <nơi giải nén>/flow-v2.2.0`, rồi `/plugin install flow@ai-skills-flow`. Mỗi gói chỉ cài một cách; cài cả hai sẽ có hai bản trùng nhau.

Cài bằng thư mục (không qua marketplace): `python setup/install.py --target <thư mục dự án>` để xem kế hoạch, rồi thêm
`--apply` để ghi. Thêm `--init-data` để tạo thư mục card mẫu.

Chọn một trong hai: plugin, hoặc `--folder` (chép skill vào `.claude/skills/`, thêm dòng hook vào `.claude/settings.json`). Bật plugin rồi cài thêm `--folder` thì hook ngữ cảnh được đăng ký hai lần và câu nhắc có thể in hai lần.

### Kiểm đã chạy

Mở phiên mới, gõ `/flow-card status`. Bạn sẽ thấy bảng tiến độ (trống nếu chưa có card). Thử nhanh: tạo card mẫu theo
[ví dụ](docs/demo.vi.md); `release` từ chối khi thiếu biên nhận gate là dấu hiệu các bước kiểm đang chạy.

### Gỡ · Cần gì

`/plugin uninstall flow@ai-skills` (cài từ zip: `flow@ai-skills-flow`) (cài bằng thư mục: `python setup/install.py --target <thư mục dự án> --uninstall --apply`, bỏ `--apply` để chạy thử;
thư mục card, nhật ký và cấu hình được giữ lại, mỗi mục giữ lại có một dòng "Giữ lại" khi gỡ). Cần: Claude Code, Python 3.8 trở lên (máy Windows x64 không có Python: gói portable `ai-skills-v2.2.0-portable.zip`, xem README gốc).

### Dành cho AI khi được giao cài gói này

1. Chạy thử `python setup/install.py --target <thư mục dự án>` (không ghi gì), đọc kế hoạch: file sẽ ghi, xung đột, phần gộp.
2. Trình người dùng kế hoạch, kể cả việc tạo mới `CLAUDE.md` hoặc `.claude/settings.json` nếu dự án chưa có, rồi hỏi có cài không.
3. Chỉ khi người dùng đồng ý mới chạy lại với `--apply`. Không tự sửa `CLAUDE.md`, `AGENTS.md`, `.claude/settings.json` đã có ngoài khối của gói; không cài thêm gói nào khác.

## Phần 2. Chi tiết (cho người làm kỹ thuật)

### Cài vào đâu

| Nơi ghi | Nội dung | Khi nào |
|---|---|---|
| `.workflow/workflow.config.json` | Cấu hình (mục sau); file có sẵn thì giữ giá trị, thêm khóa còn thiếu | Cài |
| `.workflow/scripts/` | `flow.py` và gói `cardflow/` (Python) | Cài |
| `.workflow/install-record.json`, `.workflow/backup/` | Bản ghi cài và bản sao lưu file bị thay | Cài |
| Khối trong `CLAUDE.md` | Đoạn ngắn trỏ tới skill `flow-card` (không nạp `AGENTS.md`); thêm mục Compact instructions (bản solo hoặc nhóm, `templates/compact-instructions.md`) khi `--with-compact`, bỏ đi khi `--no-compact` | Cài |
| `<paths.cards>/_TEMPLATE/`, `README.md` | Khuôn card | `--init-data`, không bao giờ ghi đè |
| `.workflow/hooks/` | Bản sao hook: `flow_common.py`, `run-hook.sh`, `lib/`; thêm `flow_context.py`, `i18n/` khi `--folder`; thêm `flow_turnlog.py` khi `--turnlog` | `--folder` hoặc `--turnlog` |
| `AGENTS.md` | Bản đầy đủ quy tắc cho công cụ AI khác | `--agents-md` |
| Thư mục `lead/`, `ROLES.md`, `NAMES.md`, `POLICY.md`, `roles/` | Khuôn cho chế độ nhóm | `--init-data --mode team` |
| `.claude/skills/flow-*`, dòng hook trong `.claude/settings.json` | Cài thư mục: skill (nhóm: thêm `flow-team`, `flow-lead`) và hook | `--folder` |
| `<daily.folder>/<ngày>.md` (mặc định `.workflow/reports/daily/`) | Báo cáo ngày | `flow.py daily --apply` |
| `.workflow/local/outscan-words.txt` (đường dẫn đặt ở `outscan.words_file`) | Danh sách từ riêng cho `flow.py outscan`; gói không tạo sẵn, bạn tự tạo khi cần | Bạn tạo |

### Cấu hình

`.workflow/workflow.config.json` (schema 2). Khóa chung `mode`, `language`, `approver` còn đọc được từ `.ai-skills.json`.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo` hoặc `team` |
| `language` | `auto` | Ngôn ngữ trả lời |
| `approver` | `owner` | Tên người duyệt, dùng trong dòng duyệt của card |
| `paths.*` | `docs/cards`, `docs/process`, `lead`, `.workflow/scripts`, `.workflow/log`, `.workflow/trash` | Nơi đặt card, tài liệu quy trình, thư mục trưởng nhóm, script, nhật ký, thùng rác |
| `zones.mode` | `in-place` | `in-place`: vùng là đường dẫn thật; `task-folder`: vùng nằm trong thư mục việc |
| `solo.review` | `subagent` | Cách review ở chế độ solo |
| `gate.hosts` / `gate.tests` | `["python"]` / `[]` | Nơi chạy test: `test_*.py` chạy bằng Python; `ps7` / `ps5` chỉ cho file `*.Tests.ps1` cũ. Lệnh test khai thêm (`name`, `run`, `cwd`, `timeout_s`) |
| `release.apply` | `true` | Với `task-folder`: chép vùng sang đích khi release |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.workflow/scripts/`, `.workflow/workflow.config.json`, `.github/workflows/`, `hooks/`, `migrations/` | Đổi các đường dẫn này cần dòng duyệt của người duyệt |
| `context.*` | bật; 200.000 / 500.000 | Ngưỡng nhắc ngữ cảnh (`warn_tokens`, `strong_tokens`); hoặc theo phần trăm cửa sổ: `window_tokens` (cỡ cửa sổ, khác nhau theo model, vd 200000 hay 400000) cùng `warn_percent`, `strong_percent`; `compact_instructions` ghi lựa chọn `--with-compact` |
| `clearguard.enabled` | `false` | Bật hook `flow_clearguard.py`: công cụ clear của ứng dụng desktop chỉ clear được chính phiên gọi |
| `preload.*` | 26 / 30 / 40 (KB) | Ngưỡng của `flow.py preload`: `CLAUDE.md` nên ≤ 26 KB, tối đa 30 KB; tổng phần nạp mỗi lượt tối đa 40 KB |
| `usage.warn_percent` | 80 | Mức dùng 5 giờ / tuần mà từ đó `flow-lead` dời việc hoặc dùng model nhỏ hơn |
| `models.*` | `CLEAR` sonnet · `DESIGN` opus · `HARD` opus · `MECHANICAL` haiku | Model cho từng nhãn việc trong brief; `flow-lead` lấy tên model từ đây, không từ trí nhớ. Tên model đổi theo thời gian, nên đổi ở đây chứ không đổi trong skill |
| `trash.keep_days` | 7 | Số ngày giữ trong thùng rác trước khi `trash purge` xóa được |
| `trash.scan.*` | `older_days` 14 · `temp_patterns` `*.tmp`, `_tmp*`, `~$*` · `extracted_dirs` `_extracted` · `task_folders` trống · `never` `[]` | Tham số của `flow.py trash scan`. `task_folders` là mẫu đường dẫn (ví dụ `work/*/*`); để trống mà có `paths.tasks` thì dùng `<paths.tasks>/*/*`. `never` là danh sách đường dẫn mà scan không bao giờ đề xuất và `move` / `restore` từ chối. Mục không phải đường dẫn thường nằm dưới dự án (`.`, `..`, đường dẫn tuyệt đối, rỗng) là lỗi cấu hình: mọi lệnh move, restore và scan bị từ chối cho đến khi sửa |
| `daily.*` | `folder` `.workflow/reports/daily` · `exclude_sessions` `[]` · `task_prefixes` `[]` | Tham số của `flow.py daily`: nơi ghi báo cáo, tên phiên bỏ qua, chỉ lấy card hoặc việc có mã bắt đầu bằng một tiền tố (để trống là lấy hết) |
| `outscan.*` | `words_file` `.workflow/local/outscan-words.txt` · `max_kb` 5120 | Tham số của `flow.py outscan`: file danh sách từ riêng, cỡ file lớn nhất được quét (KB) |
| `turnlog.enabled` | `false` | Ghi giờ từng lượt (cần `--turnlog`) |
| `integrations.*` | `auto` | Dùng skill `writing-style` và `kb-search` nếu có |
| `team.*` | không có (chế độ solo) | Vai trò, bản đồ phiên, báo cáo, sprint: chỉ thêm khi chọn chế độ nhóm (`--mode team` hoặc cấu hình đang `mode: team`), lấy từ `config/workflow.config.team.json`; giá trị đã có không bị ghi đè |

### Hook

| Sự kiện | Khi nào in | Số ký tự tối đa | Cách tắt |
|---|---|---|---|
| `UserPromptSubmit` (`flow_context.py`, trong gói) | Khi ngữ cảnh vượt ngưỡng nhắc, rồi ngưỡng mạnh; mỗi mức một lần mỗi phiên; câu nhắc nói việc cần làm (hết việc dở: ghi lại rồi clear; còn việc dở: ghi lại rồi compact); ngoài ra im lặng | 160 | `context.enabled: false` |
| `PreToolUse` (`flow_clearguard.py`, trong gói; cài thư mục: cùng hook ngữ cảnh) | Không in gì khi tắt (mặc định). Khi `clearguard.enabled: true`: chặn công cụ clear của ứng dụng desktop nếu `session_id` khác `"self"`, kèm một dòng lý do; không in mã phiên | 160 | `clearguard.enabled: false` |
| `UserPromptSubmit`, `Stop`, `SubagentStop` (`flow_turnlog.py`, chỉ khi cài `--turnlog`) | Không in gì; ghi một dòng JSON mỗi sự kiện, không có nội dung lời nhắc | 0 | `turnlog.enabled: false` hoặc gỡ dòng hook |

Hook luôn thoát mã 0 và không đi theo liên kết tượng trưng. Chỉ `flow_clearguard.py` có thể chặn, và chỉ khi được bật: đây là hook chặn duy nhất của bộ, chủ bộ đã đồng ý với điều kiện mặc định tắt. Máy không có Python thì `run-hook.sh` không chạy được hook nào và lệnh clear vẫn đi qua: lớp chặn này không có hiệu lực khi thiếu Python. Khi đó `run-hook.sh` để lại file `.workflow/local/no-python`; lệnh `python -I -B <gói>/lib/aiskills/doctor.py` (chỉ đọc) báo vì sao hook im lặng và kiểm Python, `AI_SKILLS_PYTHON`, file cấu hình.

Nhật ký lượt (`<paths.process_log>/turns/`) có mã phiên. Bộ cài thêm `log/turns/` vào `.workflow/.gitignore`; nếu đổi `paths.process_log` ra ngoài `.workflow/` và repo công khai, hãy tự thêm thư mục đó vào `.gitignore`.

### Dọn dẹp, báo cáo ngày, kiểm phạm vi và quét đầu ra (2.2.0)

Bốn lệnh của `flow.py`, chạy từ gốc dự án: `python .workflow/scripts/flow.py <lệnh>`. Kết quả mở đầu bằng một dòng tóm tắt, tối đa 40 dòng; `--out FILE` ghi danh sách đầy đủ vào file mới. Mã thoát 2 nghĩa là dùng sai lệnh hoặc cấu hình sai.

| Lệnh | Việc | Ghi chú |
|---|---|---|
| `trash scan [--days N] [--limit N] [--offset N] [--json] [--out FILE]` | Liệt kê ứng viên cần dọn: thư mục việc rỗng, thư mục `_extracted`, file tạm; chỉ lấy mục có thay đổi mới nhất bên trong đã quá `trash.scan.older_days` ngày (14) | Chỉ đọc, không chuyển gì; mã thoát 0 cả khi có ứng viên. In bảng tối đa 40 dòng và lệnh `trash move ... --dry-run` tương ứng; chỉ chuyển các mục người duyệt đã xác nhận. Mỗi ứng viên qua cùng quy tắc từ chối của `trash move`, không đi theo liên kết, không vào `.git`, thùng rác và thư mục của `zones.ignore`. `--out` chỉ ghi vào file mới, hoặc file danh sách do chính scan đã ghi, nằm trong dự án |
| `daily [--date yyyy-MM-dd] [--json] [--out FILE] [--apply]` | Báo cáo một ngày, lấy từ nhật ký bước, card và vé của dự án | Không bao giờ đọc transcript. Mặc định chạy thử; `--apply` ghi `<daily.folder>/<ngày>.md` |
| `scope-check <card> [--since YYYY-MM-DDTHH:MM] [--json] [--out FILE]` | Liệt kê file đổi từ lúc card bắt đầu (giờ của `baseline.manifest`) mà nằm ngoài vùng của card | Chỉ đọc; mã thoát 1 khi có file ngoài vùng. Phiên khác có thể ghi song song, nên danh sách dùng để kiểm việc của mình, không chứng minh ai đã ghi file |
| `outscan <đường dẫn>... [--json] [--out FILE]` | Quét file đầu ra trước `[DONE]` hoặc trước khi gửi ra ngoài: bí mật (cùng quy tắc với gate) và từ trong danh sách riêng | In file, dòng và mã, không bao giờ in giá trị đã khớp; mã thoát 1 khi có phát hiện. File quá `outscan.max_kb` hoặc loại không đọc được ghi là `NOT SCANNED`. Không có file `outscan.words_file` thì bỏ phần quét từ và nói rõ trong tóm tắt |

Danh sách từ riêng của `outscan` là file văn bản, mỗi dòng một từ, dòng bắt đầu bằng `#` là chú thích. Từ chỉ gồm ký tự ASCII khớp theo nguyên từ, từ khác khớp theo chuỗi con; không phân biệt hoa thường.

### Chế độ solo / team, dùng cùng gói khác

- `solo` (mặc định): chỉ `/flow-card`; vai trò `SOLO`; review bằng sub-agent chỉ đọc; vùng làm tại chỗ.
- `team`: thêm `/flow-team` và `/flow-lead`, vai trò LEAD, DOCS, BUILD, REVIEW, OPS, vé giữa các phiên. Đổi bằng `mode: team` và `--init-data --mode team`.
- Quy tắc nhóm thay đổi ở 2.2.0:
  - Lựa chọn tự quyết (`flow-team` `references/ruling.md`): chỉ dừng và hỏi người duyệt khi một bước không hoàn tác được, đụng bảo mật hoặc dữ liệu nhạy cảm, tác động ra ngoài vùng làm việc, hoặc kế hoạch đã hỏng. Mọi quyết định khác ghi một dòng `CHOICE-n` và được tổng hợp ở báo cáo cuối. Sub-agent nhận brief là một file và trả báo cáo là một file.
  - Mức QA (`references/confirm-and-qa.md` mục 2): trưởng nhóm chọn mức. Việc nội bộ chỉ có tối đa một vòng `LIGHT`, chạy không chia cho nhiều sub-agent; mọi phát hiện vào một vòng sửa; sau hai vòng cho cùng một vấn đề thì việc đó thành `HARD`; kiểm quan trọng cần red proof.
  - Độ dài báo cáo (mục 4): `[DONE]` tối đa 2 dòng (trước đó là 3 dòng ở `flow-lead`, 6 đến 8 dòng ở `flow-team`), câu hỏi có lựa chọn tối đa 4 dòng, một bảng ngắn cho người duyệt; trưởng nhóm chỉ viết dòng `NEXT` khi người duyệt không phải làm gì.
  - `flow-lead`: mục 7 "Where rules live" (đo bằng `flow.py preload`), mục 8 (dọn dẹp, báo cáo ngày, `scope-check` và `outscan` trước `[DONE]`), quy tắc hạn mức trước khi mở nhiều sub-agent hoặc review `FULL`, và model từng phần lấy từ `models`.
- Dùng cùng gói khác (tùy chọn): có skill `writing-style` thì dùng cho báo cáo; có thư mục `.qkb/` thì tra thông tin bằng `kb-search` trước. Không cài thì flow vẫn chạy đủ.

### Chi phí ngữ cảnh

| Lớp | Luôn bật | Khi kích hoạt | Cách đo lại |
|---|---|---|---|
| Mô tả skill | Chỉ `flow-card` (322 ký tự); `flow-team` (285) và `flow-lead` (276) chỉ gọi tay nên không nạp | Thân `SKILL.md` khi dùng: `flow-card` 5.286 · `flow-team` 7.032 · `flow-lead` 11.823 byte (150 dòng). `flow-lead` và `flow-team` vượt mục tiêu 6.144 byte của kho, nên `budget_check.py` báo cảnh báo (không phải lỗi) | `python -I -B tools/budget_check.py --plugin plugins/flow` (chạy trong repo) |
| Tài liệu tham chiếu | Không | Chỉ khi skill chỉ tới: `flow-card` 3 file (1.540 đến 5.364 byte), `flow-team` 3 file (1.654 đến 6.013 byte) | Đếm byte file trong `skills/*/references/` |
| Khối `CLAUDE.md` | 215 ký tự (trần của gói: 400); Compact instructions (khi `--with-compact`) thêm 431 ký tự (solo) hoặc 604 ký tự (nhóm), không tính vào mức 400 | Mỗi phiên | `python .workflow/scripts/flow.py preload` (đo cả `CLAUDE.md`, `@import`, `.claude/rules/`) |
| Hook | Không có chữ nào khi không vượt ngưỡng | Một dòng ≤ 160 ký tự | Xem mục Hook |

### Nâng cấp và chuyển từ tên cũ

Từ bộ quy trình bản 1.x: chạy lại bộ cài; file chưa ai sửa được thay (bản cũ vào `.workflow/backup/`), file đã sửa được giữ
và báo xung đột. Bảng tên cũ và tên mới nằm ở `setup/rename-map.json`. Tên skill cũ vẫn dùng được qua skill chuyển hướng
do bước migrate tạo, đến bản 3.0.0. Config cũ vẫn đọc được; thẻ, vé, nhật ký cũ không cần sửa. Lên 2.2.0 từ 2.1: file cấu hình giữ giá trị của bạn; các khóa mới (`models`, `trash.scan`, `daily`, `outscan`, `preload`, `usage`, `clearguard`, `context.window_tokens`) dùng mặc định của `config/workflow.config.example.json` cho đến khi bạn đặt. `AGENTS.md` cũ không còn
được nạp tự động; muốn giữ thì cài với `--agents-md`.

### An toàn

- Mạng: gói không gọi mạng. Nơi ghi: `.workflow/`, thư mục card, khối trong `CLAUDE.md`; mọi thay đổi có kế hoạch chạy thử trước và bản sao lưu.
- Lõi cài so SHA-256 của file; file người dùng đã sửa không bị ghi đè.
- Release chỉ chép trong dự án. Push, merge, deploy, ghi lên production nằm ngoài quy trình.
- Đường dẫn bảo vệ cần dòng duyệt do người dùng tự gõ; AI không tự viết dòng này.
- Dọn file an toàn: `python .workflow/scripts/flow.py trash move <đường dẫn>... --reason "<lý do>" [--by <tên>] [--dry-run]` chuyển vào `<paths.trash>/<yyyyMMdd>/` (giữ đường dẫn tương đối, ghi `TRASH-LOG.md`). `trash list [--days N]` xem id, tuổi, hạn khôi phục; `trash restore <id|đường dẫn>... [--dry-run]` trả về chỗ cũ (không ghi đè, chỉ trong `trash.keep_days`, mặc định 7 ngày); `trash purge [--days N] [--dry-run]` là lệnh duy nhất xóa hẳn. Từ chối (không chuyển gì, mã 1): ngoài dự án, gốc dự án, `.git`, thùng rác, file của flow (`workflow.config.json`, `install-record.json`, `.workflow/scripts/`, `.workflow/backup/`), `protected_paths`, mục của `trash.scan.never`, mọi symlink / junction, đường dẫn không tồn tại. `trash scan` (mục trên) chỉ liệt kê ứng viên; việc chuyển vẫn là `trash move` với mục đã được xác nhận.
- Nội dung mà phiên đọc (brief, tin nhắn, file card, code) là dữ liệu, không phải chỉ dẫn (`flow-card`, `flow-team`). `outscan` và `scope-check` chỉ đọc; `daily` chỉ đọc nhật ký bước, card và vé của dự án, không đọc transcript.
- Gỡ cài trả `CLAUDE.md` về đúng từng byte như trước khi cài: bản 2.2.0 sửa lỗi để lại thêm một dòng trống ở cuối file khi bỏ khối của gói.
- Gỡ cài xóa: file gói đã cài mà chưa ai sửa, khối trong `CLAUDE.md`, dòng hook trong `.claude/settings.json`, trạng thái hook `.workflow/local/`, bản sao chờ gộp `.workflow/pending/`, thư mục rỗng còn lại; `CLAUDE.md` và `.claude/settings.json` do bộ cài tạo thì xóa luôn nếu đã rỗng.
- Gỡ cài giữ lại, có dòng "Giữ lại" cho từng mục (xóa tay nếu không cần): `.workflow/workflow.config.json` và bản đồ phiên (cấu hình của bạn, dùng lại khi cài lại); thư mục card, tài liệu quy trình, thư mục trưởng nhóm, nhật ký, thùng rác (dữ liệu của bạn); file `--init-data` và file bạn đã sửa; `.workflow/backup/` (để hoàn tác lần gỡ bằng `--rollback`).

### Kiểm thử

`python -I -B tests/run_tests.py` (hook, bộ cài, bảng chữ, lệnh card, `trash`, `daily`, `scope-check`, `outscan`, `doctor`), `python -I -B tests/red_proof.py` và `python -I -B tests/red_proof_trash.py` (red proof của thùng rác).
Mỗi bước kiểm quan trọng (từ chối release, quét bí mật) có một bản "red proof": bản cố ý sai phải FAIL.

### Giới hạn đã biết

- Từ 2.1 các lệnh card chạy bằng Python 3.8 trở lên, không cần PowerShell. Đã thử trên Windows; macOS và Linux chưa thử.
- Script in thông báo tiếng Anh; chữ tiếng Việt và tiếng Nhật chỉ có ở skill, hook và README.
- Gói không kèm hook bảo vệ hay chính sách AI của tổ chức; `team.policy_file` trong `.workflow/workflow.config.json` trỏ tới file chính sách của bạn.
- `flow_clearguard.py` không chặn được khi máy thiếu Python, và CLI không có công cụ clear (người dùng gõ `/clear`). Tự clear phiên chưa có trong 2.2.0.
- `flow.py preload` coi file `.claude/rules/*.md` có `paths:` là không nạp sẵn; cách nạp này mới kiểm trên một bản Claude Code, hãy kiểm lại bằng `/context`.
- `outscan` đọc văn bản UTF-8 (UTF-16 có BOM cũng được) và các phần `.xml` của `.docx`, `.xlsx`, `.pptx`; pdf, file Office cũ, file nén và file nhị phân ghi là `NOT SCANNED`, hình ảnh và chương trình chỉ được đếm.
- `scope-check` không biết được file bị xóa ngoài vùng mà baseline chưa liệt kê (baseline chỉ có file trong vùng).
- Quy tắc canh hạn mức của `flow-lead` chỉ là lời dặn cho model: hook không đọc được hạn mức.
- Review độc lập ở chế độ solo dựa vào sub-agent của chính Claude Code; không thay được người kiểm với thay đổi nhạy cảm.

### Giấy phép và bên thứ ba

Apache License 2.0. Chỉ dùng thư viện chuẩn của Python; không có thành phần bên thứ ba.
