Tiếng Việt · [English](README.en.md)

# ai-skills: bốn gói skill cho Claude Code, dùng riêng hoặc cùng nhau

Phiên bản 2 · Giấy phép Apache 2.0 · Kho mã trên GitHub: `<owner>/ai-skills`

## Phần 1. Đọc nhanh (cho mọi người)

### Các gói này giúp gì

| Gói | Giúp gì |
|---|---|
| `kb` | Trả lời câu hỏi về dự án từ kho tri thức (KB), luôn ghi nguồn; giữ KB khớp với tài liệu gốc. |
| `flow` | Chia việc thành card có phạm vi, kiểm tự động, review và phát hành có kiểm soát. |
| `writing-style` | Viết và dịch tiếng Việt, Anh, Nhật theo một văn phong rõ, gọn; tóm tắt, so sánh tài liệu, lập biên bản họp (`/writing-style:digest`). |
| `design` | Nhóm skill thiết kế: `web` thiết kế, soát và hoàn thiện giao diện web (`/design:web`); `report` thiết kế, xuất PDF và soát báo cáo in (`/design:report`). |

Mỗi gói chạy một mình (chế độ `solo`, mặc định). Cài nhiều gói thì chúng tự dùng được nhau, không bắt buộc.

**Sơ đồ: bốn gói và cách chúng dùng nhau**

```mermaid
flowchart LR
    M["Marketplace<br/>ai-skills"] --> K["kb<br/>tri thức dự án"]
    M --> F["flow<br/>card có kiểm"]
    M --> W["writing-style<br/>văn phong, dịch"]
    M --> D["design<br/>web, report"]
    K -. "tra KB trước" .-> F
    W -. "viết báo cáo" .-> F
    K -. "chung thuật ngữ" .-> W
    W -. "lời văn báo cáo" .-> D
```

Nét liền: gói có trong marketplace. Nét đứt: gói dùng thêm gói kia khi cả hai đã cài, không bắt buộc.

### Cài trong 2 bước

1. Giải nén `ai-skills-v2.1.0.zip` vào một thư mục cố định, rồi trong Claude Code gõ: `/plugin marketplace add <thư mục đó>` (từ GitHub: `/plugin marketplace add <owner>/ai-skills`)
2. Cài gói cần dùng, ví dụ: `/plugin install writing-style@ai-skills`

Trang Releases trên GitHub có hai gói cả bộ:

| Gói | Dùng khi |
|---|---|
| `ai-skills-v2.1.0.zip` | Máy đã có Python (bảng "Cần gì để chạy"). Cả repo: 4 gói, danh sách marketplace, công cụ kiểm. Đây cũng là gói để chia sẻ qua git |
| `ai-skills-v2.1.0-portable.zip` | Máy Windows x64 không có Python: một Python nhúng + 4 zip gói + `install-all.cmd` (dưới đây) |

Máy không dùng được plugin: tải zip của gói ở trang Releases rồi chạy `python setup/install.py --target <thư mục dự án>` (chạy thử), thêm `--apply` để ghi. Riêng `writing-style` chưa có bộ cài: chép thư mục skill (README của gói, mục Cài).

**Sơ đồ: chọn cách cài**

```mermaid
flowchart TD
    A{"Claude Code dùng<br/>được plugin?"} -->|Có| B["plugin marketplace add<br/>rồi plugin install"]
    A -->|Không| C{"Máy có Python?"}
    C -->|Có| E["Zip của gói<br/>setup/install.py"]
    C -->|"Không, Windows x64"| G["Gói portable<br/>install-all.cmd"]
    E --> H["Chạy thử,<br/>xem kế hoạch"]
    G --> H
    H --> I["Thêm --apply<br/>để ghi"]
```

### Cần gì để chạy

| Thành phần | Cần |
|---|---|
| Python | 3.8 trở lên cho hook, bộ cài, `flow`, `writing-style`, `design`; `kb` cần 3.10 trở lên có SQLite FTS5. Máy Windows x64 không có Python: dùng gói `ai-skills-v2.1.0-portable.zip` (dưới đây) |
| bash (cho hook) | macOS, Linux: có sẵn. Windows: cần Git for Windows (Git Bash) |
| PowerShell | Không cần (từ 2.1) |
| Quyền admin, mạng | Không cần |

**Gói portable (Windows x64):** `ai-skills-v<phiên bản>-portable.zip` chứa một thư mục `python/` (Python nhúng chính thức 3.12 của python.org, SQLite FTS5, giấy phép PSF trong `THIRD-PARTY-NOTICES.txt` và `python/LICENSE.txt`), 4 zip gói (trùng từng byte với zip lẻ của bản phát hành), `install-all.cmd` và `PORTABLE.txt`. Không cần cài Python, không cần quyền admin.

