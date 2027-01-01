Tiếng Việt · [English](details.en.md)

# flow: chi tiết kỹ thuật

Trang này giữ phần chi tiết của [README gói](../README.md): cài bằng thư mục, nơi ghi, cấu hình đầy đủ, hook, các lệnh quanh card, chế độ `multi`, nâng cấp, an toàn, kiểm thử và giới hạn. Đường dẫn tính từ thư mục gói (`plugins/q-flow/`), trừ khi ghi rõ là trong dự án.

## Cài, cập nhật, gỡ: thêm chi tiết

- Cập nhật: `/plugin marketplace update qkit`, hoặc bật tự cập nhật cho `qkit` trong `/plugin` (mặc định tắt).
- Đưa cấu hình và khối `CLAUDE.md` vào dự án: `q setup plugin flow --target <thư mục dự án>` để xem kế hoạch, rồi thêm `--apply` để ghi. Thêm `--init-data` để tạo thư mục card mẫu. Thêm `--folder` để cài bằng thư mục, không qua marketplace.
- Chọn một trong hai: plugin, hoặc `--folder` (chép skill vào `.claude/skills/`, chép chương trình `q` vào `.claude/qkit/bin/`, thêm dòng hook vào `.claude/settings.json`). Bật plugin rồi cài thêm `--folder` thì hook ngữ cảnh được đăng ký hai lần và câu nhắc có thể in hai lần.
- Cần: Claude Code trên Windows x64 hoặc Linux x64 và chương trình `q` (đi cùng gói `q-core`). Python 3 trên PATH chỉ cần khi vùng của card có `test_*.py`: `q` vẫn dùng Python để chạy các file này. Máy không có Python thì gate FAIL; khi đó khai lệnh test ở `gate.tests`.
- Gỡ khỏi dự án: `q setup plugin flow --target <thư mục dự án> --uninstall --apply`, bỏ `--apply` để chạy thử. Thư mục card, nhật ký và cấu hình được giữ lại, mỗi mục giữ lại có một dòng "Giữ lại" khi gỡ (chi tiết: mục An toàn).
- Thử nhanh: tạo card mẫu theo [ví dụ](demo.vi.md); `release` từ chối khi thiếu biên nhận gate là dấu hiệu các bước kiểm đang chạy. Sơ đồ quy trình solo và `multi`: [process.vi.md](process.vi.md).

Dành cho AI khi được giao cài gói này:

1. Chạy thử `q setup plugin flow --target <thư mục dự án>` (không ghi gì), đọc kế hoạch: file sẽ ghi, xung đột, phần gộp.
2. Trình người dùng kế hoạch, kể cả việc tạo mới `CLAUDE.md` hoặc `.claude/settings.json` nếu dự án chưa có, rồi hỏi có cài không.
3. Chỉ khi người dùng đồng ý mới chạy lại với `--apply`. Không tự sửa `CLAUDE.md`, `AGENTS.md`, `.claude/settings.json` đã có ngoài khối của gói; không cài thêm gói nào khác.

Bản 2.2.0 thêm bốn lệnh cho việc quanh card (dọn dẹp, báo cáo ngày, kiểm phạm vi, quét đầu ra; mục "Dọn dẹp, báo cáo ngày, kiểm phạm vi và quét đầu ra" bên dưới), quy tắc ghi lựa chọn tự quyết, mức QA và độ dài báo cáo gọn hơn. Bản 4.0.0 gộp các quy tắc nhóm vào skill `q-flow:tasks` (mục "Chế độ solo / multi").

## Cài vào đâu

| Nơi ghi | Nội dung | Khi nào |
|---|---|---|
| `.workflow/workflow.config.json` | Cấu hình (mục sau); file có sẵn thì giữ giá trị, thêm khóa còn thiếu | Cài |
| `.workflow/models.json`, `.workflow/prices.json`, `.workflow/agents/agent.json` | Bảng model theo tầng, bảng giá và mẫu agent cho `q flow ma-run` | Cài |
| `.workflow/install-record.json`, `.workflow/backup/` | Bản ghi cài và bản sao lưu file bị thay | Cài |
| Khối trong `CLAUDE.md` | Đoạn ngắn trỏ tới skill `q-flow:card` (không nạp `AGENTS.md`); thêm mục Compact instructions (bản solo hoặc `multi`, `templates/compact-instructions.md`) khi `--with-compact`, bỏ đi khi `--no-compact` | Cài |
| `<paths.cards>/_TEMPLATE/`, `README.md` | Khuôn card | `--init-data`, không bao giờ ghi đè |
| `.claude/qkit/bin/` | Chương trình `q` mà các dòng hook của dự án gọi tới. Script Python của bản 3.x trong `.workflow/scripts/`, `.workflow/hooks/` được gỡ khi cập nhật (có sao lưu; file bạn đã sửa thì giữ) | `--folder`, `--turnlog` hoặc `--donewatch` |
| `AGENTS.md` | Bản đầy đủ quy tắc cho công cụ AI khác | `--agents-md` |
| Thư mục `lead/`, `ROLES.md`, `NAMES.md`, `POLICY.md`, `roles/` | Khuôn cho chế độ `multi` (nhãn bước của card vẫn dùng `ROLES.md`) | `--init-data --mode multi` |
| `.claude/skills/flow-*`, dòng hook trong `.claude/settings.json` | Cài thư mục: skill (chế độ `multi`: thêm `q-flow:tasks`, thư mục `flow-tasks`) và hook | `--folder` |
| `<daily.folder>/<ngày>.md` (mặc định `.workflow/reports/daily/`) | Báo cáo ngày | `q flow daily --apply` |
| `.workflow/local/outscan-words.txt` (đường dẫn đặt ở `outscan.words_file`) | Danh sách từ riêng cho `q flow outscan`; gói không tạo sẵn, bạn tự tạo khi cần | Bạn tạo |

