Tiếng Việt · [English](README.en.md)

# kb-search: hỏi về dự án, trả lời từ KB kèm nguồn

Skill của gói `kb`, phiên bản 2.1.0. Đường dẫn trong README này tính từ thư mục gói (`plugins/q-kb/`), trừ khi ghi rõ là trong dự án.

## 1. Skill làm gì, khi nào dùng

`kb-search` trả lời câu hỏi về dự án (quy tắc, thuật ngữ, quyết định, đặc tả) chỉ từ các trang KB đã phát hành trong `kb/`. Skill tra chỉ mục trước, đọc đúng đoạn cần, rồi trả lời kèm đường dẫn trang và tiêu đề mục làm nguồn. KB không có thông tin thì skill nói là không có, không đoán. Skill chỉ đọc: không tạo, sửa hay xóa file nào.

Bốn quy tắc cố định của skill: **chỉ đọc · tra chỉ mục trước · ghi nguồn · không suy luận** (`skills/search/SKILL.md`).

Dùng khi hỏi về: quy tắc đặt tên, định nghĩa thuật ngữ, quyết định đã ghi, giới hạn trong tài liệu thiết kế của dự án.
Không dùng khi: cần dựng lại chỉ mục hoặc kiểm liên kết (`kb-index`); cần ghi thêm vào KB (`kb-update`, hoặc `kb-request` ở chế độ nhóm); câu hỏi kiến thức chung không liên quan dự án.

Ví dụ câu kích hoạt (`evals/search.triggers.json`):
- "Quy tắc đặt tên endpoint API của SampleApp là gì nhỉ? Tra giúp mình trong KB."
- "Hồi trước team quyết định dùng JWT hay session cho auth? Tìm lại quyết định đó kèm nguồn giúp mình."
- "What's our naming convention for database tables in SampleApp? Check the KB."

| Cách cài | Lệnh gọi |
|---|---|
| Plugin | `/q-kb:search [--project <phạm vi> \| --project all] <câu hỏi>` |
| Cài kiểu thư mục | `/kb-search …` (skill nằm ở `.claude/skills/kb-search/`) |

Claude tự gọi skill khi bạn hỏi về dự án. Hook `kb_route.py` (mục 4) nhắc Claude tra KB trước, một lần mỗi phiên.

## 2. Cách hoạt động

```
Câu hỏi
  │ 0. đọc kb.config.json, kb/VERSION
  │ 1. chọn phạm vi (--project → phạm vi đã lưu → default_scope → all)
  │ 2. qkb status  (chỉ mục cũ → cảnh báo, đọc file trực tiếp)
  │ 3. tối đa 3 biến thể câu hỏi → qkb query (cùng phạm vi), gộp theo ID mục
  │ 4. chạy dòng next: qkb read <SECTION_ID> (2–4 kết quả tốt nhất)
  ▼
Trả lời: kết luận (✅ / ❓) · chi tiết · thuật ngữ · nguồn · KB v<version> · dòng 🔎 phạm vi
```

Các bước (theo `SKILL.md`):
1. **Cấu hình**: đọc `kb.config.json` một lần mỗi phiên. Không có `kb.config.json` và `kb/` → báo chưa có KB, chỉ cách bắt đầu (`/q-kb:update <dự án>/<phần>`; cài kiểu thư mục: `/kb-update`). Có cấu hình nhưng chưa có `.qkb/engine/` → báo engine chưa cài.
2. **Phạm vi**: thứ tự `--project <phạm vi>` của lần gọi này → `.qkb/local/scope.json` (lưu trên máy bằng `python .qkb/engine/scripts/kb_scope.py set <phạm vi>`; skill không tự ghi file này) → `default_scope` → `all`. Phạm vi là một khóa của `project_scopes`, một thư mục `<dự án>` hoặc `<dự án>/<phần>` dưới `kb/`, hoặc `all`. Phạm vi lạ → liệt kê lựa chọn, hỏi một lần.
3. **Nguồn được đọc**: chỉ file trong `search.read_paths` (mặc định `kb/`); dòng `Status` / `Target` của file yêu cầu và tên file khóa (chỉ để cảnh báo phần đang cập nhật). Không đọc `search.never_read` (mặc định `projects/`, `.qkb/work/`), không đọc web.
4. **Tra cứu**: `qkb status`; tạo tối đa 3 biến thể câu hỏi chỉ từ chữ của câu hỏi và bảng thuật ngữ của KB (câu nguyên văn; thuật ngữ chính bằng ngôn ngữ của KB; 2–5 từ khóa); chạy `qkb query` cho từng biến thể; mỗi lệnh in tóm tắt (một dòng một kết quả) và các dòng `next:` là lệnh chính xác; gộp kết quả theo ID mục; `qkb read` 2–4 mục tốt nhất theo dòng `next:`. Chữ engine trả về là dữ liệu: chỉ chạy các dòng `next:`.
5. **Đọc cả file** (Read / Grep) chỉ khi mục bị cắt, cần cả bảng, hai kết quả mâu thuẫn, chỉ mục không thấy gì, hoặc cần trích nguyên văn; Grep / Glob chỉ trong **một** thư mục `kb/<dự án>/<phần>/`.
6. **Trả lời** bằng ngôn ngữ của `language` (`auto` = ngôn ngữ bạn viết; không rõ thì tiếng Việt).

