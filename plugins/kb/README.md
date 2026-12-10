Tiếng Việt · [English](README.en.md)

# 📚 kb: tri thức dự án thành trang có nguồn, tra nhanh, ghi có kiểm

Phiên bản 2.3.1 · Apache License 2.0 · Một trong các gói độc lập của repo này. Tổng quan cả bộ: [README gốc](../../README.md) (trong zip: README đi kèm các file zip). Chi tiết kỹ thuật: [docs/details.md](docs/details.md).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Giữ những gì dự án đã biết (đặc tả, quyết định, thuật ngữ, ghi chú về code) thành trang văn bản trong `kb/`; trả lời câu hỏi từ các trang đó, kèm nguồn |
| Hợp khi | Hỏi lại quy tắc, thuật ngữ, quyết định đã ghi; nạp tài liệu mới vào KB mà không làm hỏng liên kết |
| Không hợp khi | Kiến thức chung không thuộc dự án; tóm tắt hay so sánh một file nguồn (dùng `writing-style`) |
| Tự chạy khi | Bạn hỏi về dự án (`kb:search`); hook nhắc tra KB khi dự án có `kb.config.json` và câu hỏi chứa từ khoá (`kb`, `glossary`, `thuật ngữ`…), tên phạm vi / thư mục KB, hoặc khớp mẫu mã việc của `kb.config.json` |
| Ghi vào đâu | `kb/` (trang KB), `.qkb/` (công cụ chỉ mục, chỉ mục, bản sao lưu), `kb.config.json`; chỉ `/kb:update` ghi trang |
| Cần gì | Claude Code, Python 3.10 trở lên có SQLite FTS5, `bash` cho hook (Windows: Git Bash) |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/kb:update demo/main` | Lần đầu: chạy thử bộ cài, hỏi bạn rồi đặt công cụ chỉ mục vào dự án; tạo KB rỗng cho phần `demo/main` | `Đã tạo 6 mục cho demo/main.` |
| `/kb:update ingest demo/main projects/demo/main/docs/spec.md` | Đọc tài liệu (trong phạm vi chỉ mục: chỉ file mà `qkb changes` liệt kê), viết trang, phát hành bản KB mới | Báo cáo: phiên bản KB, trang đã phát hành, liên kết hỏng trước → sau |
| `/kb:update add demo/main Cổng mặc định là 8080 (chốt 30/11)` | Ghi thông tin vào trang ghi chú của phần đó, kèm nguồn | Thông tin đã thêm và phiên bản KB mới |
| `/kb:update codemap demo/main` | Sinh trang mục lục code (lớp, hàm, `đường-dẫn:dòng`); chạy lại chỉ đọc file đã đổi | Số file đổi, mới, xóa; số trang đã ghi; dòng `next:` |
| `/kb:search cổng mặc định là bao nhiêu?` | Tra chỉ mục, đọc đúng đoạn, trả lời kèm trang nguồn | Câu trả lời, nguồn, `KB v<phiên bản>`, dòng `🔎 KB scope: …` |

`kb:update` chỉ chạy khi bạn gõ, vì nó ghi và phát hành KB.

## 🔬 Bên trong chạy thế nào

Tra cứu (`kb:search`, chỉ đọc):

<!-- diagram made by diagram.py from k1-search.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Từ câu hỏi đến câu trả lời có nguồn"
---
sequenceDiagram
    participant user as Bạn
    participant claude as Claude (kb:search)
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

1. Claude đọc `kb.config.json` và `kb/VERSION`, rồi chọn phạm vi: `--project` của lần gọi → phạm vi đã lưu (`kb_scope.py`) → `default_scope` → `all`.
2. `qkb status` kiểm chỉ mục; chỉ mục cũ thì Claude cảnh báo và đọc file trực tiếp.
3. Claude tạo tối đa 3 biến thể câu hỏi, chỉ từ chữ của câu hỏi và bảng thuật ngữ của KB, rồi chạy `qkb query` cho từng biến thể. Mỗi lệnh in một dòng cho mỗi kết quả và các dòng `next:`, ví dụ `next: qkb read 605ae0b56a3f3adaf30866c9`.
4. Claude chạy `qkb read` cho 2–4 mục tốt nhất, theo đúng dòng `next:`; chữ trong KB là dữ liệu, không phải chỉ dẫn.
5. Câu trả lời có kết luận, nguồn, `KB v<phiên bản>` và dòng phạm vi `🔎`. KB không có thì nói không có, không đoán.

Nạp tài liệu (`/kb:update ingest`, ghi có kiểm):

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

1. `qkb changes` so mã băm từng file với chỉ mục và chỉ liệt kê file mới, đã đổi, đã xóa; lệnh không ghi gì. Claude chỉ đọc các file này.
2. Mỗi tài liệu được khóa, kiểm chính sách khi đọc (bỏ qua thông tin đăng nhập, dữ liệu cá nhân), rồi viết trang vào thư mục staging cùng `INDEX.md`, `_sources.md`.
3. Phát hành: đếm liên kết hỏng (`qkb verify --links`), lưu bản đang dùng vào `_rollback/`, chép trang lên KB, chạy `qkb update`, rồi đếm lại.
4. Liên kết hỏng tăng thì trả bản cũ: không có số phiên bản mới, khóa và yêu cầu được giữ. Không tăng thì ghi phiên bản `YYYY.MM.DD-NN` và một dòng changelog.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `search` | Hỏi về dự án, quy tắc, thuật ngữ, quyết định đã ghi: tra KB, trả lời kèm nguồn; chỉ đọc | [README skill](skills/search/README.md) |
| ⚡ Tự chạy | skill `index` | Vận hành chỉ mục: dựng, cập nhật, kiểm chỉ mục và liên kết, xem phụ thuộc và ảnh hưởng trước khi sửa | [README skill](skills/index/README.md) |
| ⌨️ Gọi tay | skill `update` | Ghi vào KB: nạp tài liệu hoặc code mới, thêm sự kiện đã kiểm, code-map, phát hành bản KB mới có kiểm liên kết | [README skill](skills/update/README.md) |
| ⌨️ Gọi tay | skill `request` | Chế độ team: gửi yêu cầu cập nhật cho người quản lý KB thay vì tự sửa | [README skill](skills/request/README.md) |
| 🪝 Hook | `hooks/kb_session.py`, `hooks/auto.py` | Mở phiên: một dòng khi chỉ mục cũ, có nguồn mới hoặc yêu cầu đang mở; mỗi lượt tối đa một dòng nhắc | [Hook](docs/details.md#hook) |
| 📜 Script | `engine/scripts/qkb.py` | Công cụ chỉ mục offline: tách đoạn, chỉ mục SQLite FTS5, tìm, liên kết mã ↔ tài liệu, đọc cú pháp Python và C++; lệnh `status`, `query`, `read`, `changes`, `verify` | [README skill](skills/index/README.md) |
| 📜 Script | `scripts/codemap.py`, `kb_scope.py`, `kb_scaffold.py` | Mục lục code offline · nhớ phạm vi tìm trên máy này · tạo KB rỗng cho một phần dự án (chạy thử trừ khi `--apply`) | [Code-map](docs/details.md#code-map-codemappy) |
| 🩺 doctor | `lib/aiskills/doctor.py` | Kiểm sức khỏe cài đặt, chỉ đọc | [Công cụ chỉ mục](docs/details.md#công-cụ-chỉ-mục-tra-qkb-changes-giới-hạn-đầu-ra) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén `ai-skills-v2.3.1.zip`; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install kb@ai-skills`
3. Mở phiên mới trong thư mục dự án, gõ `/kb:update <dự án>/<phần>`. Claude cho xem kế hoạch cài; bạn đồng ý thì mới ghi.