## Cấu hình

`.workflow/workflow.config.json` (schema 3, từ Q Kit 4.0.0; cấu hình schema 1 hoặc 2 được bộ cài chuyển, xem mục Nâng cấp). Khóa chung `mode`, `language`, `approver` còn đọc được từ `.qkit.json` (tên cũ `.ai-skills.json` vẫn đọc khi chưa có file mới).

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo` hoặc `multi`; giá trị cũ `team` được bộ cài đổi thành `multi` |
| `language` | `auto` | Ngôn ngữ trả lời |
| `approver` | `owner` | Tên người duyệt, dùng trong dòng duyệt của card |
| `paths.*` | `docs/cards`, `docs/process`, `docs/process/roles`, `lead`, `.workflow/scripts`, `.workflow/log`, `.workflow/trash` | Nơi đặt card, tài liệu quy trình, tài liệu nhãn bước, thư mục `lead/`, script cũ (khóa giữ lại để config 3.x vẫn đọc được), nhật ký, thùng rác (`paths.tasks` để trống: việc nằm ở `tasks.dir`) |
| `zones.mode` | `in-place` | `in-place`: vùng là đường dẫn thật; `task-folder`: vùng nằm trong thư mục việc |
| `solo.review` | `subagent` | Cách review ở chế độ solo |
| `gate.hosts` / `gate.tests` | `["python"]` / `[]` | Nơi chạy test: `test_*.py` chạy bằng Python; `ps7` / `ps5` chỉ cho file `*.Tests.ps1` cũ. Lệnh test khai thêm (`name`, `run`, `cwd`, `timeout_s`) |
| `release.apply` | `true` | Với `task-folder`: chép vùng sang đích khi release |
| `protected_paths` | `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.workflow/scripts/`, `.workflow/workflow.config.json`, `.github/workflows/`, `hooks/`, `migrations/` | Đổi các đường dẫn này cần dòng duyệt của người duyệt |
| `context.*` | bật; 200.000 / 500.000 | Ngưỡng nhắc ngữ cảnh (`warn_tokens`, `strong_tokens`); `warn_tokens` cũng là mốc duy nhất mà `task claim` dùng để từ chối; `require_tokens` (mặc định `false`): `task claim` và `task takeover` chỉ nhận `--context unknown` khi có `--reason`; hoặc theo phần trăm cửa sổ: `window_tokens` (cỡ cửa sổ, khác nhau theo model, vd 200000 hay 400000) cùng `warn_percent`, `strong_percent`; `compact_instructions` ghi lựa chọn `--with-compact` |
| `clearguard.enabled` | `false` | Bật hook `flow-clearguard`: công cụ clear của ứng dụng desktop chỉ clear được chính phiên gọi |
| `preload.*` | 26 / 30 / 40 (KB); số dòng 0 (tắt) | Ngưỡng của `q flow preload`: `CLAUDE.md` nên ≤ 26 KB, tối đa 30 KB; tổng phần nạp mỗi lượt tối đa 40 KB. Từ 3.1.0: `claude_md_max_lines`, `import_max_lines` (mọi file `@import`), `rule_max_lines` (mọi rule không có `paths:`) giới hạn số dòng từng file luôn đọc; `0` hoặc thiếu khóa = không kiểm, nên file cấu hình cũ chạy như trước; file vượt giới hạn làm `preload` FAIL và được nêu tên cùng số dòng |
| `usage.warn_percent` | 80 | Mức dùng 5 giờ / tuần mà từ đó `q-flow:tasks` dời việc hoặc dùng tầng model thấp hơn (chỉ là lời dặn cho model) |
| `tiers.*` | `default` `opus` · `table` `.workflow/models.json` · `max_age_days` 30 | Tầng model của việc (`fable`, `opus`, `sonnet`, `haiku`): `q-flow:tasks` lấy tên model từ file bảng, không từ trí nhớ. Tên model đổi theo thời gian, nên đổi ở file bảng chứ không đổi trong skill. Khóa `models.*` của schema 2 đã bỏ |
| `trash.keep_days` | 7 | Số ngày giữ trong thùng rác trước khi `trash purge` xóa được |
| `trash.scan.*` | `older_days` 14 · `temp_patterns` `*.tmp`, `_tmp*`, `~$*` · `extracted_dirs` `_extracted` · `task_folders` trống · `never` `[]` | Tham số của `q flow trash scan`. `task_folders` là mẫu đường dẫn (ví dụ `work/*/*`); để trống mà có `paths.tasks` thì dùng `<paths.tasks>/*/*`. `never` là danh sách đường dẫn mà scan không bao giờ đề xuất và `move` / `restore` từ chối. Mục không phải đường dẫn thường nằm dưới dự án (`.`, `..`, đường dẫn tuyệt đối, rỗng) là lỗi cấu hình: mọi lệnh move, restore và scan bị từ chối cho đến khi sửa |
| `daily.*` | `folder` `.workflow/reports/daily` · `exclude_sessions` `[]` · `task_prefixes` `[]` | Tham số của `q flow daily`: nơi ghi báo cáo, tên phiên bỏ qua, chỉ lấy card hoặc việc có mã bắt đầu bằng một tiền tố (để trống là lấy hết) |
| `outscan.*` | `words_file` `.workflow/local/outscan-words.txt` · `max_kb` 5120 | Tham số của `q flow outscan`: file danh sách từ riêng, cỡ file lớn nhất được quét (KB) |
| `turnlog.enabled` | `false` | Ghi giờ từng lượt (cần `--turnlog`) |
| `donewatch.enabled` | `false` | Chế độ `multi`: nhắc một lần khi `[DONE]` / `[BLOCKED]` gửi LEAD chỉ nằm trong lời trả lời (cần `--donewatch`) |
| `integrations.*` | `auto` | Dùng skill `q-write:edit` và `q-kb:search` nếu có |
| `environment.kind` | `local` | Nơi chạy: máy cục bộ hay dự án trên nhánh đám mây (xem `references/protocol.md` mục 6 của skill `tasks`) |
| `tasks.*` | `dir` `.workflow/tasks` · `lease_minutes` 120 · `max_active_per_worker` 1 · `max_active_total` 0 | Thư mục việc, hạn giữ (phút), số việc giữ cùng lúc của một phiên và của cả dự án (0 = không giới hạn). Thay cho `team.stale.accepted_hours` (giờ × 60) |
| `autonomy.level` | `standard` | `standard`: làm trong `write_set` không cần hỏi; `cautious`: hỏi trước mỗi lệnh có ghi. Bốn trường hợp bắt buộc hỏi áp dụng ở cả hai mức |
| `report.max_waiting_items` | 3 | Số mục tối đa chờ người duyệt trong `STATUS.md` |
| `write_set_templates` | `{}` | Mẫu `write_set` theo tên việc, thay cho `team.roles.<ROLE>.writes` |
| `limits.*`, `policy_file`, `shared_paths`, `shared_paths_except` | `start_file_kb` 10 · `rules_file_kb` 25 · trống · đường dẫn dùng chung của `docs/process/` | Cùng tên như trước, nay ở cấp trên cùng (trước nằm dưới `team.`). `start_file_kb` là ngưỡng của `STATUS.md`: vượt thì `task status` báo một dòng, dọn bằng `task archive` |
| `steplog.*` | `purge_enabled` `true` · `purge_days` 90 | Nhật ký bước (trước nằm dưới `team.steplog.`) |
| `api.*` | `enabled` `false` · `key_env` `ANTHROPIC_API_KEY` · `max_sessions` 1 · `max_session_hours` 1 | Chạy một việc qua API trả phí (`references/api-managed-agents.md` của skill `tasks`); tắt mặc định |

Khóa bỏ ở schema 3: `session_title`, `session_id`, `session_map_file`, `models.*`, `team.stale.sent_minutes`, giờ gom báo cáo và sprint, `publish_windows`. Phiên không còn vai, nên không có tên phiên hay bản đồ phiên để cấu hình. Bộ cài giữ giá trị cũ của bạn khi chuyển và liệt kê khóa nào đã chuyển, bỏ hoặc chưa rõ.

## Hook

| Sự kiện | Khi nào in | Số ký tự tối đa | Cách tắt |
|---|---|---|---|
| `UserPromptSubmit` (router `q-core`, mục `context`; cài thư mục: `flow-context`) | Khi ngữ cảnh vượt ngưỡng nhắc, rồi ngưỡng mạnh; mỗi mức một lần mỗi phiên; câu nhắc nói việc cần làm (hết việc dở: ghi lại rồi clear; còn việc dở: ghi lại rồi compact); ngoài ra im lặng | 200 | `context.enabled: false`, hoặc tắt khóa `context` trong `qkit.auto.json` |
| `PreToolUse` (`flow-clearguard`; cài thư mục: cùng hook ngữ cảnh) | Không in gì khi tắt (mặc định). Khi `clearguard.enabled: true`: chặn công cụ clear của ứng dụng desktop nếu `session_id` khác `"self"`, kèm một dòng lý do; không in mã phiên. File cấu hình có mà không đọc được (sai cú pháp JSON, sai mã hóa, không phải object) thì hook coi như bật | 160 | `clearguard.enabled: false` |
| `UserPromptSubmit`, `Stop`, `SubagentStop` (`flow-turnlog`, chỉ khi cài `--turnlog`) | Không in gì; ghi một dòng JSON mỗi sự kiện, không có nội dung lời nhắc | 0 | `turnlog.enabled: false` hoặc gỡ dòng hook |
| `Stop` (`flow-donewatch`, chỉ khi cài `--donewatch`, chế độ `multi`) | Im lặng khi tắt. Khi bật: phiên kết thúc lượt bằng `[DONE]` / `[BLOCKED]` gửi LEAD mà chưa gửi bằng công cụ nhắn tin thì bị giữ lại một lần với một dòng nhắc; không chặn lần hai; lỗi hoặc quá 2 giây thì im | 300 | `donewatch.enabled: false` hoặc gỡ dòng hook |

Hook không đi theo liên kết tượng trưng. Chỉ `flow-clearguard` có thể chặn, và chỉ khi được bật: đây là hook chặn duy nhất của bộ, chủ bộ đã đồng ý với điều kiện mặc định tắt. Hook này khai `"onFailure": "continue"` (Claude Code v2.1.295 trở lên): bản thân hook hỏng thì công cụ vẫn chạy. Thiếu chương trình `q` cũng vậy: hook im lặng và lệnh clear vẫn đi qua. `q doctor` (chỉ đọc) báo vì sao hook im lặng và kiểm file cấu hình.

Luồng cloud của Projects không chạy hook khai trong `.claude/settings.json` ([tài liệu Claude Code](https://code.claude.com/docs/en/claude-projects.md), xem ngày 22/12/2026). Vì vậy bản cài bằng thư mục (`--folder`, `--turnlog`, `--donewatch`) không có hook ở đó; muốn dùng thì mở luồng trên máy của bạn (Remote Control).

Nhật ký lượt (`<paths.process_log>/turns/`) có mã phiên. Bộ cài thêm `log/turns/` vào `.workflow/.gitignore`; nếu đổi `paths.process_log` ra ngoài `.workflow/` và repo công khai, hãy tự thêm thư mục đó vào `.gitignore`.

## Dọn dẹp, báo cáo ngày, kiểm phạm vi và quét đầu ra (2.2.0)

Năm lệnh, chạy từ gốc dự án: `q flow <lệnh>`. Kết quả mở đầu bằng một dòng tóm tắt, tối đa 40 dòng; `--out FILE` ghi danh sách đầy đủ vào file mới. Mã thoát 2 nghĩa là dùng sai lệnh hoặc cấu hình sai.

| Lệnh | Việc | Ghi chú |
|---|---|---|
| `trash scan [--days N] [--limit N] [--offset N] [--json] [--out FILE]` | Liệt kê ứng viên cần dọn: thư mục việc rỗng, thư mục `_extracted`, file tạm; chỉ lấy mục có thay đổi mới nhất bên trong đã quá `trash.scan.older_days` ngày (14) | Chỉ đọc, không chuyển gì; mã thoát 0 cả khi có ứng viên. In bảng tối đa 40 dòng và lệnh `trash move ... --dry-run` tương ứng; chỉ chuyển các mục người duyệt đã xác nhận. Mỗi ứng viên qua cùng quy tắc từ chối của `trash move`, không đi theo liên kết, không vào `.git`, thùng rác và thư mục của `zones.ignore`. `--out` chỉ ghi vào file mới, hoặc file danh sách do chính scan đã ghi, nằm trong dự án |
| `daily [--date yyyy-MM-dd] [--json] [--out FILE] [--apply]` | Báo cáo một ngày, lấy từ nhật ký bước, card và vé của dự án | Không bao giờ đọc transcript. Mặc định chạy thử; `--apply` ghi `<daily.folder>/<ngày>.md` |
| `scope-check <card> [--since YYYY-MM-DDTHH:MM] [--ignored] [--json] [--out FILE]` | Liệt kê file đổi từ lúc card bắt đầu (giờ của `baseline.manifest`) mà nằm ngoài vùng của card | Chỉ đọc; mã thoát 1 khi có file ngoài vùng. Bỏ qua file do Q Kit tự ghi (thư mục việc, `STATUS.md`, `status.json`, `PROGRESS.md`…), nên dòng nào in ra cũng cần xem. Trong dự án git, file mà git bỏ qua (`target/`, `node_modules/`) chỉ được đếm ở một dòng, `--ignored` liệt kê; file đó vẫn hiện nếu có trong baseline, là đường dẫn bảo vệ hoặc được nêu trong `CARD.md`; file git đang theo dõi thì luôn hiện. Phiên khác có thể ghi song song, nên danh sách dùng để kiểm việc của mình, không chứng minh ai đã ghi file |
| `skills [FILE...] [--runs] [--json]` | Kiểm tên skill trong kế hoạch, lời giao việc: tên không có thật thì thoát 1. `--runs` đếm skill mà sub-agent đã mở, từ `.workflow/local/agent-runs.jsonl` | Chỉ đọc |
| `outscan <đường dẫn>... [--json] [--out FILE]` | Quét file đầu ra trước `[DONE]` hoặc trước khi gửi ra ngoài: bí mật (cùng quy tắc với gate) và từ trong danh sách riêng | In file, dòng và mã, không bao giờ in giá trị đã khớp; mã thoát 1 khi có phát hiện. File quá `outscan.max_kb` hoặc loại không đọc được ghi là `NOT SCANNED`. Không có file `outscan.words_file` thì bỏ phần quét từ và nói rõ trong tóm tắt |

Danh sách từ riêng của `outscan` là file văn bản, mỗi dòng một từ, dòng bắt đầu bằng `#` là chú thích. Từ chỉ gồm ký tự ASCII khớp theo nguyên từ, từ khác khớp theo chuỗi con; không phân biệt hoa thường.