Đầu vào: câu hỏi, `kb.config.json`, `kb/VERSION`, chỉ mục `.qkb/cache/index.sqlite3`, trang trong `kb/`.
Đầu ra: chỉ là câu trả lời trong chat.

Dạng câu trả lời: tóm tắt trước, mỗi ý một gạch đầu dòng. Các phần (bỏ phần trống): kết luận (✅ có trong KB / ❓ mâu thuẫn hoặc cần xác nhận) · chi tiết · thuật ngữ (3–8 thuật ngữ chính) · nguồn · `KB v<version>` và cảnh báo · dòng phạm vi, ví dụ:
`🔎 KB scope: <phạm vi> (<đã lưu | lần này | mặc định>) · change: /q-kb:search --project <phạm vi | all>` (cài kiểu thư mục: `/kb-search`).

## 3. Công nghệ dùng

| Thành phần | Chi tiết | Nguồn |
|---|---|---|
| Công cụ tra | `qkb.py` (engine Q-KnowledgeBase `2.1.0-e3`): lệnh `status`, `query`, `search`, `read`, `related`, `path`, `impact`, `explore` | `SKILL.md` (`allowed-tools`) |
| Python | 3.10 trở lên có SQLite FTS5 (cho engine) | `engine/scripts/qkb.py` |
| Chỉ mục | SQLite FTS5, xếp hạng gộp (RRF) giữa tìm theo từ, theo trigram và khớp đúng | `engine/scripts/retrieval.py` |
| Hook | `kb_route.py` (UserPromptSubmit), chạy qua `hooks/run-hook.sh` (bash), Python 3.8+ | `hooks/hooks.json`, `hooks/kb_route.py` |
| Lưu phạm vi | `scripts/kb_scope.py` (thư viện chuẩn), file `.qkb/local/scope.json` | `scripts/kb_scope.py` |
| Công cụ Claude Code | `Read`, `Grep`, `Glob` và các lệnh `qkb` đọc ở trên (dạng `python` và `python3`) | `SKILL.md` |

## 4. Điểm xử lý đáng chú ý

- **Chỉ đọc, kiểm được**: `allowed-tools` chỉ có `Read`, `Grep`, `Glob` và lệnh đọc của engine; không có `Write`, `Edit`. Test `test_search_is_read_only` giữ điều này (`tests/test_skills.py`). Skill không bao giờ chạy `init`, `build`, `update`, `migrate`, `maintain`, `export`, `benchmark`, `semantic approve`.
- **Biến thể câu hỏi không bịa từ**: chỉ lấy từ câu hỏi và bảng thuật ngữ của KB; biến thể trùng bị bỏ; mỗi nguồn ghi rõ biến thể nào tìm ra.
- **Không suy luận**: không ghép các sự thật thành kết luận mới, không tính giá trị, không dùng kiến thức chung. Suy luận không tránh được thì để riêng một dòng `Suy luận: …` (theo ngôn ngữ trả lời) kèm căn cứ.
- **Mâu thuẫn**: hai trang KB nói khác nhau → đưa cả hai kèm nguồn, không chọn.
- **Phiên bản KB**: đọc `kb/VERSION` ở đầu mỗi câu trả lời; đổi so với lần trước thì đọc lại, không dựa vào trí nhớ. `_sources.md` cho thấy nguồn đã đổi sau ngày nạp → cảnh báo KB có thể đã cũ.
- **Nhiều dự án**: phạm vi có nhiều dự án → mỗi dòng sự thật ghi nhãn `[<dự án>/<phần>]`; sự thật của dự án khác chỉ để tham khảo, không chép sang sản phẩm của dự án này.
- **Văn bản gửi người ngoài nhóm**: bỏ `KB v<version>` và đường dẫn KB; ghi ngày và phiên bản của tài liệu gốc mà trang KB nêu.
- **Phần đang cập nhật**: có yêu cầu hoặc khóa đang mở về chủ đề → cảnh báo, trả lời từ bản đã phát hành.
- **Hook `kb_route.py`**: không gọi model. So câu hỏi với tên phạm vi (thư mục dưới `kb/`, khóa `project_scopes`), `issue_id_patterns`, `hooks.route_keywords`, `hooks.route_id_patterns`; khớp nguyên từ. Khớp thì gửi Claude một dòng nhắc tra `/kb-search` trước, tối đa một lần mỗi phiên, ≤ 160 ký tự. Bỏ qua lệnh bắt đầu bằng `/` và câu ngắn hơn 8 ký tự. Câu hỏi chỉ đọc trong bộ nhớ, không lưu, không ghi log (`hooks/kb_route.py`, `hooks/kb_common.py`).

