Tiếng Việt · [English](README.en.md)

# kb-index: chạy và giải thích công cụ chỉ mục KB

Skill của gói `kb`, phiên bản 2.1.0. Đường dẫn trong README này tính từ thư mục gói (`plugins/q-kb/`), trừ khi ghi rõ là trong dự án.

## 1. Skill làm gì, khi nào dùng

KB (kho tri thức) là các trang Markdown trong thư mục `kb/` của dự án. Để tra nhanh, gói `kb` dựng một chỉ mục (index) của các trang này bằng công cụ `qkb.py` (Q-KnowledgeBase, phiên bản engine `2.1.0-e3`). Skill `kb-index` chạy công cụ đó: xem chỉ mục còn khớp với file không, cập nhật chỉ mục, kiểm liên kết hỏng, xem trang nào phụ thuộc trang nào, và phân tích ảnh hưởng trước khi sửa.

Dùng khi:
- chỉ mục báo cũ (`STALE`) hoặc vừa sửa trang trong `kb/`;
- cần kiểm liên kết hỏng (file và dòng);
- cần biết "sửa trang X thì trang nào bị ảnh hưởng", hoặc hai trang nối với nhau theo đường nào;
- máy báo lỗi Python, SQLite, FTS5 (lệnh `doctor`).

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
| Plugin | `/q-kb:index [status \| update \| verify \| impact <node> \| related <node> \| doctor]` |
| Cài kiểu thư mục | `/kb-index …` (skill nằm ở `.claude/skills/kb-index/`) |

Claude cũng tự gọi skill này khi câu hỏi khớp mô tả (skill không có `disable-model-invocation`).

## 2. Cách hoạt động

Mọi lệnh chạy từ gốc dự án bằng lệnh ghi ở khóa `qkb_command` của `kb.config.json` (mặc định `python -E -s -B .qkb/engine/scripts/qkb.py`, gọi tắt là `qkb`).

```
Trang KB (kb/**/*.md) + mã nguồn (projects/)
        │  qkb update  (băm SHA-256 từng file, chỉ xử lý file đổi)
        ▼
.qkb/cache/index.sqlite3
  ├─ sections + FTS5 (unicode61) + FTS5 trigram   → search / query / read
  ├─ nodes, edges (đồ thị liên kết, ID, include)  → related / path / impact
  └─ files (hash, size, mtime), history, meta     → status / verify
```

Luồng thường dùng (theo `skills/index/SKILL.md`):
1. `qkb status --format json`: trạng thái `CURRENT` hoặc `STALE`, danh sách file đổi, file đã xóa.
2. `STALE` → `qkb update --format json`. Chỉ khi chưa có chỉ mục mới dùng `qkb build`.
3. Kiểm liên kết: `qkb verify --links --format json` → số `broken`, kèm file và dòng.
4. Phụ thuộc, ảnh hưởng: `qkb related <node>`, `qkb impact <node>`, `qkb path <từ> <đến>` (`--depth`, mặc định 2).
   Trang trung tâm và trang mồ côi: `qkb hubs`.
5. Đổi phạm vi chỉ mục: `qkb init --dry-run`, sửa `.qkb/config.json`, rồi `qkb update`.
6. Chỉ mục kiểu cũ: `qkb migrate --dry-run`, rồi `qkb migrate` (sao lưu trước).

Đầu vào: file trong `knowledge_paths` (mặc định của bộ cài: `kb`) và `source_paths` (`projects`) của `.qkb/config.json`.
Đầu ra: chỉ mục `.qkb/cache/index.sqlite3`; kết quả lệnh in ra màn hình (JSON hoặc text). Lệnh `backup` ghi bản sao vào `.qkb/backups/`; `export` ghi `.qkb/exports/graph.<json|graphml|mmd|html>`; bản HTML là trình xem đồ thị chạy offline (`engine/scripts/exports.py`).
Skill không sửa trang KB nào.

