Tiếng Việt · [English](README.en.md)

# kb-update: ghi vào KB có kiểm, phát hành phiên bản mới

Skill của gói `q-kb`, phiên bản 4.1.0. Đường dẫn trong README này tính từ thư mục gói (`plugins/q-kb/`), trừ khi ghi rõ là trong dự án.

## 1. Skill làm gì, khi nào dùng

`kb-update` là skill duy nhất ghi vào KB. Nó nạp tài liệu hoặc code mới thành trang KB, thêm thông tin bạn nêu hoặc đã kiểm chứng, sinh trang mục lục code, rồi phát hành một phiên bản KB mới. Mỗi lần phát hành có kiểm liên kết: số liên kết hỏng tăng thì skill trả KB về trạng thái trước đó và không đánh số phiên bản.

Lần đầu dùng trong một dự án, skill còn đặt cấu hình KB vào dự án (chạy thử, hỏi bạn rồi mới ghi).

Dùng khi: có tài liệu nguồn mới hoặc đã đổi; cần ghi nhớ một sự thật, quyết định của dự án; cần phát hành phần đã soạn; cần mục lục lớp và hàm của một cây mã nguồn.
Không dùng khi: chỉ cần tra cứu (`kb-search`); chỉ cần cập nhật chỉ mục hay kiểm liên kết (`kb-index`); ở chế độ nhóm mà máy này không phải của người quản lý KB (`kb-request`).

Skill **chỉ chạy khi bạn gõ lệnh** (`disable-model-invocation: true`), vì nó ghi và phát hành KB. Claude không tự gọi nó, kể cả khi câu nói giống yêu cầu cập nhật (`evals/update.triggers.json`: mọi ca đều "không kích hoạt").

| Bạn gõ (plugin) | Skill làm |
|---|---|
| `/q-kb:update demo/main` | Lần đầu: đặt cấu hình; tạo KB rỗng cho phần `demo/main` |
| `/q-kb:update ingest demo/main projects/demo/main/docs/spec.md` | Đọc tài liệu, viết trang KB, phát hành |
| `/q-kb:update add demo/main Cổng mặc định là 8080 (chốt 30/11)` | Ghi vào `notes.md` của phần đó, kèm nguồn |
| `/q-kb:update publish [mã yêu cầu]` | Phát hành phần đã soạn và đã soát |
| `/q-kb:update codemap demo/main` | Sinh trang mục lục code (lớp, hàm, `đường-dẫn:dòng`) |
| `/q-kb:update` (không tham số) | Xử lý yêu cầu đang mở, rồi nguồn mới / đã đổi của từng phần, rồi phát hành một lần |

Cài kiểu thư mục: gõ `/kb-update …` (skill ở `.claude/skills/kb-update/`).

## 2. Cách hoạt động

### Trước mọi việc (`skills/update/SKILL.md` § 0)
1. Đọc `kb.config.json`. Khóa cũ của bản 1 vẫn được hiểu: `languages.reply` = `language`, `manager.solo` = `mode`.
2. Chưa có `kb.config.json` hoặc `.qkb/engine/` → chạy thử `q setup plugin kb --target . --init-data`, cho bạn xem kế hoạch; bạn đồng ý mới chạy lại với `--apply`.
3. Chế độ `team`: chỉ ghi khi có `.qkb/local/kb-manager.json` (dấu máy của người quản lý KB); nếu không, dừng và chỉ sang `/q-kb:request` (cài kiểu thư mục: `/kb-request`).
4. Dự án đến từ gói dữ liệu (`.qkb/packs/<dự án>/PACK.json`) là chỉ đọc.
5. Phần `<dự án>/<phần>` mới → tạo KB rỗng bằng `q kb scaffold` (chạy thử, rồi `--apply`).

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
   ├─ chép vào kb/  →  q kb update  →  đếm liên kết hỏng (sau)
   │        hỏng tăng → trả lại bản cũ, không có phiên bản mới
   ▼
