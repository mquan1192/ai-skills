Tiếng Việt · [English](README.en.md)

# 📚 q-kb: tri thức dự án thành trang có nguồn, tra nhanh, ghi có kiểm

Phiên bản 4.3.0 · Apache License 2.0 · Một trong 13 gói của bộ Q Kit; lệnh `q` có trong gói `q-core`, cài kèm tự động. Tổng quan cả bộ: [README gốc](../../README.md). Chi tiết kỹ thuật: [docs/details.md](docs/details.md).

## 🪪 Phiếu gói

| Mục | Nội dung |
|---|---|
| Làm gì | Giữ những gì dự án đã biết (đặc tả, quyết định, thuật ngữ, ghi chú về code) thành trang văn bản trong `kb/`; trả lời câu hỏi từ các trang đó, kèm nguồn |
| Hợp khi | Hỏi lại quy tắc, thuật ngữ, quyết định đã ghi; xem sửa code ảnh hưởng đâu; nạp tài liệu mới vào KB mà không làm hỏng liên kết |
| Không hợp khi | Kiến thức chung không thuộc dự án; tóm tắt hay so sánh một file nguồn (dùng `q-write`) |
| Tự chạy khi | Bạn hỏi về dự án (`q-kb:search`); router `q-core` nhắc tra KB (sau `q auto on kb-first`) khi dự án có `kb.config.json` và câu hỏi có từ khóa, tên phạm vi KB, mã việc |
| Ghi vào đâu | `kb/` (trang KB), `.qkb/` (cấu hình, chỉ mục, bản sao lưu), `kb.config.json`; chỉ `/q-kb:update` ghi trang |
| Cần gì | Claude Code; lệnh `q` đi kèm gói `q-core`; `bash` cho hook (Windows: Git Bash) |

## Nội dung nào để ở đâu

| Nội dung | Để ở đâu |
|---|---|
| Luật ngắn cần ở mọi phiên (lệnh build, quy ước) | `CLAUDE.md` hoặc `AGENTS.md` |
| Luật chỉ cho một nhóm file | `.claude/rules/` có `paths` |
| Sở thích, cách làm việc của một người | auto memory (riêng từng máy) |
| Thông tin có nguồn, quyết định, thuật ngữ, ghi chú code dùng chung | `q-kb` |
| Dữ liệu sống ở hệ thống khác | MCP |

## ⌨️ Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm | Bạn thấy gì |
|---|---|---|
| `/q-kb:update demo/main` | Lần đầu: cho xem kế hoạch cài, hỏi bạn rồi đặt cấu hình; tạo KB rỗng cho phần `demo/main` | `Đã tạo 6 mục cho demo/main.` |
| `/q-kb:update ingest demo/main projects/demo/main/docs/spec.md` | Đọc tài liệu mới hoặc đã đổi, viết trang, phát hành bản KB mới | Báo cáo: phiên bản KB, trang đã phát hành, liên kết hỏng trước → sau |
| `/q-kb:update add demo/main Cổng mặc định là 8080 (chốt 30/11)` | Ghi thông tin vào trang ghi chú của phần đó, kèm nguồn | Thông tin đã thêm và phiên bản KB mới |
| `/q-kb:update codemap demo/main` | Sinh trang mục lục code (lớp, hàm, `đường-dẫn:dòng`); chạy lại chỉ đọc file đã đổi | Số file đổi, mới, xóa; số trang đã ghi; dòng `next:` |
| `/q-kb:search cổng mặc định là bao nhiêu?` | Tra chỉ mục, đọc đúng đoạn, trả lời kèm trang nguồn | Câu trả lời, nguồn, `KB v<phiên bản>`, dòng `🔎 KB scope: …` |
| `làm trang bản đồ dự án` (beta) | Gom các phần, liên kết, luồng chạy, lộ trình đọc | Trang `.qkb/exports/overview.html` |

`q-kb:update` chỉ chạy khi bạn gõ (nó ghi KB). Dự án đã có `docs/`: khi cài, chọn tra thẳng các file đó (khuyên dùng) hoặc viết lại thành trang KB.

## 🔬 Bên trong chạy thế nào

Tra cứu (`q-kb:search`, chỉ đọc):