## Kiểm kế hoạch và bảng vấn đề

Hai lệnh của skill `q-flow:plan`, chỉ đọc file CSV (UTF-8, Shift_JIS; dấu phẩy, chấm phẩy hoặc tab). Tên cột tiếng Việt, Anh, Nhật thường gặp được nhận; cột khác chỉ ra bằng `--col task=Hạng mục`. Tối đa 40 dòng, `--all` in hết, `--json` cho chương trình. Mã thoát 0 không có FAIL, 1 có FAIL, 2 dùng sai hoặc không đọc được file.

Thiếu một dấu nháy (`"`) thì các dòng sau bị nuốt vào một ô: lệnh dừng với mã 2 và nêu dòng có dấu nháy mở. Ô ngày là một ngày, có thể kèm thứ hoặc giờ; chữ khác đi sau (`2027-01-05 → 2027-01-30`) thì ô đó không phải ngày.

`q flow plan-check KE-HOACH.csv [--holidays [AI=]FILE]… [--country "VN=An,Chi;JP=Sato"] [--capacity "An=0.5"] [--deadline NGÀY]`

| Mã | FAIL | CHECK |
|---|---|---|
| PL01, PL02, PL03 | Mã trùng; việc cha hoặc việc trước không có; vòng lặp (in ra vòng) | |
| PL04 | Bắt đầu trước khi việc trước xong | Bắt đầu đúng ngày việc trước xong, cả hai đều trọn ngày |
| PL05, PL12 | Tổng khác tổng việc con; ngày của việc cha hẹp hơn việc con | Ngày của việc cha rộng hơn việc con |
| PL06 | Không có người làm hoặc không có công | Không có sản phẩm giao |
| PL07, PL08 | Xong trước khi bắt đầu; công không vừa số ngày | Chưa biết số người của một đội |
| PL09 | Trong một khoảng ngày, việc của một người nhiều hơn số ngày họ có, xếp kiểu gì cũng không vừa | Vượt mức trong một tuần khi rải đều công |
| PL10 | Bắt đầu hoặc xong vào ngày nghỉ trong file | Bắt đầu hoặc xong vào thứ bảy, chủ nhật |
| PL11, PL13, PL17 | Ô không đọc được; xong sau `--deadline`; công nằm ngoài khoảng thấp, cao của chính nó | |
| PL14, PL15, PL16 | | Phần chưa kiểm và lý do; mã mà Excel sẽ đổi; việc trễ so với `--today` |

