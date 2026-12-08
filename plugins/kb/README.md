Tiếng Việt · [English](README.en.md)

# kb: tri thức dự án thành trang có nguồn, tra nhanh, ghi có kiểm

Phiên bản 2.2.0 · Apache License 2.0 · Một trong 6 gói độc lập của repo này. Tổng quan cả bộ: README.md ở gốc repo, hoặc README đi kèm các file zip.

## Phần 1. Đọc nhanh (cho mọi người)

### Gói này giúp gì

Những gì dự án đã biết (đặc tả, quyết định, thuật ngữ, ghi chú về code) được ghi thành các trang văn bản trong thư mục `kb/`.
Khi bạn hỏi, Claude tra chỉ mục trước rồi trả lời kèm trang nguồn; KB không có thì nói không có, không đoán. Công cụ chỉ mục trả kết quả tra dạng tóm tắt trước (mỗi kết quả một dòng, kèm các dòng `next:` ghi lệnh cần chạy tiếp), nên câu trả lời đọc ít văn bản hơn.
Khi có tài liệu mới, một lệnh nạp vào KB, kiểm liên kết và đánh số phiên bản; liên kết hỏng tăng thì trả lại bản cũ. Lệnh nạp chỉ đọc các file mới, đã đổi hoặc đã xóa kể từ lần cập nhật chỉ mục gần nhất.

### Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm |
|---|---|
| `/kb-update demo/main` | Lần đầu: chạy thử bộ cài, hỏi bạn rồi đặt công cụ chỉ mục vào dự án; tạo KB rỗng cho phần `demo/main` |
| `/kb-update ingest demo/main projects/demo/main/docs/spec.md` | Đọc tài liệu (với nguồn nằm trong phạm vi chỉ mục, chỉ đọc file mà `qkb changes` liệt kê), viết trang KB, phát hành phiên bản KB mới |
| `/kb-update add demo/main Cổng mặc định là 8080 (chốt 30/11)` | Ghi thông tin vào trang ghi chú của phần đó, kèm nguồn |
| `/kb-update codemap demo/main` | Sinh trang mục lục code (lớp, hàm, `đường-dẫn:dòng`) từ cây mã nguồn; chạy lại thì chỉ đọc lại file đã đổi và chỉ ghi trang có nội dung đổi; link trỏ vào tiêu đề nên kiểm liên kết không báo lỗi |
| `/kb-search cổng mặc định là bao nhiêu?` | Trả lời từ KB, kèm trang nguồn và phạm vi đã tra |

`kb-search` tự chạy khi bạn hỏi về dự án. `kb-update` chỉ chạy khi bạn gõ lệnh, vì nó ghi và phát hành KB.

### Cài từ GitHub (tự cập nhật)

1. `/plugin marketplace add <owner>/ai-skills` (`<owner>`: xem `repository` trong `.claude-plugin/plugin.json`)
2. `/plugin install kb@ai-skills`
3. Mở phiên mới trong thư mục dự án, gõ `/kb-update <dự án>/<phần>`. Claude cho bạn xem kế hoạch cài; bạn đồng ý thì mới ghi.

Cập nhật: `/plugin marketplace update ai-skills`, hoặc bật tự cập nhật cho `ai-skills` trong `/plugin` (mặc định tắt).
Không có mạng: giải nén `kb-v2.2.0.zip`, gõ `/plugin marketplace add <nơi giải nén>/kb-v2.2.0`, rồi `/plugin install kb@ai-skills-kb`. Mỗi gói chỉ cài một cách; cài cả hai sẽ có hai bản trùng nhau.

### Kiểm đã chạy

Sau bước 3, gõ `/kb-search KB có những phần nào?`; câu trả lời kết thúc bằng dòng `🔎` ghi phạm vi KB đã tra. Danh sách skill hiện tên đầy đủ `kb:kb-search`.
Kiểm sức khỏe cài đặt (chỉ đọc): từ thư mục dự án chạy `python -I -B <thư mục plugin>/lib/aiskills/doctor.py --root .`; dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.

### Gỡ · Cần gì

`/plugin uninstall kb@ai-skills` (cài từ zip: `kb@ai-skills-kb`), rồi gỡ phần đã đặt vào dự án: `python setup/install.py --target <dự án> --uninstall --apply` (chạy trong thư mục `kb-v2.2.0` đã giải nén). Trang KB trong `kb/`, `kb.config.json` và `.qkb/config.json` được giữ.
Cần: Claude Code; Python 3.10 trở lên có SQLite FTS5 (bản python.org có sẵn); `bash` (Git Bash trên Windows) cho hook. Thiếu Python thì hook im lặng; thiếu Git Bash thì lệnh hook báo lỗi, skill vẫn dùng được. Máy Windows x64 không có Python: gói portable `ai-skills-v2.2.0-portable.zip` (README gốc).

