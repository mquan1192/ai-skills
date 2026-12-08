Tiếng Việt · [English](README.en.md)

# ai-skills: sáu gói skill cho Claude Code, dùng riêng hoặc cùng nhau

Phiên bản 2.2.0 · Giấy phép Apache 2.0 · Kho mã trên GitHub: `mquan1192/ai-skills`

## Phần 1. Đọc nhanh (cho mọi người)

### Các gói này giúp gì

| Gói | Giúp gì |
|---|---|
| `kb` | Trả lời câu hỏi về dự án từ kho tri thức (KB), luôn ghi nguồn; giữ KB khớp với tài liệu gốc. |
| `flow` | Chia việc thành card có phạm vi, kiểm tự động, review và phát hành có kiểm soát. |
| `writing-style` | Viết và dịch tiếng Việt, Anh, Nhật theo một văn phong rõ, gọn; tóm tắt, so sánh tài liệu, lập biên bản họp (`/writing-style:digest`). |
| `design` | Nhóm skill thiết kế: `web` thiết kế, soát và hoàn thiện giao diện web (`/design:web`); `report` thiết kế, xuất PDF và soát báo cáo in (`/design:report`); `chart` vẽ biểu đồ từ file CSV / Excel (`/design:chart`); `diagram` vẽ sơ đồ ra SVG, draw.io hoặc Mermaid (`/design:diagram`). |
| `review` | Soát chỉ đọc, báo lỗi có mức độ và cách sửa: `design` soát tài liệu thiết kế (`/review:design`); `code` soát một thay đổi code theo quy tắc dự án và yêu cầu card / ticket (`/review:code`). |
| `code` | Kỷ luật khi làm code: `debug` gỡ lỗi có bằng chứng (`/code:debug`), `change` thay đổi nhỏ có kiểm (`/code:change`), `tool` dựng script cho việc lặp lại (`/code:tool`). |

Mỗi gói chạy một mình (chế độ `solo`, mặc định). Cài nhiều gói thì chúng tự dùng được nhau, không bắt buộc.

### Cài trong 2 bước

1. Giải nén `ai-skills-v2.2.0.zip` vào một thư mục cố định, rồi trong Claude Code gõ: `/plugin marketplace add <thư mục đó>` (từ GitHub: `/plugin marketplace add mquan1192/ai-skills`)
2. Cài gói cần dùng, ví dụ: `/plugin install writing-style@ai-skills`

Trang Releases trên GitHub có hai gói cả bộ:

| Gói | Dùng khi |
|---|---|
| `ai-skills-v2.2.0.zip` | Máy đã có Python (bảng "Cần gì để chạy"). Cả repo: 6 gói, danh sách marketplace, công cụ kiểm. Đây cũng là gói để chia sẻ qua git |
| `ai-skills-v2.2.0-portable.zip` | Máy Windows x64 không có Python: một Python nhúng + 6 zip gói + `install-all.cmd` (dưới đây) |

Máy không dùng được plugin: tải zip của gói ở trang Releases rồi chạy `python setup/install.py --target <thư mục dự án>` (chạy thử), thêm `--apply` để ghi. Riêng `writing-style` chưa có bộ cài: chép thư mục skill (README của gói, mục Cài). `code` và `review` chưa có bộ cài kiểu thư mục: dùng bằng plugin.

### Cần gì để chạy

| Thành phần | Cần |
|---|---|
| Python | 3.8 trở lên cho hook, bộ cài và script của `flow`, `writing-style`, `design`, `review`, `code`; `kb` cần 3.10 trở lên có SQLite FTS5. Máy Windows x64 không có Python: dùng gói `ai-skills-v2.2.0-portable.zip` (dưới đây) |
| bash (cho hook) | macOS, Linux: có sẵn. Windows: cần Git for Windows (Git Bash) |
| PowerShell | Không cần (từ 2.1) |
| Quyền admin, mạng | Không cần |

**Gói portable (Windows x64):** `ai-skills-v<phiên bản>-portable.zip` chứa một thư mục `python/` (Python nhúng chính thức 3.12 của python.org, SQLite FTS5, giấy phép PSF trong `THIRD-PARTY-NOTICES.txt` và `python/LICENSE.txt`), 6 zip gói (`code`, `design`, `flow`, `kb`, `review`, `writing-style`; trùng từng byte với zip lẻ của bản phát hành), `install-all.cmd` và `PORTABLE.txt`. Không cần cài Python, không cần quyền admin.