Đường găng và độ trễ cho phép tính theo lịch của từng người, mặc định coi một người làm lần lượt các việc của mình; `--links-only` chỉ theo liên kết. Đường găng dài hơn 25 việc chỉ in phần đầu và phần cuối; `--all` và `--json` có đủ.

Ngày nghỉ không có sẵn trong chương trình: thiếu file thì có dòng PL14. Một dòng có thể gồm nhiều ngày: thêm cột ngày cuối (`Đến ngày`, `until`, `終了日`) hoặc ghi `2027-02-05 - 2027-02-11` trong một ô. Tên nước trong `--country` viết giống trong file; nước không có ngày nghỉ nào trong file được nêu ở PL14.

Có cột mã cha thì ô trống nghĩa là việc cấp trên cùng; không có cột đó thì 1.2 nằm dưới 1. Công phải tính bằng ngày: cột ghi giờ, tháng hoặc điểm (`Effort (hrs)`, `工数[h]`) bị từ chối, mã thoát 2.

`q flow raid-check TUAN-NAY.csv [--prev TUAN-TRUOC.csv] [--today NGÀY] [--stale-days 14]`

| Mã | FAIL | CHECK |
|---|---|---|
| RC01 | Dòng đang mở biến mất hoặc đổi mã | Dòng đã đóng biến mất |
| RC02, RC03, RC04, RC05 | | Hạn bị dời (từ, đến); quá hạn; lâu không cập nhật; mở lại |
| RC06 | Đóng trong tuần này mà không có kết quả | Đóng từ trước mà không có kết quả |
| RC07 | | Đang mở mà thiếu người hoặc hạn: hỏi, không tự điền |
| RC08, RC09 | Mã trùng; ô hoặc dòng không đọc được | |
| RC10, RC11, RC12, RC13 | | Trạng thái lạ; dòng đổi mà ngày cập nhật không đổi; phần chưa kiểm; nội dung mục bị đổi |