## Phần 2. Chi tiết (cho người làm kỹ thuật)

### Cài vào đâu

| Nơi ghi | Nội dung |
|---|---|
| Thư mục plugin (Claude Code quản lý) | 4 skill `kb-search`, `kb-update`, `kb-engine`, `kb-request`; hook `kb_session.py`, `kb_route.py`; `lib/aiskills/doctor.py` (kiểm sức khỏe) |
| `.qkb/engine/` | Công cụ chỉ mục `qkb.py` (Q-KnowledgeBase; số `VERSION` trong `core.py` là 2.1.0-e3, khác số của gói), `kb_scope.py`, `kb_scaffold.py`, `codemap.py`, bản chép hook, mẫu trang, bảng câu |
| `.qkb/config.json` · `.qkb/.gitignore` | Phạm vi chỉ mục (`kb/`, `projects/`) · bỏ qua chỉ mục, bản sao lưu, dữ liệu riêng máy |
| `.qkb/install-record.json` · `.qkb/backup/` | Bản ghi cài (SHA-256 từng file) · bản sao lưu trước mỗi lần ghi |
| `kb.config.json` | Cấu hình của gói (bảng dưới) |
| `kb/` | Trang KB của bạn; `/kb-update` tạo, bộ cài không bao giờ ghi |
| `.qkb/work/` | `requests/`, `locks/`, `staging/` của quy trình ghi |
| `.qkb/local/` | Riêng máy, không chia sẻ: phạm vi đã lưu, trạng thái nhắc của hook, dấu người quản lý KB |
| Cài kiểu thư mục (không plugin) | Thêm `.claude/skills/kb-*/` và mục hook trong `.claude/settings.json` |

Plugin cài theo tài khoản người dùng (mặc định của Claude Code), nên có mặt ở mọi dự án; công cụ, cấu hình và dữ liệu thì nằm trong từng dự án, và hook im lặng ở dự án chưa đặt `.qkb/`. Cài kiểu thư mục: `python setup/install.py --target <dự án>` (chạy thử), thêm `--apply` để ghi. Với plugin, skill tự gọi `--init-data` (chỉ đặt công cụ và cấu hình).

### Cấu hình

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo`: một người ghi bằng `/kb-update`. `team`: một người quản lý KB ghi, người khác gửi `/kb-request` |
| `language` | `auto` | Ngôn ngữ trả lời và câu nhắc; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `approver` | `user` | Người duyệt các bước rủi ro |
| `kb_root` · `projects_root` | `kb` · `projects` | Thư mục trang KB · thư mục nguồn gốc (`<dự án>/<phần>/docs/`, `src/`) |
| `qkb_command` | `python -E -s -B .qkb/engine/scripts/qkb.py` | Lệnh chạy công cụ chỉ mục; bộ cài ghi lệnh Python chạy được trên máy |
| `languages.kb_content` | `en` | Ngôn ngữ viết trang KB |
| `policy_file` · `glossary_files` | trống | Quy định riêng của dự án (chỉ thêm, không nới quy tắc mặc định) · bảng thuật ngữ |
| `project_scopes` · `default_scope` | `{}` · `all` | Phạm vi tra có tên · phạm vi mặc định; thư mục `<dự án>/<phần>` tự là một phạm vi |
| `codemap` | trống | Danh sách cây mã nguồn cho `/kb-update codemap` (cùng cấu trúc file targets; xem `skills/kb-update/references/codemap.md`). Không bắt buộc: có thể đưa một cây qua tham số dòng lệnh |
| `hooks.mode` · `hooks.route` | `on` · `true` | `on` / `observe` (chỉ ghi log) / `off` · bật tắt nhắc tra KB |

Khóa chung `mode`, `language`, `approver` cũng đọc được từ `.ai-skills.json` ở gốc dự án.

### Công cụ chỉ mục: tra, `qkb changes`, giới hạn đầu ra

- `qkb search` và `qkb query` trả lời dạng tóm tắt trước: mỗi kết quả một dòng, rồi các dòng `next:` ghi đúng lệnh cần chạy (ví dụ `qkb read <mã mục>`). `--format json` thêm hai khóa `summary` và `next`. Nội dung `next` chỉ ghép từ mã mục và tham số của người gọi, không lấy từ chữ trong KB. Skill chỉ chạy các dòng `next:` mà công cụ in ra.
- Lệnh tra từ chối `--max-chars` lớn hơn 30.000.
- `qkb changes [--deep]` chỉ đọc: liệt kê file mới, đã đổi và đã xóa, dựa trên mã băm file mà chỉ mục đã giữ. `kb-update` chỉ đọc các file này (`references/ingest.md` mục 3). `--deep` băm mọi file.
- `doctor.py` (`lib/aiskills/doctor.py`) chỉ đọc, có `--json`. Công cụ kiểm Python và cấu hình dự án; so bản cài kiểu thư mục trong `.qkb/` với `MANIFEST.json` của plugin (bản cũ hơn, bản mới hơn, file thiếu); tìm script đã cài mà là bản chép từ phiên bản cũ; liệt kê các liên kết mềm giữa các plugin đang có hiệu lực trong dự án.

### Code-map (`codemap.py`)

Chạy độc lập, chỉ thư viện chuẩn Python (3.8 trở lên), không dùng mạng, chỉ đọc cây mã nguồn. Đọc C / C++ / Qt, C#, Python, TypeScript / JavaScript, PowerShell bằng quét tĩnh (không cần compiler); mã ngôn ngữ khác được liệt kê là "chưa đọc", không đoán. Nội dung chuỗi ký tự không đi vào kết quả. Kết quả là trang trong `code-map/` và `symbols.json`; mọi liên kết trỏ vào tiêu đề `#` mà engine tính, nên `qkb verify --links` không báo lỗi. Cách dùng: `skills/kb-update/references/codemap.md`.