1. Giải nén vào một thư mục cố định (dự án sẽ gọi Python ở đó).
2. Chạy thử: `install-all.cmd --target <thư mục dự án> kb flow design writing-style` (các gói có bộ cài) hoặc `install-all.cmd --target <thư mục dự án> kb flow` (chỉ một số gói). `code` và `review` chưa có bộ cài kiểu thư mục: dùng bằng plugin, nên đừng đưa vào lệnh này. Lệnh này tự dùng Python đi kèm (đặt `AI_SKILLS_PYTHON` cho lần chạy nếu chưa có), kiểm SHA-256 từng zip gói rồi gọi bộ cài của từng gói; `writing-style` được chép thư mục skill vào `.claude/skills/`.
3. Xem kế hoạch, chạy lại với `--apply` để ghi. Gỡ: `--uninstall --apply`. Chỉ một gói thì tham số khác được chuyển nguyên cho bộ cài của gói đó, ví dụ `install-all.cmd --target <thư mục dự án> flow --mode team --init-data`.
4. Để hook và cửa sổ lệnh mới dùng Python này: `setx AI_SKILLS_PYTHON "<thư mục>\python\python.exe"`.

Gói portable thay cho các zip `<gói>-v2.1.0-portable.zip` và `install.cmd` của bản dựng 2.1.0 đầu tiên. Bản dựng 2.1.0 đã được thử trên máy chỉ có thư mục hệ thống `System32` của Windows trong PATH (không có `python`, `python3`, `py`): cài một gói và tất cả gói của bản đó, chạy thử rồi `--apply` rồi gỡ; `kb` chạy `init`, `build`, `status` với FTS5.

Nếu thư mục `plugins\<gói>-v<phiên bản>\` mà bộ cài đã giải nén ra bị sửa (file đổi hoặc thêm), bộ cài dừng và báo file lệch `MANIFEST.json`. Xóa thư mục `plugins\<gói>-v<phiên bản>\` đó rồi chạy lại.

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

Bản 2 đổi tên gói và tên skill. Bảng tên cũ → mới nằm ở `shared/rename-map.json`. Bước chuyển (có chạy thử, sao lưu, hoàn tác) được ghi trong README của từng gói, mục "Nâng cấp và chuyển từ tên cũ". Từ 2.0 hoặc 2.1 lên 2.2.0: `UPGRADING.md`.

Máy dùng gói portable, không có `python` trong PATH: chạy `migrate.py` bằng Python đi kèm, từ thư mục đã giải nén gói portable: `python\python.exe -I -B plugins\<gói>-v2.2.0\setup\migrate.py --target <thư mục dự án>` (chạy thử; thêm `--apply` để ghi). Gói nào có `setup/migrate.py` (`kb`, `flow`, `design`, `writing-style`) thì dùng được lệnh này; thư mục `plugins\<gói>-v2.2.0\` có sau khi `install-all.cmd` chạy cho gói đó (chạy thử cũng tạo).

## Phần 2. Chi tiết (cho người làm kỹ thuật)

### Cấu trúc repo

| Thư mục | Nội dung |
|---|---|
| `.claude-plugin/marketplace.json` | Danh sách 6 gói của marketplace `ai-skills` |
| `plugins/<gói>/` | Mỗi gói tự đủ: skill, hook, bảng câu `i18n/`, `setup/`, README, CHANGELOG, `MANIFEST.json` |
| `shared/` | Nguồn duy nhất của phần dùng chung (cấu hình, bảng câu, lõi cài đặt, trình bao hook); `tools/sync_shared.py` chép vào từng gói |
| `tools/` | Công cụ kiểm cho người bảo trì; không nằm trong gói phát hành |
| `docs/maintainers/` | Hướng dẫn cho người bảo trì: quy trình commit, lớp chặn thông tin riêng, phát hành, chuẩn viết (bắt đầu từ `CLAUDE.md` ở gốc) |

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