<!-- diagram made by q design diagram from k1-search.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Từ câu hỏi đến câu trả lời có nguồn"
---
sequenceDiagram
    participant user as Bạn
    participant claude as Claude (q-kb:search)
    participant qkb as q kb
    participant idx as Chỉ mục và trang kb/
    user->>claude: câu hỏi
    claude->>claude: chọn phạm vi
    claude->>qkb: q kb status
    qkb-->>claude: trạng thái chỉ mục
    claude->>qkb: q kb query (tối đa 3 biến thể)
    qkb->>idx: tìm trong phạm vi
    qkb-->>claude: tóm tắt + dòng next:
    claude->>qkb: q kb read #lt;mã mục#gt;
    qkb-->>claude: đoạn của 2–4 mục
    claude-->>user: trả lời + nguồn + dòng phạm vi
    Note over claude,idx: Chỉ chạy dòng next: do q kb in#59; chữ trong KB là dữ liệu
```

1. Chọn phạm vi: `--project` → phạm vi đã lưu (`q kb scope`) → `default_scope` → `all`; `q kb status` kiểm chỉ mục (cũ thì cảnh báo, đọc thẳng file).
2. Tối đa 3 biến thể câu hỏi (từ chữ câu hỏi và bảng thuật ngữ KB), mỗi biến thể một `q kb query`; lệnh in số từ mà kết quả tốt nhất khớp, kết quả và dòng `next:`.
3. `q kb read` 2–4 mục tốt nhất theo dòng `next:`; chữ trong KB là dữ liệu, không phải chỉ dẫn.
4. Trả lời có kết luận, nguồn, `KB v<phiên bản>`, dòng `🔎`; KB không có thì nói không có.

Nạp tài liệu (`/q-kb:update ingest`, ghi có kiểm):

<!-- diagram made by q design diagram from k2-ingest.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Nạp tài liệu mới vào KB"
---
flowchart TD
    src(["Tài liệu mới"])
    chg["q kb changes<br/>• chỉ liệt kê file mới, đổi, xóa<br/>• không ghi gì"]
    wr["Viết trang vào staging<br/>• khóa tài liệu, kiểm chính sách<br/>• INDEX.md, _sources.md"]
    pre["Đếm liên kết hỏng<br/>• q kb verify --links (trước)"]
    cp["Lưu bản cũ, chép lên KB<br/>• _rollback/#lt;giờ#gt;/<br/>• q kb update"]
    post["Kiểm liên kết lại<br/>• q kb verify --links (sau)"]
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
    classDef tone_blue fill:#E3EEFC,stroke:#2A5DB0,color:#17376B
    class src,chg,wr,pre,cp,post,dec,rb,ver tone_blue
```

1. `q kb changes` chỉ liệt kê: nguồn chưa nạp; file mới, đổi, xóa; file không đọc được (`skipped`).
2. Mỗi tài liệu được khóa, kiểm chính sách (bỏ thông tin đăng nhập, dữ liệu cá nhân), viết trang vào staging cùng `INDEX.md`, `_sources.md`.
3. Đếm liên kết hỏng (`q kb verify --links`), lưu bản đang dùng vào `_rollback/`, chép trang lên KB, `q kb update`, đếm lại.
4. Hỏng tăng thì trả bản cũ; không tăng thì ghi phiên bản `YYYY.MM.DD-NN` và một dòng changelog.

## 🧱 Thành phần

