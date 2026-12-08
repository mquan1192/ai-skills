Tiếng Việt · [English](README.en.md)

# kb-update: ghi vào KB có kiểm, phát hành phiên bản mới

Skill của gói `kb`, phiên bản 2.1.0. Đường dẫn trong README này tính từ thư mục gói (`plugins/kb/`), trừ khi ghi rõ là trong dự án.

## 1. Skill làm gì, khi nào dùng

`kb-update` là skill duy nhất ghi vào KB. Nó nạp tài liệu hoặc code mới thành trang KB, thêm thông tin bạn nêu hoặc đã kiểm chứng, sinh trang mục lục code, rồi phát hành một phiên bản KB mới. Mỗi lần phát hành có kiểm liên kết: số liên kết hỏng tăng thì skill trả KB về trạng thái trước đó và không đánh số phiên bản.

Lần đầu dùng trong một dự án, skill còn đặt engine chỉ mục vào dự án (chạy thử bộ cài, hỏi bạn rồi mới ghi).

Dùng khi: có tài liệu nguồn mới hoặc đã đổi; cần ghi nhớ một sự thật, quyết định của dự án; cần phát hành phần đã soạn; cần mục lục lớp và hàm của một cây mã nguồn.
Không dùng khi: chỉ cần tra cứu (`kb-search`); chỉ cần cập nhật chỉ mục hay kiểm liên kết (`kb-engine`); ở chế độ nhóm mà máy này không phải của người quản lý KB (`kb-request`).

Skill **chỉ chạy khi bạn gõ lệnh** (`disable-model-invocation: true`), vì nó ghi và phát hành KB. Claude không tự gọi nó, kể cả khi câu nói giống yêu cầu cập nhật (`evals/kb-update.triggers.json`: mọi ca đều "không kích hoạt").

| Bạn gõ (plugin) | Skill làm |
|---|---|
| `/kb:kb-update demo/main` | Lần đầu: đặt engine; tạo KB rỗng cho phần `demo/main` |
| `/kb:kb-update ingest demo/main projects/demo/main/docs/spec.md` | Đọc tài liệu, viết trang KB, phát hành |
| `/kb:kb-update add demo/main Cổng mặc định là 8080 (chốt 30/11)` | Ghi vào `notes.md` của phần đó, kèm nguồn |
| `/kb:kb-update publish [mã yêu cầu]` | Phát hành phần đã soạn và đã soát |
| `/kb:kb-update codemap demo/main` | Sinh trang mục lục code (lớp, hàm, `đường-dẫn:dòng`) |
| `/kb:kb-update` (không tham số) | Xử lý yêu cầu đang mở, rồi nguồn mới / đã đổi của từng phần, rồi phát hành một lần |

Cài kiểu thư mục: gõ `/kb-update …` (skill ở `.claude/skills/kb-update/`). README của gói viết dạng ngắn `/kb-update`.

## 2. Cách hoạt động

### Trước mọi việc (`skills/kb-update/SKILL.md` § 0)
1. Đọc `kb.config.json`. Khóa cũ của bản 1 vẫn được hiểu: `languages.reply` = `language`, `manager.solo` = `mode`.
2. Chưa có `kb.config.json` hoặc `.qkb/engine/` → chạy thử `python <thư mục skill>/../../setup/install.py --target . --init-data` (macOS / Linux: `python3`), cho bạn xem kế hoạch; bạn đồng ý mới chạy lại với `--apply`.
3. Chế độ `team`: chỉ ghi khi có `.qkb/local/kb-manager.json` (dấu máy của người quản lý KB); nếu không, dừng và chỉ sang `/kb-request`.
4. Dự án đến từ gói dữ liệu (`.qkb/packs/<dự án>/PACK.json`) là chỉ đọc.
5. Phần `<dự án>/<phần>` mới → tạo KB rỗng bằng `kb_scaffold.py` (chạy thử, rồi `--apply`).

### Quy trình ghi

```
nguồn / sự thật / yêu cầu
   │ khóa tài liệu (.qkb/work/locks/)
   │ kiểm chính sách (thông tin đăng nhập, dữ liệu cá nhân)
   ▼
bản nháp trong staging (.qkb/work/staging/)  ── soát: nguồn, đường dẫn, xung đột
   │ publish
   ├─ đếm liên kết hỏng (trước)
   ├─ lưu bản đang chạy vào staging/_rollback/<mốc>/
   ├─ chép vào kb/  →  qkb update  →  đếm liên kết hỏng (sau)
   │        hỏng tăng → trả lại bản cũ, không có phiên bản mới
   ▼
kb/VERSION = YYYY.MM.DD-NN · dòng mới ở đầu kb/CHANGELOG.md · khóa ghi "released" · yêu cầu Status: done
```