kb/VERSION = YYYY.MM.DD-NN · dòng mới ở đầu kb/CHANGELOG.md · khóa ghi "released" · yêu cầu Status: done
```

| Chế độ | Đọc trước | Việc chính |
|---|---|---|
| `ingest` | `references/ingest.md` | Quét `<projects_root>/<dự án>/<phần>/docs/` và `src/` (hoặc đường dẫn bạn nêu), so với `_sources.md`: chỉ đọc nguồn mới / đã đổi. Viết trang theo mẫu, cập nhật `INDEX.md`, `_sources.md`. Nguồn bị thay → trang cũ thành "lịch sử", không xóa |
| `add` | `references/add.md` | Ghi sự thật vào `notes.md` (mới nhất ở trên: `- YYYY-MM-DD · <nguồn> · <sự thật> → <trang đã cập nhật>`) và trang liên quan. Quyết định có trang riêng trong `decisions/`, ghi `status`, `date`, `owner` và `supersedes` khi nó thay quyết định cũ. Dòng vấn đề dạng `**<ID>** · Status: … · Affects: … · Source: …` |
| `publish` | `references/publish.md` | 11 bước: liệt kê, kiểm, đếm liên kết, lưu bản cũ, chép, cập nhật chỉ mục, cổng liên kết, đánh phiên bản, cập nhật `INDEX.md`, nhả khóa, báo cáo |
| `codemap` | `references/codemap.md` | `q kb codemap build` vào staging; phát hành `code-map/` và `symbols.json` như trang thường; `_index/` để ngoài KB |

Trước lần ghi đầu của phiên, skill đọc `references/conventions.md` (cách viết đường dẫn, hiện hành / lịch sử, dòng vấn đề, dấu đánh dấu). Hình dạng trang: `references/page-templates.md`, mẫu trong `templates/pages/`. Trang có front matter (`type`, `owner`, `verified`, tùy chọn `review_by`), nhờ đó `q kb verify` báo được trang nào tới hạn xem lại.

File được ghi (trong dự án): trang dưới `kb/`, `kb/VERSION`, `kb/CHANGELOG.md`, và thư mục làm việc `.qkb/work/` (`locks/`, `staging/`, `requests/`).

Báo cáo cuối (ngôn ngữ của `language`): phiên bản mới · nguồn đã nạp / sự thật đã thêm · file đã phát hành · yêu cầu đã đóng · liên kết hỏng trước → sau · điểm mở, xung đột cần bạn quyết · thuật ngữ đề xuất. Sau khi trả lại bản cũ: nói rõ không phát hành gì, vì sao, liên kết hỏng mới nằm ở đâu.

## 3. Công nghệ dùng

| Thành phần | Chi tiết | Nguồn |
|---|---|---|
| Engine | `q kb` (có sẵn SQLite FTS5): `status`, `changes`, `update`, `verify`, `query`, `read` | `SKILL.md` (`allowed-tools`) |
| Tạo KB rỗng | `q kb scaffold`: tạo `VERSION`, `CHANGELOG.md`, `README.md` của dự án, `INDEX.md`, `_sources.md`, `notes.md`; không ghi đè; chạy thử nếu thiếu `--apply` | `rust/crates/qkb` |
| Mục lục code | `q kb codemap`: không cần compiler, không dùng mạng, chỉ đọc cây nguồn | `rust/crates/qkb` |
| Cài lần đầu | `q setup plugin kb --target . --init-data` | `rust/crates/qsetup` |
| Hook | `q hook kb-session` (SessionStart); tùy chọn `q hook kb-guard` (PreToolUse / PostToolUse) | `rust/crates/qhook` |
| Công cụ Claude Code | `Read`, `Write`, `Edit`, `Glob`, `Grep` và các lệnh trên | `SKILL.md` |

## 4. Điểm xử lý đáng chú ý

- **Cổng liên kết có trả lại**: `q kb verify --links` trước và sau khi chép; `broken` tăng → chép lại mọi file đã lưu từ `_rollback/`, đưa file mới về staging, `q kb update`, xác nhận `broken` bằng trước. Không có phiên bản, không có dòng changelog; khóa và yêu cầu giữ mở (`references/publish.md` bước 7).
- **Một tài liệu, một khóa, một bản nháp**: không bao giờ ghi thẳng vào file đang chạy trước khi phát hành. Khóa không bị xóa; khóa có dòng cuối bắt đầu bằng `released` là khóa đã nhả.
- **Phiên bản**: `YYYY.MM.DD-NN` (NN = lần phát hành thứ mấy trong ngày). Changelog mỗi dự án một dòng: `[<dự án>/<phần>] <phiên bản> · <ngày giờ> · <file> · <mã yêu cầu> · <tóm tắt>`.
- **Chính sách mặc định** (`templates/kb-policy.default.md`): không ghi thông tin đăng nhập (ghi `[MASKED]` và vị trí); không xử lý dữ liệu cá nhân; không chép nội dung dự án này sang dự án khác; không gửi nội dung KB ra ngoài; không chắc thì coi là cấm và hỏi. `policy_file` của dự án chỉ được thêm quy tắc, không được nới. Trước khi phát hành, skill tìm các chuỗi có dạng khóa trong trang đã soạn và so cảnh báo `secret_like` của `q kb verify` trước với sau; cả hai chỉ bắt được dạng đã biết, nên vẫn phải đọc trang.
- **Chỉ ghi sự thật có nguồn**: suy luận chỉ nằm ở "Open points" dạng `Inference (high|medium):`; độ tin thấp không ghi. Xung đột với nội dung cũ → không ghi đè, đánh dấu `⚠️ Conflict:` kèm hai nguồn và hỏi bạn.
- **Sự thật dùng chung thì vào KB**: auto memory chỉ nằm trên một máy. Hai nơi nói khác nhau thì lấy trang KB có nguồn, và skill báo cho bạn.
- **Hỏi trước có giới hạn**: chỉ hỏi ở các ca `ask_first` (phát hiện chính sách, xung đột hoặc đảo quyết định của người dùng, xóa hoặc nới quy tắc, quyền hoặc cài đặt, nguồn không rõ, thay đổi rất lớn). Hơn khoảng 10 tài liệu hoặc 20 module mới / đổi → đưa danh sách và thứ tự, hỏi trước khi làm.
- **Bảng thuật ngữ**: skill không sửa; thuật ngữ mới được liệt kê trong báo cáo để bạn quyết.
- **Đường dẫn**: engine tìm đường dẫn theo 5 bước (từ trang đang viết, từ gốc dự án, từ thư mục cha đến gốc KB, từ thư mục nguồn, tên file duy nhất trong cùng dự án); không đường dẫn tuyệt đối, không ổ đĩa, không `..` vượt gốc (`references/conventions.md` § 1).
- **Mục lục code**: `build` cho cùng một kết quả byte với cùng nguồn (sắp xếp, không ghi thời gian), nên chạy lại chỉ hiện thay đổi thật. Liên kết trỏ vào tiêu đề `#` theo cách engine tính neo (`slug`, trùng thì thêm `-1`, `-2`), nên `q kb verify --links` không báo lỗi. Đọc C / C++ / Qt, C#, Rust, Go, Python, TypeScript / JavaScript, PowerShell; ngôn ngữ khác ghi là "chưa đọc". Nội dung chuỗi ký tự không đi vào kết quả. `check` xác nhận tên từng ký hiệu có trên dòng của nó.
- **Hook `q hook kb-session`** (lúc mở phiên, `startup` / `clear` / `compact` / `fork`): in một dòng ≤ 200 ký tự chỉ khi có việc: chỉ mục cũ hoặc chưa có, nguồn mới chưa nạp (tối đa 3 phần được nêu tên), yêu cầu đang mở. Không có gì thì không in. Chỉ đọc đường dẫn, ô đường dẫn của `_sources.md` và dòng `Status` của file yêu cầu; không đọc nội dung trang; không ghi gì.
- **Hook `q hook kb-guard`** (tắt mặc định; bật bằng `q setup plugin kb --target . --init-data --guard`): nhắc khi Grep / Glob quét cả KB, và khi kết quả `q kb` cho thấy nguồn cũ hoặc liên kết hỏng tăng; mỗi loại một lần mỗi phiên, ≤ 160 ký tự. Không chặn, không sửa lệnh.