Một mục chỉ được coi là đã đóng khi cả ô trạng thái là một từ đã biết (`đóng`, `đã xong`, `closed`, `完了`, `対応済`…). `連絡済` (đã báo) không phải: từ lạ tính là đang mở và được nêu ở RC10; `--closed 連絡済` nhận thêm từ. Ô hoặc dòng không đọc được trong file tuần trước được nêu ở RC12.

Đã đối chiếu: đường găng và độ trễ của 400 kế hoạch ngẫu nhiên với một chương trình viết riêng, không lệch; 90 kế hoạch đúng (54 đến 147 dòng, ba thứ tiếng) không có dòng báo nhầm; 10 loại lỗi cài vào mỗi kế hoạch đều được tìm ra. Đây là dữ liệu tạo ra để thử, không phải kế hoạch thật.

## Chế độ solo / multi, dùng cùng gói khác

- `solo` (mặc định): `/q-flow:card`; nhãn bước `SOLO`; review bằng sub-agent chỉ đọc; vùng làm tại chỗ.
- `multi`: thêm `/q-flow:tasks`. Nhiều phiên không chia vai: phiên nào cũng có thể tạo, nhận, làm, dừng hoặc tiếp quản một việc. Mỗi việc là một thư mục `.workflow/tasks/<ID>/` (`TASK.json`, `CLAIM.json`, `SUBMIT.json`, `RESULT.json`, `STOP.json`, `DECISIONS.json`), mỗi file một người ghi. Khóa nhận việc chỉ có tác dụng giữa các phiên dùng chung một `.workflow/`; phiên cloud và worktree xem `references/protocol.md` mục 6. Khi nào nên dùng tính năng có sẵn của Claude Code: [README skill `tasks`](../skills/tasks/README.md), mục 2. Đổi bằng `mode: multi` (hoặc `--mode multi`); `--init-data --mode multi` tạo thêm khuôn.
- Luồng card (`q-flow:card`) không đổi ở `multi`. Nhãn `LEAD`, `BUILD`, `REVIEW`, `DOCS`, `OPS`, `SOLO` của card là nhãn bước, không phải vai của phiên.
- Bản 4.0.0 gỡ skill `q-flow:team` và `q-flow:lead` (giao thức nhiều phiên theo vai) và thay bằng `q-flow:tasks`. Các quy tắc đã có từ 2.2.0 nay nằm trong skill mới:
  - Lựa chọn tự quyết (`skills/tasks/SKILL.md` mục 2): chỉ dừng và hỏi người duyệt khi một bước không hoàn tác được, đụng bảo mật hoặc dữ liệu nhạy cảm, tác động ra ngoài `write_set`, hoặc kế hoạch đã hỏng. Mọi quyết định khác ghi một dòng `CHOICE-n` (`--choice "<việc> | <lý do> | <hoàn tác>"`) và vào bảng quyết định: `task decide <ID>` liệt kê, `task decide <ID> CHOICE-n accept|reject` ghi từng cái. `task decide <ID> --all accept|reject` ghi một lượt cho mọi lựa chọn chưa quyết của một việc `DONE`: lựa chọn đã quyết giữ nguyên, không dùng chung với `CHOICE-n`, `reject` in cách hoàn tác của từng cái.
  - Mức kiểm (`check_level`, `references/coordination.md` mục 2): `none`, `light`, `full`. Việc nội bộ chỉ có tối đa một vòng `light`, không chia cho nhiều sub-agent; mọi phát hiện vào một vòng sửa; sau hai vòng cho cùng một vấn đề thì việc thành `HARD`; kiểm quan trọng cần red proof.
  - Độ dài báo cáo (mục 4 của `coordination.md`): `[DONE]` tối đa 2 dòng, câu hỏi có lựa chọn tối đa 4 dòng, một bảng ngắn cho người duyệt, kết thúc bằng khối `NEXT`.
  - Quy tắc hạn mức (mục 6): xem mức dùng 5 giờ và tuần trước khi mở nhiều sub-agent hoặc kiểm `full`; model từng việc lấy từ `tiers` (`task tier <ID>`).
  - Dọn dẹp, báo cáo ngày, `scope-check` và `outscan` trước `[DONE]` (mục 7); mức nạp sẵn đo bằng `q flow preload`.