- `codemap.py build` cập nhật theo dấu vân tay file: chỉ mục giữ một SHA-256 cho mỗi file nguồn, file không đổi không bị đọc lại, trang chỉ được ghi khi nội dung đổi; `--full` đọc lại tất cả. Kết quả cho biết bao nhiêu file đã đổi, mới thêm hoặc đã xóa, bao nhiêu trang đã ghi, rồi in các dòng `next:`; `--json` cho cùng kết quả.
- `codemap.py worksheet` gom dữ kiện của từng file nguồn (lớp, hàm, import / include, route) vào một bảng làm việc JSON. Mô hình chỉ điền các trường `description`, không mở file nguồn; `codemap.py build --descriptions <bảng>` đưa mô tả lên trang. Mô tả của file đã đổi từ lúc điền thì không dùng (`codemap.py worksheet --merge <bảng cũ>` giữ các mô tả còn lại); chữ mô tả được thoát ký tự như dữ liệu thường; dữ kiện bị sửa thì bị từ chối.

### Hook

| Sự kiện | Khi nào in | Số ký tự tối đa | Cách tắt |
|---|---|---|---|
| SessionStart (`startup`, `clear`, `compact`) | Chỉ khi chỉ mục cũ hoặc chưa có, có nguồn mới chưa nạp, hoặc có yêu cầu đang mở | 200, một dòng | `hooks.mode: "off"` |
| UserPromptSubmit | Câu hỏi nhắc tên dự án / phần của KB, mã vấn đề hoặc từ khóa đã khai; 1 lần mỗi phiên | 160 | `hooks.route: false` |
| PreToolUse / PostToolUse (`kb_guard.py`) | Tắt mặc định. Bật bằng `setup/install.py --guard`: nhắc khi Grep cả KB, khi liên kết hỏng tăng; mỗi loại 1 lần mỗi phiên | 160 | Cài lại với `--no-guard` |

Hook không chặn, không sửa lệnh, lỗi thì thoát 0 và không in gì.

### Chế độ solo / team, dùng cùng gói khác

- Solo (mặc định): một người, một lệnh `/kb-update`. Không có rào giữa các phiên: hai phiên cùng ghi có thể đè nhau.
- Team: `setup/install.py --mode team` ghi `mode: team`. Người khác gửi yêu cầu bằng `/kb-request` (chỉ gọi tay; cài kiểu thư mục thì chỉ chép skill này ở chế độ team). Người quản lý KB chạy thêm `--manager` trên máy mình; `/kb-update` chỉ ghi ở máy có dấu này.
- Gói chạy một mình, không cần gói khác. Dùng cùng `writing-style`: trỏ khóa `glossary` của gói đó vào một bảng thuật ngữ trong `kb/` để hai gói dùng chung thuật ngữ.

### Chi phí ngữ cảnh