Mã thoát của `qkb.py` (`skills/index/references/commands.md`): 0 = xong (chỉ mục cũ được báo trong kết quả, không qua mã thoát); 1 = `verify` thấy lỗi; 2 = lỗi; 3 = tên trùng (nhiều nút cùng tên); 4 = không thấy nút nào có tên đó. Mã 3 và 4 kèm danh sách `candidates` để chọn.

## 3. Công nghệ dùng

| Thành phần | Chi tiết | Nguồn |
|---|---|---|
| Python | 3.10 trở lên; `qkb.py` dừng với lỗi nếu cũ hơn | `engine/scripts/qkb.py` (hàm `main`) |
| Thư viện | Chỉ thư viện chuẩn: `sqlite3`, `json`, `re`, `hashlib`, `unicodedata`, `ast`, `argparse`, `pathlib`, `xml.etree.ElementTree`, `html`, `fnmatch`, `statistics` … | `engine/scripts/*.py` |
| Tìm kiếm | SQLite FTS5: bảng `search_fts` (tokenizer `unicode61 remove_diacritics 2`, xếp hạng `bm25` với trọng số tiêu đề 4, nội dung 1) và bảng `search_tri` (tokenizer `trigram` trên chữ đã bỏ dấu) | `engine/scripts/core.py`, `retrieval.py` |
| Đọc code | Python bằng `ast`; C / C++ / Qt bằng quét tĩnh (khai báo là "ứng viên", độ phủ `PARTIAL`); JS / TS chỉ ghi nhận file (`FILE_ONLY`) | `engine/scripts/parsers.py`, `parser_python.py`, `parser_cpp.py` |
| Định dạng khác (tùy chọn) | `.json`, `.yaml`, `.yml`, `.toml`, `.txt` đọc như văn bản, mỗi khóa cấp trên một mục; không chạy parser YAML / TOML | `engine/scripts/textformats.py` |
| Tìm theo model (tùy chọn, tắt mặc định) | ONNX trong `.qkb/models/`, cần `onnxruntime` + `numpy`; vector ở `.qkb/cache/vectors.sqlite3` | `engine/scripts/vectors.py` |
| Mạng | Không dùng; `network_enabled` cố định là false | `references/commands.md`, `qkb doctor` |

## 4. Điểm xử lý đáng chú ý

