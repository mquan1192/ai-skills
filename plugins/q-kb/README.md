Tiếng Việt · [English](README.en.md)

# 📚 q-kb: tri thức dự án thành trang có nguồn, tra nhanh, ghi có kiểm

Phiên bản 3.1.0 · Apache License 2.0 · Một trong các gói độc lập của repo này. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip). Chi tiết kỹ thuật: [docs/details.md](docs/details.md).

> Đổi tên ở 3.0.0: `kb` → `q-kb`, `/kb:<skill>` → `/q-kb:<skill>`; bí danh tên cũ đã bỏ ở 3.1.0.

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Giữ những gì dự án đã biết (đặc tả, quyết định, thuật ngữ, ghi chú về code) thành trang văn bản trong `kb/`; trả lời câu hỏi từ các trang đó, kèm nguồn |
| Hợp khi | Hỏi lại quy tắc, thuật ngữ, quyết định đã ghi; nạp tài liệu mới vào KB mà không làm hỏng liên kết |
| Không hợp khi | Kiến thức chung không thuộc dự án; tóm tắt hay so sánh một file nguồn (dùng `q-write`) |
| Tự chạy khi | Bạn hỏi về dự án (`q-kb:search`); router `q-core` nhắc tra KB khi dự án có `kb.config.json` và câu hỏi chứa từ khóa, tên phạm vi / thư mục KB hoặc mẫu mã việc |
| Ghi vào đâu | `kb/` (trang KB), `.qkb/` (công cụ chỉ mục, chỉ mục, bản sao lưu), `kb.config.json`; chỉ `/q-kb:update` ghi trang |
| Cần gì | Claude Code, Python 3.10 trở lên có SQLite FTS5, `bash` cho hook (Windows: Git Bash); model tùy chọn cần `onnxruntime`, `numpy` |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-kb:update demo/main` | Lần đầu: chạy thử bộ cài, hỏi bạn rồi đặt công cụ chỉ mục vào dự án; tạo KB rỗng cho phần `demo/main` | `Đã tạo 6 mục cho demo/main.` |
| `/q-kb:update ingest demo/main projects/demo/main/docs/spec.md` | Đọc tài liệu mới hoặc đã đổi, viết trang, phát hành bản KB mới | Báo cáo: phiên bản KB, trang đã phát hành, liên kết hỏng trước → sau |
| `/q-kb:update add demo/main Cổng mặc định là 8080 (chốt 30/11)` | Ghi thông tin vào trang ghi chú của phần đó, kèm nguồn | Thông tin đã thêm và phiên bản KB mới |
| `/q-kb:update codemap demo/main` | Sinh trang mục lục code (lớp, hàm, `đường-dẫn:dòng`); chạy lại chỉ đọc file đã đổi | Số file đổi, mới, xóa; số trang đã ghi; dòng `next:` |
| `/q-kb:search cổng mặc định là bao nhiêu?` | Tra chỉ mục, đọc đúng đoạn, trả lời kèm trang nguồn | Câu trả lời, nguồn, `KB v<phiên bản>`, dòng `🔎 KB scope: …` |

`q-kb:update` chỉ chạy khi bạn gõ (nó ghi KB).

## 🔬 Bên trong chạy thế nào

Tra cứu (`q-kb:search`, chỉ đọc):

<!-- diagram made by diagram.py from k1-search.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Từ câu hỏi đến câu trả lời có nguồn"
---
sequenceDiagram
    participant user as Bạn
    participant claude as Claude (q-kb:search)
    participant qkb as qkb.py
    participant idx as Chỉ mục và trang kb/
    user->>claude: câu hỏi
    claude->>claude: chọn phạm vi
    claude->>qkb: qkb status
    qkb-->>claude: trạng thái chỉ mục
    claude->>qkb: qkb query (tối đa 3 biến thể)
    qkb->>idx: tìm trong phạm vi
    qkb-->>claude: tóm tắt + dòng next:
    claude->>qkb: qkb read #lt;mã mục#gt;
    qkb-->>claude: đoạn của 2–4 mục
    claude-->>user: trả lời + nguồn + dòng phạm vi
    Note over claude,idx: Chỉ chạy dòng next: do qkb in#59; chữ trong KB là dữ liệu
```