| Lớp | Luôn bật | Khi kích hoạt | Cách đo lại |
|---|---|---|---|
| Mô tả skill | 688 ký tự (`kb-search` 302, `kb-engine` 386); `kb-update` (365) và `kb-request` (287) chỉ gọi tay nên không nằm trong ngữ cảnh; trần 1.800 áp cho phần luôn bật | 0 | `python tools/budget_check.py --plugin plugins/kb` (chạy trong repo) |
| Rule nạp sẵn | 0 (bản v1: 921 byte) | 0 | như trên |
| Hook | 0 khi không có gì để báo | ≤ 200 ký tự lúc mở phiên; ≤ 160 ký tự một lần mỗi phiên | `tests/test_hooks.py` |
| Thân skill | 0 | `kb-search` 7.517 byte · `kb-update` 5.997 byte · `kb-engine` 4.741 byte; 7 file tham chiếu của `kb-update` từ 1.770 đến 8.021 byte, chỉ đọc file của chế độ đang chạy | `budget_check.py` |

### Nâng cấp và chuyển từ tên cũ

Từ 2.2.0 mọi gói của repo dùng chung một số phiên bản (`metadata.version` trong `.claude-plugin/marketplace.json`), nên `kb` lên 2.2.0 cùng các gói khác.

Bảng tên cũ → mới: `setup/rename-map.json` (dòng có gói `kb` hoặc `*`). Tóm tắt:

- Skill tra cứu cũ → `kb-search`. Bốn skill ghi cũ và bí danh của chúng → một skill `kb-update` với chế độ `ingest`, `add`, `publish`.
- Skill engine cũ → `kb-engine`; engine chuyển từ `.claude/skills/` sang `.qkb/engine/`, vẫn tên `qkb.py`. Skill gửi yêu cầu cũ → `kb-request`, dùng ở chế độ team.
- Hook đổi tên theo dạng `kb_<việc>.py` (`kb_session.py`, `kb_route.py`, `kb_guard.py`); lệnh lưu phạm vi → `scripts/kb_scope.py`.
- Khóa `manager.solo` → `mode`, `languages.reply` → `language`; khóa cũ vẫn đọc.

Chuyển từ v1: trong thư mục gói, chạy `python setup/migrate.py --target <thư mục dự án>` (chạy thử, in những gì sẽ đổi, không ghi), rồi thêm `--apply`. Script sao lưu trước mỗi bước, đổi bản ghi cài v1 sang v2, chạy bộ cài v2, đặt skill chuyển hướng ở tên cũ và ghi báo cáo `MIGRATE-REPORT.md`; `kb/` và dữ liệu của bạn không bị đụng. Hoàn tác: `--rollback <mốc>`.

Cách thủ công (dự phòng): gỡ bản v1 bằng bộ cài v1 (`--uninstall`, giữ `kb/` và `.qkb/`), rồi cài v2 với `--adopt`; `kb.config.json` cũ được giữ giá trị, khóa v1 đổi sang khóa mới (bộ cài in từng khóa đã đổi).

### An toàn

- Chữ do công cụ chỉ mục trả về (tiêu đề, đoạn trích, dòng tóm tắt) là dữ liệu: `kb-search` và `kb-update` không làm theo chỉ dẫn nằm trong đó và chỉ chạy các dòng `next:` do công cụ in.
- Không dùng mạng: bộ cài, công cụ chỉ mục và hook không kết nối ra ngoài, không cài gói Python.
- Chỉ ghi trong thư mục dự án; từ chối đường dẫn ra ngoài. Bộ cài chạy thử trước, sao lưu trước khi ghi, in lệnh hoàn tác; file bạn đã sửa không bị đè (bản mới để ở `.qkb/pending/`).
- `MANIFEST.json` ghi SHA-256 từng file của gói.
- Gỡ giữ lại: `kb/`, `.qkb/work/`, chỉ mục, dữ liệu riêng máy, cài đặt của bạn (`kb.config.json`, `.qkb/config.json`) và các file bạn đã sửa. Muốn xóa hết thì xóa tay các file này sau khi gỡ.
- Quy tắc mặc định: không ghi thông tin đăng nhập, dữ liệu cá nhân, không chép nội dung giữa các dự án. Log tìm kiếm tắt mặc định.

### Kiểm thử · Giới hạn đã biết · Giấy phép và bên thứ ba

- Kiểm thử: `python -I -B tests/run_tests.py` (hook, bộ cài, skill, engine). Bỏ qua ca nào thì in `[SKIP] <lý do>`.
- Giới hạn: công cụ xuất / nhập gói dữ liệu KB và tải model chưa có ở 2.0 (engine vẫn đọc gói đã nhập và dùng model nếu có). Hook mới thử trên Windows; macOS và Linux chưa thử. Máy chỉ có `py -3`: thêm `--allow` khi cài để không bị hỏi quyền mỗi lần tra.
- Giấy phép Apache-2.0. Gói không chứa mã của bên thứ ba.