| Chế độ | Đọc trước | Việc chính |
|---|---|---|
| `ingest` | `references/ingest.md` | Quét `<projects_root>/<dự án>/<phần>/docs/` và `src/` (hoặc đường dẫn bạn nêu), so với `_sources.md`: chỉ đọc nguồn mới / đã đổi. Viết trang theo mẫu, cập nhật `INDEX.md`, `_sources.md`. Nguồn bị thay → trang cũ thành "lịch sử", không xóa |
| `add` | `references/add.md` | Ghi sự thật vào `notes.md` (mới nhất ở trên: `- YYYY-MM-DD · <nguồn> · <sự thật> → <trang đã cập nhật>`) và trang liên quan. Dòng vấn đề dạng `**<ID>** · Status: … · Affects: … · Source: …` |
| `publish` | `references/publish.md` | 11 bước: liệt kê, kiểm, đếm liên kết, lưu bản cũ, chép, cập nhật chỉ mục, cổng liên kết, đánh phiên bản, cập nhật `INDEX.md`, nhả khóa, báo cáo |
| `codemap` | `references/codemap.md` | `codemap.py build` vào staging; phát hành `code-map/` và `symbols.json` như trang thường; `_index/` để ngoài KB |

Trước lần ghi đầu của phiên, skill đọc `references/conventions.md` (cách viết đường dẫn, hiện hành / lịch sử, dòng vấn đề, dấu đánh dấu). Hình dạng trang: `references/page-templates.md`, mẫu trong `templates/pages/`.

File được ghi (trong dự án): trang dưới `kb/`, `kb/VERSION`, `kb/CHANGELOG.md`, và thư mục làm việc `.qkb/work/` (`locks/`, `staging/`, `requests/`).

Báo cáo cuối (ngôn ngữ của `language`): phiên bản mới · nguồn đã nạp / sự thật đã thêm · file đã phát hành · yêu cầu đã đóng · liên kết hỏng trước → sau · điểm mở, xung đột cần bạn quyết · thuật ngữ đề xuất. Sau khi trả lại bản cũ: nói rõ không phát hành gì, vì sao, liên kết hỏng mới nằm ở đâu.

## 3. Công nghệ dùng

| Thành phần | Chi tiết | Nguồn |
|---|---|---|
| Engine | `qkb.py` (Python 3.10+, SQLite FTS5): `status`, `update`, `verify`, `query`, `read` | `SKILL.md` (`allowed-tools`) |
| Tạo KB rỗng | `scripts/kb_scaffold.py`: tạo `VERSION`, `CHANGELOG.md`, `README.md` của dự án, `INDEX.md`, `_sources.md`, `notes.md`; không ghi đè; chạy thử nếu thiếu `--apply` | `scripts/kb_scaffold.py` |
| Mục lục code | `scripts/codemap.py`: Python 3.8+, thư viện chuẩn (Python đọc bằng `ast`), không dùng mạng, chỉ đọc cây nguồn | `scripts/codemap.py` |
| Bộ cài lần đầu | `setup/install.py --init-data` trên lõi cài chung `lib/aiskills/` (thư viện chuẩn) | `setup/install.py` |
| Hook | `kb_session.py` (SessionStart); tùy chọn `kb_guard.py` (PreToolUse / PostToolUse); chạy qua `hooks/run-hook.sh` (bash) | `hooks/` |
| Công cụ Claude Code | `Read`, `Write`, `Edit`, `Glob`, `Grep` và các lệnh trên | `SKILL.md` |

## 4. Điểm xử lý đáng chú ý