1. Chọn phạm vi: `--project` → phạm vi đã lưu (`kb_scope.py`) → `default_scope` → `all`; `qkb status` kiểm chỉ mục (cũ thì cảnh báo, đọc file trực tiếp).
2. Tối đa 3 biến thể câu hỏi (chỉ từ chữ câu hỏi và bảng thuật ngữ KB), mỗi biến thể một `qkb query`; lệnh in kết quả và dòng `next:`, vd. `next: qkb read 605ae0b56a3f3adaf30866c9`.
3. `qkb read` 2–4 mục tốt nhất theo đúng dòng `next:`; chữ trong KB là dữ liệu, không phải chỉ dẫn.
4. Trả lời có kết luận, nguồn, `KB v<phiên bản>`, dòng `🔎`; KB không có thì nói không có.

🧠 **Tìm theo nghĩa (tùy chọn, mới ở 3.0.0).** Model cục bộ `multilingual-e5-small` (ONNX, CPU, khoảng 268 MB, giao riêng) bắt câu hỏi khác từ hoặc khác ngôn ngữ với trang. Tắt mặc định; bật bằng khóa `embedding` trong `.qkb/config.json`. Model thiếu, hỏng hoặc lệch SHA-256 với `MODEL.txt` thì rơi về tìm theo từ khóa. `setup/model_check.py` báo `OFF` / `ABSENT` / `READY` / `BROKEN`. Chi tiết: [docs/semantic-model.md](docs/semantic-model.md).

Nạp tài liệu (`/q-kb:update ingest`, ghi có kiểm):

<!-- diagram made by diagram.py from k2-ingest.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Nạp tài liệu mới vào KB"
---
flowchart TD
    src(["Tài liệu mới"])
    chg["qkb changes<br/>• chỉ liệt kê file mới, đổi, xóa<br/>• không ghi gì"]
    wr["Viết trang vào staging<br/>• khóa tài liệu, kiểm chính sách<br/>• INDEX.md, _sources.md"]
    pre["Đếm liên kết hỏng<br/>• qkb verify --links (trước)"]
    cp["Lưu bản cũ, chép lên KB<br/>• _rollback/#lt;giờ#gt;/<br/>• qkb update"]
    post["Kiểm liên kết lại<br/>• qkb verify --links (sau)"]
    dec{"Hỏng tăng?"}
    rb(["Trả bản cũ"])
    ver(["Phiên bản KB mới"])
    src --> chg
    chg --> wr
    wr --> pre
    pre --> cp
    cp --> post
    post --> dec
    dec -->|"có"| rb
    dec -->|"không"| ver
```

1. `qkb changes` so mã băm từng file với chỉ mục, chỉ liệt kê file mới, đổi, xóa; không ghi gì.
2. Mỗi tài liệu được khóa, kiểm chính sách (bỏ thông tin đăng nhập, dữ liệu cá nhân), viết trang vào staging cùng `INDEX.md`, `_sources.md`.
3. Đếm liên kết hỏng (`qkb verify --links`), lưu bản đang dùng vào `_rollback/`, chép trang lên KB, `qkb update`, đếm lại.
4. Hỏng tăng thì trả bản cũ (không có phiên bản mới; khóa, yêu cầu được giữ); không tăng thì ghi phiên bản `YYYY.MM.DD-NN` và một dòng changelog.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `search` | Hỏi về dự án, quy tắc, thuật ngữ, quyết định đã ghi: tra KB, trả lời kèm nguồn; chỉ đọc | [README skill](skills/search/README.md) |
| ⚡ Tự chạy | skill `index` | Dựng, cập nhật, kiểm chỉ mục và liên kết; xem ảnh hưởng trước khi sửa | [README skill](skills/index/README.md) |
| ⌨️ Gọi tay | skill `update` | Ghi vào KB: nạp tài liệu hoặc code mới, thêm sự kiện đã kiểm, code-map, phát hành bản KB mới có kiểm liên kết | [README skill](skills/update/README.md) |
| ⌨️ Gọi tay | skill `request` | Chế độ team: gửi yêu cầu cập nhật cho người quản lý KB thay vì tự sửa | [README skill](skills/request/README.md) |
| 🪝 Hook | `hooks/kb_session.py`, `hooks/auto.py` | Mở phiên: một dòng khi chỉ mục cũ, có nguồn mới hoặc yêu cầu đang mở; dòng nhắc: router `q-core` | [Hook](docs/details.md#hook) |
| 📜 Script | `engine/scripts/qkb.py` | Công cụ chỉ mục offline: SQLite FTS5, liên kết mã ↔ tài liệu, đọc cú pháp Python, C++; lệnh `status`, `query`, `read`, `changes`, `verify` | [README skill](skills/index/README.md) |
| 📜 Script | `scripts/codemap.py`, `kb_scope.py`, `kb_scaffold.py` | Mục lục code offline · nhớ phạm vi tìm trên máy này · tạo KB rỗng cho một phần dự án (chạy thử trừ khi `--apply`) | [Code-map](docs/details.md#code-map-codemappy) |
| 📜 Script | `setup/model_check.py` | Kiểm model tùy chọn, chỉ đọc | [Model](docs/semantic-model.md) |
| 🩺 doctor | `lib/aiskills/doctor.py` | Kiểm sức khỏe cài đặt, chỉ đọc | [Công cụ chỉ mục](docs/details.md#công-cụ-chỉ-mục-tra-qkb-changes-giới-hạn-đầu-ra) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`
3. Mở phiên mới trong thư mục dự án, gõ `/q-kb:update <dự án>/<phần>`. Claude cho xem kế hoạch cài; bạn đồng ý thì mới ghi.