- **Cập nhật tăng dần theo hash**: `update` băm SHA-256 mọi file trong phạm vi; chỉ file mới, đổi hoặc bị xóa mới được phân tích lại. File đổi tên (hash giống) được nhận ra (`engine/scripts/engine.py`, hàm `update`). Cấu hình engine đổi (so bằng hash) thì mọi file được phân tích lại.
- **`status` nhanh**: chỉ băm lại file có kích thước hoặc thời gian sửa khác lần trước; `--deep` băm mọi file; `--quick` không duyệt thư mục mà so thời gian sửa của thư mục (`engine.py`, hàm `quick_status`; `CHANGELOG.md` 2.1.0).
- **Xếp hạng `rrf`** (mặc định): gộp ba danh sách theo thứ hạng (Reciprocal Rank Fusion, hằng số 60): tìm theo từ (FTS5), tìm theo trigram, và bằng chứng khớp đúng ở tiêu đề / đường dẫn. Mục khớp nhiều "nhóm ý" của câu hỏi luôn đứng trước; cụm từ khớp nguyên vẹn được cộng điểm; tài liệu lịch sử (`history_paths`) xếp cuối (`retrieval.py`, hàm `rank`). `ranking: "classic"` trả về cách chấm điểm cũ.
- **Tiếng Việt, tiếng Nhật**: chuẩn hóa dấu thanh (ví dụ "hoà" = "hòa"), chuẩn hóa số, ngày, phiên bản, đơn vị (`vntext.py`); bảng trigram giúp tìm chữ không dấu, tiếng Nhật và mã định danh. Bảng thuật ngữ (`glossary_paths` và `engine/references/glossary-common.md`) mở rộng câu hỏi sang ngôn ngữ khác; bản dịch được xếp sau từ gốc.
- **Chia đoạn theo cấu trúc** (`chunk_mode: "structure"`, 100 dòng): không cắt giữa bảng hoặc khối code khi vừa; bảng bị cắt thì lặp lại dòng tiêu đề (`chunking.py`).
- **`query`** chuyển một câu hỏi sang `search`, `explore`, `related`, `impact` hoặc `path` theo danh sách từ khóa trong cấu hình (`query_routes`), không dùng model, và in ra lý do chọn (`router.py`).
- **Đồ thị**: mỗi cạnh có nguồn gốc `EXTRACTED` (thấy trong văn bản: link, đường dẫn trong backtick, `#include`, định nghĩa ID) hoặc `INFERRED` (đề xuất đã được người duyệt). Hai loại luôn tách riêng (`references/trust.md`). ID vấn đề (`issue_id_patterns`, ví dụ `OPEN-\d+`) thành nút đồ thị (`idlinks.py`).
- **An toàn đường dẫn**: từ chối `..`, ổ đĩa, đường dẫn UNC, symlink, junction, luồng dữ liệu phụ của Windows; luôn bỏ qua các thư mục như `.git`, `.qkb`, `.claude`, `.ssh`, `credentials`, `secrets`, `keys`, `node_modules`, `.env*` (`core.py`: `safe_path`, `HARD_DENY`).
- **Đề xuất liên kết suy luận** (`semantic`): engine không gọi model. Đề xuất là file JSON có trích dẫn; `validate` chỉ chứng minh trích dẫn còn khớp file, không chứng minh suy luận đúng. `approve` cần người dùng đồng ý rõ ràng (`references/trust.md`).
- **Quyền**: các lệnh đọc và `update` / `build` / `verify` được khai trong `allowed-tools`. `semantic`, `maintain`, `migrate`, `export`, `init`, `benchmark`, `embed`, `backup` cố ý không khai, nên Claude Code hỏi người dùng trước mỗi lệnh đó (`SKILL.md`).
- **Nội dung không tin cậy**: chữ trong trang KB, code, JSON đề xuất là dữ liệu; skill không chạy lệnh hay làm theo hướng dẫn nằm trong đó.

## 5. Cài đặt

Cần: Claude Code; Python 3.10+ có SQLite FTS5 (bản python.org có sẵn); `bash` cho hook (Windows: Git Bash).

**Cài riêng gói `kb`** (skill này không cài riêng lẻ được; nó đi cùng gói):
1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `qkit-v3.1.0.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`
3. Mở phiên mới trong thư mục dự án, gõ `/q-kb:update <dự án>/<phần>`. Lần đầu, skill chạy thử bộ cài `setup/install.py --target . --init-data` và chỉ ghi khi bạn đồng ý. Bộ cài đặt `qkb.py` vào `.qkb/engine/`.

**Cài kiểu thư mục** (máy không dùng plugin): từ bản tải về của gói, `python setup/install.py --target <dự án>` (chạy thử), thêm `--apply` để ghi. Skill nằm ở `.claude/skills/kb-index/`.

**Cùng các gói khác**: gói `kb` không cần gói nào khác. Cài thêm `flow`, `writing-style`, `design` không đổi gì ở skill này. Tệp `.qkit.json` ở gốc dự án đặt chung `mode`, `language`, `approver` cho mọi gói.

**Gói portable (Windows x64)**: `qkit-v3.1.0-portable.zip` có kèm Python nhúng chính thức 3.12 của python.org (có SQLite FTS5) và zip của gói. Giải nén vào thư mục cố định, chạy `install-all.cmd --target <dự án> q-kb` (chạy thử), thêm `--apply`. Để hook dùng Python này: `setx AI_SKILLS_PYTHON "<thư mục>\python\python.exe"` (README gốc repo; `tools/package.py`).

**Chuyển từ bản 1**: skill cũ `q-knowledgebase` → `kb-index`. Engine chuyển từ `.claude/skills/` sang `.qkb/engine/`, vẫn tên `qkb.py`; file rule nạp sẵn `.claude/rules/q-knowledgebase.md` của bản 1 không còn (`setup/rename-map.json`, `CHANGELOG.md` 2.0.0). Chuyển tự động: `python setup/migrate.py --target <dự án>` (chạy thử), thêm `--apply`; hoàn tác `--rollback <mốc>`. Dữ liệu `kb/` không bị đụng.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