- **Cổng liên kết có trả lại**: `qkb verify --links` trước và sau khi chép; `broken` tăng → chép lại mọi file đã lưu từ `_rollback/`, đưa file mới về staging, `qkb update`, xác nhận `broken` bằng trước. Không có phiên bản, không có dòng changelog; khóa và yêu cầu giữ mở (`references/publish.md` bước 7).
- **Một tài liệu, một khóa, một bản nháp**: không bao giờ ghi thẳng vào file đang chạy trước khi phát hành. Khóa không bị xóa; khóa có dòng cuối bắt đầu bằng `released` là khóa đã nhả.
- **Phiên bản**: `YYYY.MM.DD-NN` (NN = lần phát hành thứ mấy trong ngày). Changelog mỗi dự án một dòng: `[<dự án>/<phần>] <phiên bản> · <ngày giờ> · <file> · <mã yêu cầu> · <tóm tắt>`.
- **Chính sách mặc định** (`templates/kb-policy.default.md`): không ghi thông tin đăng nhập (ghi `[MASKED]` và vị trí); không xử lý dữ liệu cá nhân; không chép nội dung dự án này sang dự án khác; không gửi nội dung KB ra ngoài; không chắc thì coi là cấm và hỏi. `policy_file` của dự án chỉ được thêm quy tắc, không được nới.
- **Chỉ ghi sự thật có nguồn**: suy luận chỉ nằm ở "Open points" dạng `Inference (high|medium):`; độ tin thấp không ghi. Xung đột với nội dung cũ → không ghi đè, đánh dấu `⚠️ Conflict:` kèm hai nguồn và hỏi bạn.
- **Hỏi trước có giới hạn**: chỉ hỏi ở các ca `ask_first` (phát hiện chính sách, xung đột hoặc đảo quyết định của người dùng, xóa hoặc nới quy tắc, quyền hoặc cài đặt, nguồn không rõ, thay đổi rất lớn). Hơn khoảng 10 tài liệu hoặc 20 module mới / đổi → đưa danh sách và thứ tự, hỏi trước khi làm.
- **Bảng thuật ngữ**: skill không sửa; thuật ngữ mới được liệt kê trong báo cáo để bạn quyết.
- **Đường dẫn**: engine tìm đường dẫn theo 5 bước (từ trang đang viết, từ gốc dự án, từ thư mục cha đến gốc KB, từ thư mục nguồn, tên file duy nhất trong cùng dự án); không đường dẫn tuyệt đối, không ổ đĩa, không `..` vượt gốc (`references/conventions.md` § 1).
- **Mục lục code**: `build` cho cùng một kết quả byte với cùng nguồn (sắp xếp, không ghi thời gian), nên chạy lại chỉ hiện thay đổi thật. Liên kết trỏ vào tiêu đề `#` theo cách engine tính neo (`slug`, trùng thì thêm `-1`, `-2`), nên `qkb verify --links` không báo lỗi. Đọc C / C++ / Qt, C#, Python, TypeScript / JavaScript, PowerShell; ngôn ngữ khác ghi là "chưa đọc". Nội dung chuỗi ký tự không đi vào kết quả. `check` xác nhận tên từng ký hiệu có trên dòng của nó.
- **Hook `kb_session.py`** (lúc mở phiên, `startup` / `clear` / `compact`): in một dòng ≤ 200 ký tự chỉ khi có việc: chỉ mục cũ hoặc chưa có, nguồn mới chưa nạp (tối đa 3 phần được nêu tên), yêu cầu đang mở. Không có gì thì không in. Chỉ đọc đường dẫn, ô đường dẫn của `_sources.md` và dòng `Status` của file yêu cầu; không đọc nội dung trang; không ghi gì.
- **Hook `kb_guard.py`** (tắt mặc định; bật bằng `setup/install.py --guard`): nhắc khi Grep / Glob quét cả KB, và khi kết quả `qkb` cho thấy nguồn cũ hoặc liên kết hỏng tăng; mỗi loại một lần mỗi phiên, ≤ 160 ký tự. Không chặn, không sửa lệnh.

## 5. Cài đặt

Cần: Claude Code; Python 3.10+ có SQLite FTS5; `bash` cho hook (Windows: Git Bash).