1. Giải nén vào một thư mục cố định (dự án sẽ gọi Python ở đó).
2. Chạy thử: `install-all.cmd --target <thư mục dự án>` (cả 4 gói) hoặc `install-all.cmd --target <thư mục dự án> kb flow` (chỉ một số gói). Lệnh này tự dùng Python đi kèm (đặt `AI_SKILLS_PYTHON` cho lần chạy nếu chưa có), kiểm SHA-256 từng zip gói rồi gọi bộ cài của từng gói; `writing-style` được chép thư mục skill vào `.claude/skills/`.
3. Xem kế hoạch, chạy lại với `--apply` để ghi. Gỡ: `--uninstall --apply`. Chỉ một gói thì tham số khác được chuyển nguyên cho bộ cài của gói đó, ví dụ `install-all.cmd --target <thư mục dự án> flow --mode team --init-data`.
4. Để hook và cửa sổ lệnh mới dùng Python này: `setx AI_SKILLS_PYTHON "<thư mục>\python\python.exe"`.

Gói portable thay cho các zip `<gói>-v2.1.0-portable.zip` và `install.cmd` của bản dựng 2.1.0 đầu tiên. Đã thử trên máy chỉ có thư mục hệ thống `System32` của Windows trong PATH (không có `python`, `python3`, `py`): cài một gói và cả 4 gói, chạy thử rồi `--apply` rồi gỡ; `kb` chạy `init`, `build`, `status` với FTS5.

**Hook trên Windows** (lệnh hook của gói: `bash ".../hooks/run-hook.sh" <script>`; đã thử 02/12/2026, Windows 10):

| Máy | Kết quả |
|---|---|
| Có Git Bash, có Python | Hook chạy, khoảng 0,5 giây mỗi lần |
| Có Git Bash, không có Python | Hook không in gì, không báo lỗi |
| Có Git Bash, Python của gói portable qua `AI_SKILLS_PYTHON` | Hook chạy |
| Không có Git Bash (`bash` là trình mở WSL, hoặc không có `bash`) | Lệnh hook lỗi (mã 1 hoặc 127). Skill và lệnh vẫn dùng được; chỉ mất câu nhắc tự động |

### Kiểm đã chạy

Mở phiên mới, gõ `/` và tìm tên skill của gói (ví dụ `writing-style`). Mục "Kiểm đã chạy" trong README của từng gói ghi kết quả bạn sẽ thấy.

### Đang dùng bản 1 (tên `q-…`)

Bản 2 đổi tên gói và tên skill. Bảng tên cũ → mới nằm ở `shared/rename-map.json`. Bước chuyển (có chạy thử, sao lưu, hoàn tác) được ghi trong README của từng gói, mục "Nâng cấp và chuyển từ tên cũ".

## Phần 2. Chi tiết (cho người làm kỹ thuật)

### Cấu trúc repo

| Thư mục | Nội dung |
|---|---|
| `.claude-plugin/marketplace.json` | Danh sách 4 gói của marketplace `ai-skills` |
| `plugins/<gói>/` | Mỗi gói tự đủ: skill, hook, bảng câu `i18n/`, `setup/`, README, CHANGELOG, `MANIFEST.json` |
| `shared/` | Nguồn duy nhất của phần dùng chung (cấu hình, bảng câu, lõi cài đặt, trình bao hook); `tools/sync_shared.py` chép vào từng gói |
| `tools/` | Công cụ kiểm cho người bảo trì; không nằm trong gói phát hành |
| `docs/maintainers/` | Hướng dẫn cho người bảo trì: quy trình commit, lớp chặn thông tin riêng, phát hành, chuẩn viết (bắt đầu từ `CLAUDE.md` ở gốc) |

**Sơ đồ: phần dùng chung, gói, công cụ kiểm và gói phát hành**

```mermaid
flowchart LR
    S["shared/<br/>nguồn dùng chung"] -->|"sync_shared.py"| P["plugins/kb, flow,<br/>writing-style, design"]
    MK[".claude-plugin/<br/>marketplace.json"] -->|"liệt kê 4 gói"| P
    T["tools/check.py"] -. "kiểm" .-> S
    T -. "kiểm" .-> P
    P -->|"tools/package.py"| Z["Zip phát hành<br/>+ SHA256SUMS.txt"]
```

### Cấu hình dùng chung

File tùy chọn `.ai-skills.json` ở gốc dự án áp cho mọi gói. Thứ tự đọc: cấu hình của gói → `.ai-skills.json` → mặc định.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo`: một phiên tự làm hết. `team`: bật thêm phần cho nhiều phiên |
| `language` | `auto` | Ngôn ngữ trả lời và câu nhắc; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `approver` | `user` | Người duyệt các bước có rủi ro |

Câu cố định thiếu ở ngôn ngữ đã chọn thì lùi theo thứ tự tiếng Việt → tiếng Anh → tiếng Nhật.

### Kiểm trước khi commit

`python tools/check.py` chạy mọi bước kiểm (frontmatter, ngân sách token, cấu trúc, phiên bản, manifest, bản chép từ `shared/`, bảng tên, test của `tools/` và của mọi gói). Mã thoát khác 0 thì không commit.

### Giấy phép

Apache License 2.0, toàn văn ở file `LICENSE`.

Copyright 2026 Nguyễn Minh Quân