- Dùng cùng gói khác (tùy chọn): có skill `q-write:edit` thì dùng cho báo cáo; có thư mục `.qkb/` thì tra thông tin bằng `q-kb:search` trước. Không cài thì flow vẫn chạy đủ.

## Chi phí ngữ cảnh

| Lớp | Luôn bật | Khi kích hoạt | Cách đo lại |
|---|---|---|---|
| Mô tả skill | Chỉ `q-flow:card` (296 ký tự); `q-flow:tasks`, `q-flow:require`, `q-flow:plan` chỉ gọi tay nên không nạp | Thân `SKILL.md` khi dùng: `q-flow:card` 6.158 · `q-flow:tasks` 6.555 · `q-flow:require` 6.491 · `q-flow:plan` 6.141 byte; mục tiêu của kho là 6.144 byte | `qdev budget-check --plugin plugins/q-flow` (chạy trong repo) |
| Tài liệu tham chiếu | Không | Chỉ khi skill chỉ tới: `q-flow:card` 4 file (1.320 đến 7.635 byte), `q-flow:tasks` 4 file (3.749 đến 8.191 byte) | Đếm byte file trong `skills/*/references/` |
| Khối `CLAUDE.md` | 277 ký tự (trần của gói: 400); Compact instructions (khi `--with-compact`) thêm 431 ký tự (solo) hoặc 692 ký tự (`multi`), không tính vào mức 400 | Mỗi phiên | `q flow preload` (đo cả `CLAUDE.md`, `@import`, `.claude/rules/`) |
| Hook | Không có chữ nào khi không vượt ngưỡng | Một dòng: ≤ 200 ký tự (router `q-core`), ≤ 160 ký tự (`flow-clearguard`) | Xem mục Hook |