**Cài riêng gói `kb`**:
1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.2.0.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install kb@ai-skills`
3. Mở phiên mới trong thư mục dự án, gõ `/kb:kb-update <dự án>/<phần>`. Skill cho xem kế hoạch cài (`--init-data`: chỉ đặt engine và cấu hình); bạn đồng ý thì mới ghi.

Bộ cài ghi trong dự án: `.qkb/engine/` (engine, script, bản chép hook, mẫu trang, bảng câu), `.qkb/config.json`, `.qkb/.gitignore`, `kb.config.json`, bản ghi cài `.qkb/install-record.json` và bản sao lưu `.qkb/backup/`. Bộ cài không bao giờ ghi vào `kb/`.

**Cài kiểu thư mục**: `python setup/install.py --target <dự án>` (chạy thử), thêm `--apply`. Có thêm `.claude/skills/kb-*/` và mục hook trong `.claude/settings.json`.

**Chế độ nhóm**: `python setup/install.py --target <dự án> --mode team --apply`; trên máy người quản lý KB thêm `--manager`. Người khác dùng `/kb-request`.

**Cùng các gói khác**: không cần gói khác. Cài thêm gói khác không đổi cách skill ghi.

**Gói portable (Windows x64)**: `ai-skills-v2.1.0-portable.zip` có Python 3.12 nhúng (SQLite FTS5) và zip của gói; `install-all.cmd --target <dự án> kb` (chạy thử), thêm `--apply`; `setx AI_SKILLS_PYTHON "<thư mục>\python\python.exe"`.

**Chuyển từ bản 1** (`setup/rename-map.json`): các skill cũ (cập nhật, nạp, thêm, phát hành) gộp thành `kb-update` với các chế độ `ingest`, `add`, `publish`. Hai hook cũ đổi tên thành `kb_session.py` và `kb_guard.py`; hook nhắc in mỗi lượt của bản 1 bị bỏ.
- Tự động: `python setup/migrate.py --target <dự án>` (chạy thử, in thay đổi), thêm `--apply`. Script sao lưu trước mỗi bước, đổi bản ghi cài bản 1 sang bản 2, chạy bộ cài bản 2, đặt skill chuyển hướng ở tên cũ (giữ đến 3.0.0), ghi `MIGRATE-REPORT.md`; `kb/` không bị đụng. Hoàn tác: `--rollback <mốc>`.
- Thủ công: gỡ bản 1 bằng bộ cài bản 1 (`--uninstall`, giữ `kb/` và `.qkb/`), rồi cài bản 2 với `--adopt`.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

### Cấu hình (`kb.config.json`, giá trị bộ cài ghi)

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` · `approver` | `solo` · `user` | Một người ghi / một người quản lý KB · người duyệt bước rủi ro |
| `kb_root` · `projects_root` | `kb` · `projects` | Thư mục trang KB · nguồn gốc (`<dự án>/<phần>/docs/`, `src/`) |
| `work_folder` | `.qkb/work` | Chứa `requests/`, `locks/`, `staging/` |
| `version_file` · `changelog_file` | `kb/VERSION` · `kb/CHANGELOG.md` | Số phiên bản · nhật ký phát hành |
| `request_prefixes` | `["REQ-"]` | Tiền tố file yêu cầu |
| `issue_id_patterns` | `["OPEN-\\d+", "OP-\\d+"]` | Mẫu ID vấn đề |
| `source_labels` | `true` | Dòng yêu cầu phải có nhãn `[USER]` / `[CODE]` / `[DOC]` / `[INFER]` |
| `ask_first` | 6 ca (mục 4) | Khi nào phải hỏi trước |
| `languages.kb_content` · `glossary_files` · `policy_file` | `en` · trống · trống | Ngôn ngữ trang · bảng thuật ngữ · quy định dự án |
| `codemap` | trống | Danh sách cây nguồn cho chế độ `codemap` (`references/codemap.md` § 2) |
| `hooks.mode` · `hooks.guard` | `on` · `false` | `on` / `observe` / `off` · nhắc khi dùng công cụ |

### Giới hạn
- Chế độ solo không có rào giữa các phiên: hai phiên cùng ghi có thể đè nhau. Nhiều người ghi thì chuyển sang chế độ nhóm.
- Mục lục code là quét tĩnh: tên và dòng là ứng viên, nguồn vẫn là bằng chứng. File có ngoặc hoặc nhánh tiền xử lý không cân (partial) có thể thiếu ký hiệu.
- `codemap.py` không đọc `.pyc`, `.bat`, `.sh`, `.java` …: chỉ liệt kê là "chưa đọc".
- Dọn dẹp (khóa đã nhả, bản nháp đã phát hành, thư mục `_rollback/` cũ): mỗi tuần một lần, cần bạn xác nhận (`references/publish.md`).

### Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| Skill dừng, chỉ sang `/kb-request` | `mode: team` và máy này không có `.qkb/local/kb-manager.json`. Người quản lý KB cài với `--mode team --manager --apply` |
| Phát hành bị trả lại | Báo cáo liệt kê liên kết hỏng mới (file, dòng, đường dẫn đã viết). Sửa trong staging rồi chạy `publish` lại |
| Khóa cũ hơn một ngày làm việc | Skill báo cho bạn, không tự xóa (`references/team.md`) |
| File bạn đã sửa không bị bộ cài đè | Bản mới nằm ở `.qkb/pending/` để gộp tay |

### Kiểm thử

Từ `plugins/kb/`:
- `python -I -B tests/run_tests.py` (skill, hook, bộ cài, engine); `--quick` bỏ test engine.
- `python -I -B tests/test_codemap.py`: test `codemap.py` trên `tests/fixtures/codemap/`, gồm các ca "red proof" (neo cũ, neo HTML, trang thiếu, golden lệch, chuỗi ký tự lọt ra).
- `python -I -B tests/red_proof.py`: test phải FAIL trên bản lỗi cố ý, PASS trên bản thật.
- Ca kiểm qua Claude Code thật: `tests/smoke/smoke.json` (ca `KB-3`: `/kb:kb-update demo/main` → `kb/VERSION` tăng, dòng `[demo/main]` ở đầu `kb/CHANGELOG.md`, liên kết hỏng 0).