## 5. Cài đặt

Cần: Claude Code; lệnh `q` đi kèm gói `q-core`; `bash` cho hook (Windows: Git Bash).

**Cài gói `q-kb`**:
1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén của bộ Q Kit; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`; `q-core` (mang lệnh `q`) được cài kèm
3. Mở phiên mới trong thư mục dự án, gõ `/q-kb:update <dự án>/<phần>`. Skill cho xem kế hoạch cài (`--init-data`: chỉ đặt cấu hình và mẫu); bạn đồng ý thì mới ghi.

Lệnh cài ghi trong dự án: `.qkb/engine/` (mẫu trang, chính sách mặc định, bảng thuật ngữ chung), `.qkb/config.json`, `.qkb/.gitignore`, `kb.config.json`, bản ghi cài `.qkb/install-record.json` và bản sao lưu `.qkb/backup/`. Lệnh không bao giờ ghi vào `kb/`.

**Cài kiểu thư mục**: `<thư mục bộ>/plugins/q-core/bin/q setup plugin kb --target <dự án>` (chạy thử), thêm `--apply`. Có thêm `.claude/skills/kb-*/`, chương trình `q` trong `.claude/qkit/bin/` và mục hook trong `.claude/settings.json`.

**Chế độ nhóm**: `q setup plugin kb --target . --init-data --mode team --apply`; trên máy người quản lý KB thêm `--manager`. Người khác dùng `/q-kb:request`. `--no-manager` bỏ dấu người quản lý. Cài kiểu thư mục: `kb-update` chỉ được chép trên máy người quản lý; `--manager-folder <thư mục>` (khóa `manager_folder`; `q setup plan` và `q setup apply` cũng nhận tham số này) đặt nó vào một thư mục con của dự án.

**Cùng các gói khác**: chỉ cần `q-core` để có lệnh `q`. Cài thêm gói khác không đổi cách skill ghi.

**Chuyển từ bản 1** (`shared/rename-map.json`): các skill cũ (cập nhật, nạp, thêm, phát hành) đã gộp thành `kb-update` với các chế độ `ingest`, `add`, `publish`. Bản 1 không lên thẳng 4.0 được: lên ai-skills 2.3.1 trước ([chi tiết](../../docs/details.md#nâng-cấp-và-chuyển-từ-tên-cũ)).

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
| `manager_folder` | trống | Cài kiểu thư mục, chế độ nhóm: thư mục nhận skill `kb-update` |
| `skip_skills` | trống | Danh sách skill (`search`, `update`, `index`, `request`) mà bộ cài kiểu thư mục không chép, vì dự án có skill riêng; dòng nhắc đầu phiên cũng không nêu lệnh của chúng; ví dụ `["request"]` |
| `codemap` | trống | Danh sách cây nguồn cho chế độ `codemap` (`references/codemap.md` § 2) |
| `hooks.mode` · `hooks.guard` | `on` · `false` | `on` / `observe` / `off` · nhắc khi dùng công cụ |

### Giới hạn
- Chế độ solo không có rào giữa các phiên: hai phiên cùng ghi có thể đè nhau. Nhiều người ghi thì chuyển sang chế độ nhóm.
- Mục lục code là quét tĩnh: tên và dòng là ứng viên, nguồn vẫn là bằng chứng. File có ngoặc hoặc nhánh tiền xử lý không cân (partial) có thể thiếu ký hiệu.
- `q kb codemap` không đọc `.pyc`, `.bat`, `.sh`, `.java` …: chỉ liệt kê là "chưa đọc".
- Dọn dẹp (khóa đã nhả, bản nháp đã phát hành, thư mục `_rollback/` cũ): mỗi tuần một lần, cần bạn xác nhận (`references/publish.md`).

### Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| Skill dừng, chỉ sang `/q-kb:request` | `mode: team` và máy này không có `.qkb/local/kb-manager.json`. Người quản lý KB chạy lệnh cài với `--mode team --manager --apply` |
| Phát hành bị trả lại | Báo cáo liệt kê liên kết hỏng mới (file, dòng, đường dẫn đã viết). Sửa trong staging rồi chạy `publish` lại |
| Khóa cũ hơn một ngày làm việc | Skill báo cho bạn, không tự xóa (`references/team.md`) |
| File bạn đã sửa không bị bộ cài đè | Bản mới nằm ở `.qkb/pending/` để gộp tay |

### Kiểm thử

Trong repo:
- `cargo test -p qkb` trong `rust/`: công cụ chỉ mục và mục lục code, trên cây nguồn mẫu và kết quả đã lưu.
- Ca kiểm qua Claude Code thật: `tests/smoke/smoke.json` (ca `KB-3`: `/q-kb:update demo/main` → `kb/VERSION` tăng, dòng `[demo/main]` ở đầu `kb/CHANGELOG.md`, liên kết hỏng 0).