## Nâng cấp và chuyển từ tên cũ

Từ bộ quy trình bản 1.x: chạy lại bộ cài; file chưa ai sửa được thay (bản cũ vào `.workflow/backup/`), file đã sửa được giữ
và báo xung đột. Bảng tên cũ và tên mới nằm ở `shared/rename-map.json`. Tên skill cũ vẫn dùng được qua skill chuyển hướng
do bước migrate tạo, đến bản 3.0.0. Config cũ vẫn đọc được; thẻ, vé, nhật ký cũ không cần sửa. Lên 4.0.0 từ 3.x: bộ cài chuyển `.workflow/workflow.config.json` sang schema 3 (chỉ phần cấu hình: `q setup plugin flow --target <thư mục dự án> --migrate-only`, thêm `--apply` để ghi; bản cũ được sao lưu). `mode: team` thành `multi`; `team.roles.<ROLE>.writes` thành `write_set_templates.<role>`; `team.stale.accepted_hours` thành `tasks.lease_minutes` (giờ × 60); `team.report.max_waiting_items` thành `report.max_waiting_items`; `team.limits.*`, `team.policy_file`, `team.shared_paths` và `team.shared_paths_except` lên cấp trên cùng; `team.steplog.*` thành `steplog.*`. Khóa không còn nghĩa bị bỏ và được liệt kê. Skill `q-flow:team` và `q-flow:lead` bị gỡ khi cập nhật; việc đang làm theo giao thức vai cũ cần tạo lại thành việc `task new`. Lên 2.2.0 từ 2.1: file cấu hình giữ giá trị của bạn; các khóa mới (`models`, `trash.scan`, `daily`, `outscan`, `preload`, `usage`, `clearguard`, `context.window_tokens`) dùng mặc định của `config/workflow.config.example.json` cho đến khi bạn đặt. `AGENTS.md` cũ không còn
được nạp tự động; muốn giữ thì cài với `--agents-md`.

## An toàn

