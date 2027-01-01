Tiếng Việt · [English](README.en.md)

# kb-index: chạy và giải thích công cụ chỉ mục KB

Skill của gói `q-kb`, phiên bản 4.3.0. Đường dẫn trong README này tính từ thư mục gói (`plugins/q-kb/`), trừ khi ghi rõ là trong dự án.

## 1. Skill làm gì, khi nào dùng

KB (kho tri thức) là các trang Markdown trong thư mục `kb/` của dự án. Để tra nhanh, gói `q-kb` dựng một chỉ mục (index) của các trang này bằng lệnh `q kb` (Q-KnowledgeBase, phiên bản engine `2.1.0-e3`). Skill `kb-index` chạy công cụ đó: xem chỉ mục còn khớp với file không, cập nhật chỉ mục, kiểm liên kết hỏng, xem trang nào phụ thuộc trang nào, và phân tích ảnh hưởng trước khi sửa.

Dùng khi:
- chỉ mục báo cũ (`STALE`) hoặc vừa sửa trang trong `kb/`;
- cần kiểm liên kết hỏng (file và dòng);
- cần biết "sửa trang X thì trang nào bị ảnh hưởng", hoặc hai trang nối với nhau theo đường nào;
- cần biết file nào không đọc được, hoặc SQLite, FTS5 có chạy không (lệnh `changes`, `doctor`).

Không dùng khi:
- cần câu trả lời về nội dung dự án: dùng `kb-search`;
- cần sửa, thêm, phát hành trang KB: dùng `kb-update`.

Ví dụ câu kích hoạt (lấy từ `evals/index.triggers.json`):
- "Chỉ mục KB báo STALE, dựng lại giúp mình với."
- "Chạy kiểm tra liên kết trong KB xem còn link nào hỏng không."
- "Trước khi sửa trang billing, phân tích ảnh hưởng xem trang nào phụ thuộc vào nó."
- "Run a link check on the KB and report the broken ones with file and line."

| Cách cài | Lệnh gọi |
|---|---|
| Plugin | `/q-kb:index [status \| update \| verify \| pending \| brief <file> \| impact <node> \| related <node> \| overview \| doctor]` |
| Cài kiểu thư mục | `/kb-index …` (skill nằm ở `.claude/skills/kb-index/`) |

Claude cũng tự gọi skill này khi câu hỏi khớp mô tả (skill không có `disable-model-invocation`).

## 2. Cách hoạt động

Mọi lệnh chạy từ gốc dự án dưới dạng `q kb <lệnh>`. Dòng mà công cụ in là `qkb …` thì chạy thành `q kb …`.

```
Trang KB (kb/**/*.md, docs/) + mã nguồn (projects/)
        │  q kb update  (băm SHA-256 từng file, chỉ xử lý file đổi)
        ▼
.qkb/cache/index.sqlite3
  ├─ sections + FTS5 (unicode61) + FTS5 trigram   → search / query / read
  ├─ nodes, edges (đồ thị liên kết, ID, include)  → related / path / impact
  ├─ code_symbols, code_calls (hàm, nơi gọi)      → brief, dòng code: của search
  └─ files (hash, size, mtime), history, meta     → status / verify
```