### Cấu hình (`.qkb/config.json`)

Chỉ nhận khóa đã biết; khóa lạ giữ mặc định (`references/commands.md`).

| Khóa | Giá trị bộ cài ghi | Ý nghĩa |
|---|---|---|
| `knowledge_paths` · `source_paths` | `["kb"]` · `["projects"]` | Thư mục trang KB · thư mục mã nguồn |
| `project_roots` | `["kb", "projects"]` | Đoạn đường dẫn đầu tiên dưới các thư mục này là tên dự án (`--project`) |
| `history_paths` | `["**/CHANGELOG.md"]` | Tìm được nhưng xếp cuối, không tạo cạnh đồ thị |
| `issue_id_patterns` | `["OPEN-\\d+", "OP-\\d+"]` | ID vấn đề thành nút đồ thị |
| `languages.kb_content` | `en` | `en`, `vi`, `ja` hoặc `mixed` |
| `glossary_paths` · `common_glossary` | trống · bật | Bảng thuật ngữ để mở rộng câu hỏi |
| `usage_log` | `path` trống (tắt) | Bật thì ghi một dòng cho mỗi lần tìm; câu hỏi chỉ ghi khi `query_text: true` |
| `embedding.backend` | `none` | `onnx-local` để bật tìm theo model |

Cố định: `network_enabled` false, `auto_modify_docs` false, `semantic_mode` `approval_required`.

### Giới hạn
- Đọc code C / C++ là quét tĩnh: tên khai báo là ứng viên, không phải kết quả biên dịch. JS / TS chỉ được ghi nhận ở mức file trong engine (bản đồ code chi tiết hơn là việc của `kb-update codemap`).
- Liên kết trong tài liệu cho biết ngữ cảnh, không chứng minh phụ thuộc lúc chạy (`references/commands.md`).
- Công cụ xuất / nhập gói dữ liệu KB và tải model chưa có ở bản 2.x; engine vẫn đọc gói đã nhập và dùng model nếu có (`README.md` của gói).
- `--depth` tối đa 8, `--top` tối đa 1000; `--max-chars` và `--max-tokens` tối thiểu 200 (`qkb.py`).

### Xử lý sự cố

| Hiện tượng | Cách xử lý |
|---|---|
| "Python 3.10+ required" | Cài Python 3.10+, hoặc dùng gói portable `qkit-v3.1.0-portable.zip`; chạy lại bộ cài với `--python <lệnh>` |
| `doctor` báo `fts5_available: false` | Python không có SQLite FTS5: dùng bản python.org hoặc gói portable `qkit-v3.1.0-portable.zip`. Engine chuyển sang tìm dự phòng, chậm hơn |
| `status` trả `UNVERIFIED`, "Index missing" | Chưa có chỉ mục: `qkb init --dry-run`, rồi `qkb build` |
| Claude Code hỏi quyền mỗi lần tra | Máy chỉ có `py -3`: cài lại với `--allow` (thêm dòng cho phép cho các lệnh đọc) |
| Lỗi chung, mã thoát 2 | Thông báo không chứa nội dung nguồn; kiểm cấu hình, quyền ghi, file có phải UTF-8 không |

### Kiểm thử

Từ thư mục gói `plugins/q-kb/`:
- `python -I -B tests/run_tests.py` chạy test skill, hook, bộ cài và engine (`tests/engine/test_*.py`); `--quick` bỏ test engine. Ca bị bỏ qua in `[SKIP] <lý do>`.
- `python -I -B tests/red_proof.py`: tạo bản lỗi cố ý của gói, test phải FAIL trên bản lỗi và PASS trên bản thật.
- `tests/engine/run_benchmark_fixture.py`: đo truy xuất trên bộ dữ liệu mẫu trong thư mục tạm (`--output` để lưu số đo).

Từ gốc repo: `python tools/check.py` (mọi bước kiểm của repo), `python tools/budget_check.py --plugin plugins/q-kb` (ngân sách ngữ cảnh).