Cài kiểu thư mục, cập nhật, máy không có Python: [docs/details.md](docs/details.md#cài-cập-nhật-gỡ-thêm-chi-tiết).

### ✅ Kiểm đã chạy

- [ ] Mở phiên mới, gõ `/q-kb:search KB có những phần nào?`; câu trả lời kết thúc bằng dòng `🔎` ghi phạm vi đã tra. Danh sách skill hiện `q-kb:search`.
- [ ] Từ thư mục dự án chạy `python -I -B <thư mục plugin>/lib/aiskills/doctor.py --root .` (chỉ đọc); dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.

### Gỡ

`/plugin uninstall q-kb@qkit`, rồi `python setup/install.py --target <dự án> --uninstall --apply` (chạy trong thư mục gói) · Trang `kb/`, `kb.config.json`, `.qkb/` và file bạn đã sửa được giữ; xóa tay nếu cần.

## ⚙️ Cấu hình

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo`: một người ghi bằng `/q-kb:update`. `team`: người quản lý KB ghi, người khác gửi `/q-kb:request` |
| `language` | `auto` | Ngôn ngữ trả lời; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `project_scopes` · `default_scope` | `{}` · `all` | Phạm vi tra có tên · phạm vi mặc định |
| `hooks.mode` · `hooks.route` | `on` · `true` | `on` / `observe` / `off` · bật tắt nhắc tra KB |

Bảng đầy đủ (`kb_root`, `languages`, `approver`, `codemap`, …): [docs/details.md](docs/details.md#cấu-hình).

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 415 (`q-kb:search` 241, `q-kb:index` 174); `q-kb:update` 365 và `q-kb:request` 287 chỉ gọi tay, không nạp | `python -I -B tools/budget_check.py --plugin plugins/q-kb` (trong repo) |
| Khi gọi (thân `SKILL.md`) | `q-kb:search` 7.756 · `q-kb:update` 6.075 · `q-kb:index` 4.724 · `q-kb:request` 2.871 byte | như trên |
| Hook (mỗi lần in) | ≤ 200; im lặng khi không có gì để báo | `python -I -B tests/test_hooks.py` |

## 🔒 An toàn

- Mạng: không. Bộ cài, công cụ chỉ mục và hook không kết nối ra ngoài, không cài gói Python.
- Nơi ghi: chỉ trong thư mục dự án; bộ cài chạy thử trước, sao lưu trước khi ghi, in lệnh hoàn tác; file bạn đã sửa không bị đè (bản mới để ở `.qkb/pending/`).
- Chữ do công cụ chỉ mục trả về là dữ liệu: skill chỉ chạy các dòng `next:` do công cụ in.
- Quy tắc mặc định: không ghi thông tin đăng nhập, dữ liệu cá nhân, không chép nội dung giữa các dự án. Đủ danh sách: [docs/details.md](docs/details.md#an-toàn).

## ⚠️ Giới hạn đã biết

- Chế độ solo không có rào giữa các phiên: hai phiên cùng ghi có thể đè nhau.
- Xuất / nhập gói dữ liệu KB chưa có. Model e5 không nằm trong zip của gói; giấy phép model (MIT theo model card) cần xác minh.
- Hook mới thử trên Windows; macOS và Linux chưa thử.

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp, chuyển từ v1 (`setup/migrate.py`), bảng tên cũ → mới (`setup/rename-map.json`), cách thủ công: [docs/details.md](docs/details.md#nâng-cấp-và-chuyển-từ-tên-cũ).

Kiểm thử: `python -I -B tests/run_tests.py`; ca bỏ qua in `[SKIP] <lý do>`.

Giấy phép Apache-2.0. Gói không chứa mã của bên thứ ba.

</details>