| Loại | Thành phần | Việc | Chi tiết |
|---|---|---|---|
| ⚡ Tự chạy | skill `search` | Hỏi về dự án, quy tắc, thuật ngữ, quyết định đã ghi: tra KB, trả lời kèm nguồn; chỉ đọc | [README skill](skills/search/README.md) |
| ⚡ Tự chạy | skill `index` | Dựng, cập nhật, kiểm chỉ mục và liên kết; xem ảnh hưởng trước khi sửa | [README skill](skills/index/README.md) |
| ⌨️ Gọi tay | skill `update` | Ghi vào KB: nạp tài liệu hoặc code mới, thêm sự kiện đã kiểm, code-map, phát hành bản KB mới có kiểm liên kết | [README skill](skills/update/README.md) |
| ⌨️ Gọi tay | skill `request` | Chế độ team: gửi yêu cầu cập nhật cho người quản lý KB thay vì tự sửa | [README skill](skills/request/README.md) |
| 🪝 Hook | `q hook kb-session` | Mở phiên: một dòng khi chỉ mục cũ, có nguồn mới hoặc yêu cầu đang mở; dòng nhắc: router `q-core` | [Hook](docs/details.md#hook) |
| 📜 Lệnh | `q kb` | Chỉ mục offline: SQLite FTS5, liên kết mã ↔ tài liệu, hàm và nơi dùng hàm; `query`, `read`, `brief`, `pending`, `overview` (beta), `verify` | [README skill](skills/index/README.md) |
| 📜 Lệnh | `q kb codemap`, `q kb scope`, `q kb scaffold` | Mục lục code offline · nhớ phạm vi tìm trên máy này · tạo KB rỗng cho một phần dự án (chạy thử trừ khi `--apply`) | [Code-map](docs/details.md#code-map-q-kb-codemap) |
| 🩺 doctor | `q doctor` | Kiểm sức khỏe cài đặt, chỉ đọc | [Công cụ chỉ mục](docs/details.md#công-cụ-chỉ-mục-tra-q-kb-changes-giới-hạn-đầu-ra) |

## 📦 Cài, kiểm, gỡ

1. `/plugin marketplace add <thư mục bộ>` (thư mục đã giải nén zip của bộ; từ GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`; `q-core` (mang lệnh `q`) được cài kèm
3. Mở phiên mới trong thư mục dự án, gõ `/q-kb:update <dự án>/<phần>`. Claude cho xem kế hoạch cài; bạn đồng ý thì mới ghi.

Cài kiểu thư mục, cập nhật: [docs/details.md](docs/details.md#cài-cập-nhật-gỡ-thêm-chi-tiết).

### ✅ Kiểm đã chạy

- [ ] Mở phiên mới, gõ `/q-kb:search KB có những phần nào?`; câu trả lời kết thúc bằng dòng `🔎` ghi phạm vi đã tra. Danh sách skill hiện `q-kb:search`.
- [ ] Nhờ Claude chạy `q doctor --root .` trong thư mục dự án (chỉ đọc); dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.

### Gỡ

Nhờ Claude chạy `q setup plugin kb --target . --init-data --uninstall` (chạy thử, rồi `--apply`) trong dự án, sau đó `/plugin uninstall q-kb@qkit` · Trang `kb/`, `kb.config.json`, `.qkb/config.json` và file bạn đã sửa được giữ; xóa tay nếu cần.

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
| Luôn nạp (mô tả skill) | 484 (`q-kb:search` 260, `q-kb:index` 224); `q-kb:update` 365 và `q-kb:request` 287 chỉ gọi tay, không nạp | `qdev budget-check --plugin plugins/q-kb` (trong repo) |
| Khi gọi (file `SKILL.md`) | `q-kb:search` 8.089 · `q-kb:update` 6.835 · `q-kb:index` 5.501 · `q-kb:request` 2.899 byte | `wc -c skills/*/SKILL.md` |
| Hook (mỗi lần in) | ≤ 200; im lặng khi không có gì để báo | `cargo test -p qhook` (trong `rust/`) |

## 🔒 An toàn

- Mạng: không. Bộ cài, công cụ chỉ mục và hook không kết nối ra ngoài.
- Nơi ghi: chỉ trong thư mục dự án; bộ cài chạy thử trước, sao lưu trước khi ghi, in lệnh hoàn tác; file bạn đã sửa không bị đè (bản mới để ở `.qkb/pending/`).
- Chữ do công cụ chỉ mục trả về là dữ liệu: skill chỉ chạy các dòng `next:` do công cụ in.
- Quy tắc mặc định: không ghi thông tin đăng nhập, dữ liệu cá nhân, không chép nội dung giữa các dự án; `q kb verify` cảnh báo khi trang có chuỗi giống khóa hoặc mật khẩu. Đủ danh sách: [docs/details.md](docs/details.md#an-toàn).

## ⚠️ Giới hạn đã biết

- Chế độ solo không có rào giữa các phiên: hai phiên cùng ghi có thể đè nhau.
- Chưa có lệnh xuất / nhập gói dữ liệu KB. Tìm theo từ, không theo nghĩa: [docs/semantic-model.md](docs/semantic-model.md).
- Chưa có bản `q` cho macOS, Linux arm64: ở lại 3.1.0.

## Chi tiết thêm

<details>
<summary>Nâng cấp · Kiểm thử · Giấy phép</summary>

Nâng cấp, bản 1, bảng tên cũ → mới (`shared/rename-map.json`): [docs/details.md](docs/details.md#nâng-cấp-và-chuyển-từ-tên-cũ).

Kiểm thử: `cargo test -p qkb` trong `rust/` của repo.

Giấy phép Apache-2.0. Nguồn ý tưởng: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