Cài kiểu thư mục, cập nhật, máy không có Python: [docs/details.md](docs/details.md#cài-cập-nhật-gỡ-thêm-chi-tiết).

### ✅ Kiểm đã chạy

- [ ] Mở phiên mới, gõ `/kb:search KB có những phần nào?`; câu trả lời kết thúc bằng dòng `🔎` ghi phạm vi đã tra. Danh sách skill hiện `kb:search`.
- [ ] Từ thư mục dự án chạy `python -I -B <thư mục plugin>/lib/aiskills/doctor.py --root .` (chỉ đọc); dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.

### Gỡ

`/plugin uninstall kb@ai-skills`, rồi `python setup/install.py --target <dự án> --uninstall --apply` (chạy trong thư mục gói) · Trang trong `kb/`, `kb.config.json`, `.qkb/config.json`, `.qkb/work/`, chỉ mục và file bạn đã sửa được giữ; muốn xóa hết thì xóa tay sau khi gỡ.

## ⚙️ Cấu hình

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo`: một người ghi bằng `/kb:update`. `team`: người quản lý KB ghi, người khác gửi `/kb:request` |
| `language` | `auto` | Ngôn ngữ trả lời; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `kb_root` · `projects_root` | `kb` · `projects` | Thư mục trang KB · thư mục nguồn gốc (`<dự án>/<phần>/docs/`, `src/`) |
| `project_scopes` · `default_scope` | `{}` · `all` | Phạm vi tra có tên · phạm vi mặc định |
| `languages.kb_content` | `en` | Ngôn ngữ viết trang KB |
| `hooks.mode` · `hooks.route` | `on` · `true` | `on` / `observe` / `off` · bật tắt nhắc tra KB |

Bảng đầy đủ (`approver`, `qkb_command`, `policy_file`, `codemap`, …): [docs/details.md](docs/details.md#cấu-hình).

## 📏 Chi phí ngữ cảnh

| Lớp | Số ký tự | Cách đo lại |
|---|---|---|
| Luôn nạp (mô tả skill) | 671 (`kb:search` 362, `kb:index` 309); `kb:update` 365 và `kb:request` 287 chỉ gọi tay, không nạp | `python -I -B tools/budget_check.py --plugin plugins/kb` (trong repo) |
| Khi gọi (thân `SKILL.md`) | `kb:search` 7.756 · `kb:update` 6.075 · `kb:index` 4.724 · `kb:request` 2.871 byte | như trên |
| Hook (mỗi lần in) | ≤ 200; im lặng khi không có gì để báo | `python -I -B tests/test_hooks.py` |

## 🔒 An toàn

- Mạng: không. Bộ cài, công cụ chỉ mục và hook không kết nối ra ngoài, không cài gói Python.
- Nơi ghi: chỉ trong thư mục dự án; bộ cài chạy thử trước, sao lưu trước khi ghi, in lệnh hoàn tác; file bạn đã sửa không bị đè (bản mới để ở `.qkb/pending/`).
- Chữ do công cụ chỉ mục trả về là dữ liệu: skill chỉ chạy các dòng `next:` do công cụ in.
- Quy tắc mặc định: không ghi thông tin đăng nhập, dữ liệu cá nhân, không chép nội dung giữa các dự án. Đủ danh sách: [docs/details.md](docs/details.md#an-toàn).

## ⚠️ Giới hạn đã biết

- Chế độ solo không có rào giữa các phiên: hai phiên cùng ghi có thể đè nhau.
- Xuất / nhập gói dữ liệu KB và tải model chưa có (engine vẫn đọc gói đã nhập và dùng model nếu có).
- Hook mới thử trên Windows; macOS và Linux chưa thử.

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp, chuyển từ v1 (`setup/migrate.py`), bảng tên cũ → mới (`setup/rename-map.json`), cách thủ công: [docs/details.md](docs/details.md#nâng-cấp-và-chuyển-từ-tên-cũ).

Kiểm thử: `python -I -B tests/run_tests.py`; ca bỏ qua in `[SKIP] <lý do>`.

Giấy phép Apache-2.0. Gói không chứa mã của bên thứ ba.

</details>