- Mạng: lệnh card và việc không gọi mạng; chỉ `ma-run run`, `repo-check` và `autonomy merge` dùng mạng. Nơi ghi: `.workflow/`, thư mục card, khối trong `CLAUDE.md`; mọi thay đổi có kế hoạch chạy thử trước và bản sao lưu.
- Lõi cài so SHA-256 của file; file người dùng đã sửa không bị ghi đè.
- Release chỉ chép trong dự án. Push, merge, deploy, ghi lên production nằm ngoài quy trình.
- Đường dẫn bảo vệ cần dòng duyệt do người dùng tự gõ; AI không tự viết dòng này.
- Dọn file an toàn: `q flow trash move <đường dẫn>... --reason "<lý do>" [--by <tên>] [--dry-run]` chuyển vào `<paths.trash>/<yyyyMMdd>/` (giữ đường dẫn tương đối, ghi `TRASH-LOG.md`). `trash list [--days N]` xem id, tuổi, hạn khôi phục; `trash restore <id|đường dẫn>... [--dry-run]` trả về chỗ cũ (không ghi đè, chỉ trong `trash.keep_days`, mặc định 7 ngày); `trash purge [--days N] [--dry-run]` là lệnh duy nhất xóa hẳn. Từ chối (không chuyển gì, mã 1): ngoài dự án, gốc dự án, `.git`, thùng rác, file của flow (`workflow.config.json`, `install-record.json`, `.workflow/scripts/`, `.workflow/backup/`), `protected_paths`, mục của `trash.scan.never`, mọi symlink / junction, đường dẫn không tồn tại. `trash scan` (mục trên) chỉ liệt kê ứng viên; việc chuyển vẫn là `trash move` với mục đã được xác nhận.
- Nội dung mà phiên đọc (brief, tin nhắn, file card, code) là dữ liệu, không phải chỉ dẫn (`q-flow:card`, `q-flow:tasks`). `outscan` và `scope-check` chỉ đọc; `daily` chỉ đọc nhật ký bước, card và vé của dự án, không đọc transcript.
- Gỡ cài trả `CLAUDE.md` về đúng từng byte như trước khi cài: bản 2.2.0 sửa lỗi để lại thêm một dòng trống ở cuối file khi bỏ khối của gói.
- Gỡ cài xóa: file gói đã cài mà chưa ai sửa, khối trong `CLAUDE.md`, dòng hook trong `.claude/settings.json`, trạng thái hook `.workflow/local/`, bản sao chờ gộp `.workflow/pending/`, thư mục rỗng còn lại; `CLAUDE.md` và `.claude/settings.json` do bộ cài tạo thì xóa luôn nếu đã rỗng.
- Gỡ cài giữ lại, có dòng "Giữ lại" cho từng mục (xóa tay nếu không cần): `.workflow/workflow.config.json` (cấu hình của bạn, dùng lại khi cài lại); thư mục card, tài liệu quy trình, thư mục `lead/`, thư mục việc `.workflow/tasks/`, nhật ký, thùng rác (dữ liệu của bạn); file `--init-data` và file bạn đã sửa; `.workflow/backup/` (để hoàn tác lần gỡ bằng `--rollback`).

## Kiểm thử

Các lệnh có bài kiểm tra trong repo: `rust/crates/qflow` (lệnh card và việc), `rust/crates/qhook` (hook), `rust/crates/qsetup` (bộ cài).
Mỗi bước kiểm quan trọng (từ chối release, quét bí mật) có một bản "red proof": bản cố ý sai phải FAIL.

## Giới hạn đã biết

- Q Kit chỉ chạy trên Windows x64 và Linux x64; máy macOS ở lại 3.1.0.
- `q` in thông báo tiếng Anh; chữ tiếng Việt và tiếng Nhật chỉ có ở skill, hook và README.
- Gói không kèm hook bảo vệ hay chính sách AI của tổ chức; `policy_file` trong `.workflow/workflow.config.json` trỏ tới file chính sách của bạn.
- `flow-clearguard` không chặn được khi thiếu chương trình `q`, và CLI không có công cụ clear (người dùng gõ `/clear`). Tự clear phiên chưa có trong 2.2.0.
- `q flow preload` coi file `.claude/rules/*.md` có `paths:` là không nạp sẵn; cách nạp này mới kiểm trên một bản Claude Code, hãy kiểm lại bằng `/context`.
- `outscan` đọc văn bản UTF-8 (UTF-16 có BOM cũng được), Shift_JIS, EUC-JP, ISO-2022-JP và các phần `.xml` của `.docx`, `.xlsx`, `.pptx`; pdf, file Office cũ, file nén và file nhị phân ghi là `NOT SCANNED`, hình ảnh và chương trình chỉ được đếm.
- Báo cáo review do phiên ghi ra. `ticket done` từ chối báo cáo trái với PASS hoặc không có `file:line`, nhưng không biết người review có đọc code thật không.
- `scope-check` không biết được file bị xóa ngoài vùng mà baseline chưa liệt kê (baseline chỉ có file trong vùng).
- Quy tắc canh hạn mức của `q-flow:tasks` chỉ là lời dặn cho model: hook không đọc được hạn mức.
- `q` không biết ai đã gõ dòng duyệt trong card: với dự án GitHub, hãy bật branch protection.
- Nhận việc qua đẩy nhánh đã thử với bản clone và worktree trên máy, chưa thử từ phiên cloud với GitHub thật.
- Review độc lập ở chế độ solo dựa vào sub-agent của chính Claude Code; không thay được người kiểm với thay đổi nhạy cảm.

## Giấy phép và bên thứ ba

Apache License 2.0. Gói không kèm mã của bên thứ ba. Skill `require` lấy ý (không chép câu nào) từ `feature-forge` trong claude-skills 0.7.1 của Jeffallan (MIT, https://github.com/jeffallan/claude-skills): phỏng vấn trước khi viết, hai góc nhìn, câu EARS, bảng lỗi.