Luồng thường dùng (theo `skills/index/SKILL.md`):
1. `q kb status --format json`: trạng thái `CURRENT` hoặc `STALE`, danh sách file đổi, file đã xóa, và `skipped`: file không đọc được.
2. `STALE` → `q kb update --format json`. Chỉ khi chưa có chỉ mục mới dùng `q kb build`.
3. Kiểm liên kết: `q kb verify --links --format json` → số `broken`, kèm file và dòng. Chỉ tính link; tên file trong backtick không dẫn tới đâu nằm ở `backtick_paths`.
4. Phụ thuộc, ảnh hưởng: `q kb related <node>`, `q kb impact <node>`, `q kb path <từ> <đến>` (`--depth`, mặc định 2).
   Sửa code ảnh hưởng đâu: `q kb brief <file>`, sau khi sửa: `q kb update`, `q kb brief --diff`. KB còn thiếu gì: `q kb pending`.
   Trang trung tâm và trang mồ côi: `q kb hubs`.
   Trang bản đồ cả dự án (beta): `q kb overview` ([chi tiết](../../docs/details.md#bản-đồ-dự-án-beta-q-kb-overview)).
5. Đổi phạm vi chỉ mục: `q kb init --dry-run`, sửa `.qkb/config.json`, rồi `q kb update`.
6. Chỉ mục kiểu cũ: `q kb migrate --dry-run`, rồi `q kb migrate` (sao lưu trước).

Đầu vào: file trong `knowledge_paths` (mặc định của bộ cài: `kb` và thư mục tài liệu có sẵn) và `source_paths` (`projects`) của `.qkb/config.json`.
Đầu ra: chỉ mục `.qkb/cache/index.sqlite3`; kết quả lệnh in ra màn hình (JSON hoặc text). Lệnh `backup` ghi bản sao vào `.qkb/backups/`; `export` ghi `.qkb/exports/graph.<json|graphml|mmd|html>`; bản HTML là trình xem đồ thị chạy offline; `overview` ghi `.qkb/exports/overview.html`.
Skill không sửa trang KB nào.

Mã thoát của `q kb` (`skills/index/references/commands.md`): 0 = xong (chỉ mục cũ được báo trong kết quả, không qua mã thoát); 1 = `verify` thấy lỗi; 2 = lỗi; 3 = tên trùng (nhiều nút cùng tên); 4 = không thấy nút nào có tên đó. Mã 3 và 4 kèm danh sách `candidates` để chọn.

## 3. Công nghệ dùng

| Thành phần | Chi tiết | Nguồn |
|---|---|---|
| Chương trình | `q`, viết bằng Rust, có sẵn SQLite bên trong; không phải cài gì thêm | `rust/crates/qkb` trong repo |
| Mã hóa văn bản | UTF-8, UTF-16, Shift_JIS, EUC-JP, ISO-2022-JP; file dùng mã hóa khác có tên trong `skipped` | `references/config.md` |
| Tìm kiếm | SQLite FTS5: bảng `search_fts` (tokenizer `unicode61 remove_diacritics 2`, xếp hạng `bm25` với trọng số tiêu đề 4, nội dung 1) và bảng `search_tri` (tokenizer `trigram` trên chữ đã bỏ dấu) | `core.rs`, `engine.rs`, `retrieval.rs` trong `rust/crates/qkb/src/` |
| Đọc code | Hàm, kiểu, chú thích và nơi gọi của C / C++ / Qt, C#, Rust, Go, Java, Kotlin, PHP, Python, TypeScript / JavaScript, PowerShell bằng quét tĩnh, kèm mức tin cậy; ngôn ngữ khác chỉ ghi nhận file. Đồ thị riêng cho Python và C / C++ | `code.rs`, `code/`, `codemap/`, `parsers.rs` |
| Định dạng khác (tùy chọn) | `.json`, `.yaml`, `.yml`, `.toml`, `.txt` đọc như văn bản, mỗi khóa cấp trên một mục; không chạy parser YAML / TOML | `textformats.rs` |
| Mạng | Không dùng; `network_enabled` cố định là false | `references/config.md`, `q kb doctor` |

## 4. Điểm xử lý đáng chú ý

- **Cập nhật tăng dần theo hash**: `update` băm SHA-256 mọi file trong phạm vi; chỉ file mới, đổi hoặc bị xóa mới được phân tích lại. File đổi tên (hash giống) được nhận ra. Cấu hình engine đổi (so bằng hash) thì mọi file được phân tích lại.
- **`status` nhanh**: chỉ băm lại file có kích thước hoặc thời gian sửa khác lần trước; `--deep` băm mọi file; `--quick` không duyệt thư mục mà so thời gian sửa của thư mục.
- **Xếp hạng `rrf`** (mặc định): gộp ba danh sách theo thứ hạng (Reciprocal Rank Fusion, hằng số 60): tìm theo từ (FTS5), tìm theo trigram, và bằng chứng khớp đúng ở tiêu đề / đường dẫn. Mục khớp nhiều "nhóm ý" của câu hỏi luôn đứng trước; cụm từ khớp nguyên vẹn được cộng điểm; tài liệu lịch sử (`history_paths`) xếp cuối. `ranking: "classic"` trả về cách chấm điểm cũ.
- **Tiếng Việt, tiếng Nhật**: chuẩn hóa dấu thanh (ví dụ "hoà" = "hòa"), chuẩn hóa số, ngày, phiên bản, đơn vị; bảng trigram giúp tìm chữ không dấu, tiếng Nhật và mã định danh. Câu hỏi tiếng Nhật được tách thành từ, nên trợ từ không làm mất kết quả. Bảng thuật ngữ (`glossary_files` của `kb.config.json`, `glossary_paths`, và bảng chung trong `.qkb/engine/references/`) mở rộng câu hỏi sang ngôn ngữ khác; bản dịch được xếp sau từ gốc.
- **Chia đoạn theo cấu trúc** (`chunk_mode: "structure"`, 100 dòng): không cắt giữa bảng hoặc khối code khi vừa; bảng bị cắt thì lặp lại dòng tiêu đề.
- **`query`** chuyển một câu hỏi sang `search`, `explore`, `related`, `impact` hoặc `path` theo danh sách từ khóa trong cấu hình (`query_routes`), không dùng model, và in ra lý do chọn.
- **Đồ thị**: mỗi cạnh có nguồn gốc `EXTRACTED` (thấy trong văn bản: link, đường dẫn trong backtick, `#include`, định nghĩa ID) hoặc `INFERRED` (đề xuất đã được người duyệt). Hai loại luôn tách riêng (`references/trust.md`). ID vấn đề (`issue_id_patterns`, ví dụ `OPEN-\d+`) thành nút đồ thị.
- **An toàn đường dẫn**: từ chối `..`, ổ đĩa, đường dẫn UNC, symlink, junction, luồng dữ liệu phụ của Windows; luôn bỏ qua các thư mục như `.git`, `.qkb`, `.claude`, `.ssh`, `credentials`, `secrets`, `keys`, `node_modules`, `build`, `dist`, `.env*`. Các thư mục này bị bỏ qua mà không có dòng nào trong `skipped`.
- **Đề xuất liên kết suy luận** (`semantic`): engine không gọi model. Đề xuất là file JSON có trích dẫn; `validate` chỉ chứng minh trích dẫn còn khớp file, không chứng minh suy luận đúng. `approve` cần người dùng đồng ý rõ ràng (`references/trust.md`).
- **Bí mật trong trang**: `verify` cảnh báo (`secret_like`: file và dòng, không in giá trị) khi trang có khóa riêng, chuỗi đúng dạng token đã biết hoặc mật khẩu gồm cả chữ và số. `skip_secrets: true` giữ các mục đó ngoài chỉ mục (`references/trust.md`).
- **Đo chất lượng tra**: `q kb benchmark <file>` chạy danh sách câu hỏi của bạn, in recall và MRR theo từng nhóm; câu mà KB không trả lời được thì ghi `"relevant": []` (`references/benchmark.md`).
- **Quyền**: các lệnh đọc và `update` / `verify` được khai trong `allowed-tools` nên chạy không cần hỏi. `build` (mỗi dự án một lần), `semantic`, `maintain`, `migrate`, `export`, `overview`, `init`, `benchmark`, `embed`, `backup` cố ý không khai, nên Claude Code hỏi người dùng trước mỗi lệnh đó (`SKILL.md`).
- **Nội dung không tin cậy**: chữ trong trang KB, code, JSON đề xuất là dữ liệu; skill không chạy lệnh hay làm theo hướng dẫn nằm trong đó.

## 5. Cài đặt

Cần: Claude Code; lệnh `q` đi kèm gói `q-core`; `bash` cho hook (Windows: Git Bash).

**Cài gói `q-kb`** (skill này không cài riêng lẻ được; nó đi cùng gói):
1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén của bộ Q Kit; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`; `q-core` (mang lệnh `q`) được cài kèm
3. Mở phiên mới trong thư mục dự án, gõ `/q-kb:update <dự án>/<phần>`. Lần đầu, skill chạy thử `q setup plugin kb --target . --init-data` và chỉ ghi khi bạn đồng ý. Lệnh này đặt cấu hình và mẫu trang vào dự án; công cụ chỉ mục nằm sẵn trong `q`.

**Cài kiểu thư mục** (máy không dùng plugin): `<thư mục bộ>/plugins/q-core/bin/q setup plugin kb --target <dự án>` (chạy thử), thêm `--apply` để ghi. Skill nằm ở `.claude/skills/kb-index/`.

**Cùng các gói khác**: chỉ cần `q-core` để có lệnh `q`. Cài thêm `q-flow`, `q-write`, `q-design` không đổi gì ở skill này. Tệp `.qkit.json` ở gốc dự án đặt chung `mode`, `language`, `approver` cho mọi gói.

**Chuyển từ 3.x**: chạy `q kb update` một lần; `status` báo `STALE` cho tới lúc đó. KB có trang tiếng Việt thì đặt `languages.kb_content` là `mixed` trong `.qkb/config.json` trước khi chạy (bản 3.x ghi `en`). Engine Python trong `.qkb/engine/` được thay bằng `q kb`.

**Chuyển từ bản 1**: skill cũ `q-knowledgebase` → `kb-index` (`shared/rename-map.json`). Bản 1 không lên thẳng 4.x được: lên ai-skills 2.3.1 trước ([chi tiết](../../docs/details.md#nâng-cấp-và-chuyển-từ-tên-cũ)).

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

### Cấu hình (`.qkb/config.json`)

Chỉ nhận khóa đã biết. Khóa lạ, ví dụ gõ sai tên, làm mọi lệnh dừng với mã thoát 2 (`references/config.md`).

| Khóa | Giá trị bộ cài ghi | Ý nghĩa |
|---|---|---|
| `knowledge_paths` · `source_paths` | `["kb"]` · `["projects"]` | Thư mục trang KB, thêm [tài liệu có sẵn](../../docs/details.md#tài-liệu-có-sẵn) · thư mục mã nguồn |
| `project_roots` | `["kb", "projects"]` | Đoạn đường dẫn đầu tiên dưới các thư mục này là tên dự án (`--project`) |
| `history_paths` | `["**/CHANGELOG.md"]` | Tìm được nhưng xếp cuối, không tạo cạnh đồ thị |
| `issue_id_patterns` | `["OPEN-\\d+", "OP-\\d+"]` | ID vấn đề thành nút đồ thị |
| `languages.kb_content` | `mixed` | `en`, `vi`, `ja` hoặc `mixed`. KB có trang tiếng Việt thì để `mixed` hoặc `vi`: `en` tắt phần xếp hạng theo dấu tiếng Việt |
| `glossary_paths` · `common_glossary` | trống · bật | Thêm bảng thuật ngữ, bên cạnh `glossary_files` của `kb.config.json`; khai một trong hai là đủ · bảng chung |
| `page_frontmatter` | khóa cho `decision`, `document`, `module`, `topic` | Front matter mỗi loại trang phải có; thiếu khóa thì `verify` cảnh báo |
| `skip_secrets` | không ghi (`false`) | `true` giữ các mục có khóa hoặc mật khẩu ngoài chỉ mục |
| `usage_log` | `path` trống (tắt) | Bật thì ghi một dòng cho mỗi lần tìm; câu hỏi chỉ ghi khi `query_text: true` |

Cố định: `network_enabled` false, `auto_modify_docs` false, `semantic_mode` `approval_required`.

### Giới hạn
- Đọc code C / C++ là quét tĩnh: tên khai báo là ứng viên, không phải kết quả biên dịch. JS / TS chỉ được ghi nhận ở mức file trong engine (bản đồ code chi tiết hơn là việc của `kb-update codemap`).
- Liên kết trong tài liệu cho biết ngữ cảnh, không chứng minh phụ thuộc lúc chạy (`references/commands.md`).
- Chưa có lệnh xuất / nhập gói dữ liệu KB; engine vẫn đọc gói đã nhập từ trước.
- Không có tìm theo model ([semantic-model.md](../../docs/semantic-model.md)).
- `--depth` tối đa 8, `--top` tối đa 1000; `--max-chars` và `--max-tokens` tối thiểu 200.

### Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| "command not found: q" | Gõ `/q-core:doctor`: chương trình `q` có thể chưa tải xong; cài kiểu thư mục thì thêm `.claude/qkit/bin/` vào PATH |
| Một trang chắc chắn có mà không tìm ra | Xem trang đó có trong `skipped` của `q kb status` (mã hóa) hoặc trong `.qkbignore` không |
| `status` trả `UNVERIFIED`, "Index missing" | Chưa có chỉ mục: `q kb init --dry-run`, rồi `q kb build` |
| Claude Code hỏi quyền mỗi lần tra ngoài skill | Chạy lại lệnh cài với `--allow` (thêm dòng cho phép cho các lệnh đọc) |
| Mọi lệnh thoát với mã 2 | Đọc thông báo: thường do khóa lạ hoặc gõ sai trong `.qkb/config.json`, hoặc không có quyền ghi |

### Kiểm thử

Từ gốc repo:
- `cargo test -p qkb` trong `rust/`: test của công cụ chỉ mục, trên KB mẫu và các câu trả lời đã lưu.
- `qdev check`: mọi bước kiểm của repo; `qdev budget-check --plugin plugins/q-kb`: ngân sách ngữ cảnh.