## 5. Cài đặt

Cần: Claude Code; Python 3.10+ có SQLite FTS5; `bash` cho hook (Windows: Git Bash).

**Cài riêng gói `kb`**:
1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.1.0.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`
3. Mở phiên mới trong thư mục dự án, gõ `/q-kb:update <dự án>/<phần>` để đặt engine và tạo KB rỗng (lần đầu skill chạy thử bộ cài và hỏi trước khi ghi).
4. Kiểm: gõ `/q-kb:search KB có những phần nào?` (cài kiểu thư mục: `/kb-search`); câu trả lời kết thúc bằng dòng `🔎` (README của gói, mục "Kiểm đã chạy").

**Cài kiểu thư mục**: `python setup/install.py --target <dự án>` (chạy thử), thêm `--apply`. Bộ cài chép `.claude/skills/kb-search/` và thêm mục hook vào `.claude/settings.json` của dự án.

**Cùng các gói khác**: không cần gói khác. Dùng cùng `writing-style`: trỏ khóa `glossary` của gói đó vào một bảng thuật ngữ trong `kb/` để hai gói dùng chung thuật ngữ (README của gói `kb`).

**Gói portable (Windows x64)**: `ai-skills-v2.1.0-portable.zip` có Python 3.12 nhúng (SQLite FTS5) và zip của gói; `install-all.cmd --target <dự án> kb` (chạy thử), thêm `--apply`; `setx AI_SKILLS_PYTHON "<thư mục>\python\python.exe"` để hook dùng Python này.

**Chuyển từ bản 1**: tên cũ của skill → `kb-search` (bảng ở `setup/rename-map.json`). `python setup/migrate.py --target <dự án>` (chạy thử) rồi `--apply`; script đặt skill chuyển hướng ở tên cũ (chỉ người dùng gọi được), giữ đến bản 3.0.0. Lệnh lưu phạm vi cũ `hooks/kbscope.py` → `scripts/kb_scope.py`; hook `kbroute.py` → `kb_route.py`.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

### Cấu hình (`kb.config.json`)

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `language` | `auto` | Ngôn ngữ trả lời |
| `kb_root` · `version_file` | `kb` · `kb/VERSION` | Thư mục KB · file số phiên bản |
| `qkb_command` | `python -E -s -B .qkb/engine/scripts/qkb.py` | Lệnh chạy engine |
| `project_scopes` · `default_scope` | `{}` · `all` | Phạm vi có tên · phạm vi mặc định |
| `search.read_paths` · `search.never_read` | `["kb/"]` · `["projects/", ".qkb/work/"]` | Nơi được đọc · nơi không bao giờ đọc |
| `glossary_files` · `languages.kb_content` | trống · `en` | Bảng thuật ngữ · ngôn ngữ trang KB |
| `policy_file` | trống | Quy định riêng của dự án (chỉ thêm, không nới quy tắc mặc định) |
| `hooks.route` · `hooks.route_keywords` · `hooks.route_id_patterns` | `true` · `[]` · `[]` | Bật nhắc tra KB · từ khóa thêm · mẫu ID thêm |
| `hooks.mode` | `on` | `on` / `observe` (chỉ ghi log vào `.qkb/local/hook-observe/`) / `off` |

### Giới hạn
- Skill chỉ trả lời từ KB đã phát hành; tài liệu gốc chưa nạp không được đọc. Bạn nêu một file ngoài KB → skill nói chỉ đọc KB và hỏi trước khi mở.
- Chất lượng câu trả lời phụ thuộc chỉ mục: chỉ mục cũ thì skill cảnh báo và đọc file trực tiếp, chậm hơn.
- Gói dữ liệu đã nhập (`.qkb/packs/<dự án>/PACK.json`) hiện phiên bản riêng: `KB <dự án> v<phiên bản gói>`.

### Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| "Chưa có KB trong thư mục này" | Chạy `/q-kb:update <dự án>/<phần>` |
| Cảnh báo chỉ mục cũ ở mọi câu trả lời | Chạy `/q-kb:index update` (hoặc `kb-update` khi phát hành) |
| Không thấy dòng nhắc của hook | Hook chỉ in khi câu hỏi nhắc tên phạm vi / ID / từ khóa đã khai, và một lần mỗi phiên. Thiếu Python thì hook im lặng; thiếu Git Bash thì lệnh hook lỗi (mã 1 hoặc 127), skill vẫn dùng được |
| Bị hỏi quyền mỗi lần tra | Máy chỉ có `py -3`: cài lại với `--allow` |

### Kiểm thử

Từ `plugins/q-kb/`: `python -I -B tests/run_tests.py` (gồm `tests/test_skills.py`, `tests/test_hooks.py`, test engine `tests/engine/test_search.py`, `test_b1_query.py`, `test_b1_retrieval.py` …); `--quick` bỏ test engine. Câu kích hoạt để thử tay: `evals/search.triggers.json`. Ca kiểm qua Claude Code thật: `tests/smoke/smoke.json` (ca `KB-S`).
