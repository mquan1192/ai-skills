Tiếng Việt · [English](install.en.md)

# Cài, nâng cấp và doctor

Một trang của [README](../../README.md) Q Kit.

## Gói cả bộ và cài kiểu chép thư mục

Trang Releases trên GitHub có hai gói cả bộ:

| Gói | Dùng khi |
|---|---|
| `qkit-v3.1.0.zip` | Máy đã có Python. Cả repo: 11 gói, danh sách marketplace, công cụ kiểm. Đây cũng là gói để chia sẻ qua git |
| `qkit-v3.1.0-portable.zip` | Máy Windows x64 không có Python: một Python nhúng + zip của các gói + `install-all.cmd` (mục "Gói portable và hook trên Windows" ở dưới) |

Cài kiểu chép thư mục: tải zip của gói ở trang Releases rồi chạy `python setup/install.py --target <thư mục dự án>` (chạy thử), thêm `--apply` để ghi. Riêng `writing-style` chưa có bộ cài: chép thư mục skill (README của gói, mục Cài). `code` và `review` chưa có bộ cài kiểu thư mục: dùng bằng plugin.

## Máy cần có gì

| Thành phần | Cần |
|---|---|
| Python | 3.8 trở lên; `q-kb` cần 3.10 có SQLite FTS5 |
| bash cho hook | macOS, Linux có sẵn; Windows cần Git Bash |
| Edge hoặc Chrome | Chỉ cho `deck`, `print`, `q-video` |
| ffmpeg, Node.js, Go, Rust | Chỉ cho gói, skill tắt mặc định cần chúng |
| Quyền admin, mạng | Không cần |

## Bộ cài, nâng cấp và doctor

Các gói `kb`, `flow`, `design` có bộ cài kiểu thư mục `setup/install.py`; `writing-style` có `setup/migrate.py` để chuyển từ bản 1.

| Lệnh | Làm gì |
|---|---|
| `python setup/install.py --target <dự án>` | Chạy thử: in kế hoạch, không ghi gì |
| … `--apply` | Sao lưu vào `<thư mục trạng thái>/backup/<thời điểm>/`, rồi ghi; ghi `install-record.json` |
| … `--uninstall --apply` | Gỡ: chỉ xóa file còn đúng như lúc cài; file bạn đã sửa được giữ lại |
| `python setup/migrate.py --target <dự án>` | Chuyển bản cài 1 (tên `q-…`) sang 2; chạy thử trước, có `--apply`, `--drop-redirects` và hoàn tác |
| `python -I -B <gói>/lib/aiskills/doctor.py --root .` | Kiểm sức khỏe, chỉ đọc. Dòng cuối: `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)` |

Hình dưới tóm tắt bộ cài kiểu thư mục: chạy thử, sao lưu, ghi, lỗi thì hoàn tác.

<!-- diagram made by diagram.py from h10-installer.vi.json: change the spec and build again, not this block -->
```mermaid
---
title: "Bộ cài có hoàn tác"
---
flowchart TD
    start(["install.py --target #lt;dự án#gt;"])
    plan["Chạy thử: in kế hoạch<br/>• không ghi gì"]
    apply{"Có --apply?"}
    nowrite(["Dừng, không ghi"])
    backup["Sao lưu<br/>• #lt;thư mục trạng thái#gt;/backup/#lt;thời điểm#gt;/"]
    write["Ghi file<br/>• giữ file bạn đã sửa (so ba chiều SHA-256)"]
    fail{"Lỗi giữa chừng?"}
    undo(["Hoàn tác từng byte"])
    ok(["Ghi install-record.json"])
    start --> plan
    plan --> apply
    apply -->|"không"| nowrite
    apply -->|"có"| backup
    backup --> write
    write --> fail
    fail -->|"có"| undo
    fail -->|"không"| ok
```

Doctor kiểm theo nhóm: `python`, `launcher`, `no-python`, `config`, `install`, `copies`, `couple`, `dup`, `auto` (từ 2.3) và `rename` (từ 2.3). Nhóm `dup` (từ 2.2.1) báo một thứ đang chạy hai lần:

| Dòng | Báo khi |
|---|---|
| D1 | Còn skill cũ của bản 1 không phải skill chuyển hướng |
| D2 | Gói vừa bật dạng plugin vừa còn thư mục skill chép tay |
| D3 | Còn hook cũ trong `.claude/hooks/` hoặc trong lệnh của `.claude/settings.json` |
| D4 | Script hook của plugin cũng được gọi từ `.claude/settings.json` khi plugin đang bật |
| D5 | Một hook đăng ký hai lần: cùng script, cùng tham số, cùng sự kiện, ở hai nơi |
| D6 | Hook nhắc của 2.2 (`flow_context.py`, `kb_route.py`, `style_remind.py`) còn đăng ký cạnh `auto.py` |

Nhóm `auto` báo file bật / tắt `qkit.auto.json` hỏng hoặc có khóa lạ, và dấu "gói có mặt" trỏ tới thư mục không còn. Nhóm `rename` báo khi dự án còn dùng tên skill cũ của 2.2 (bảng ở [`UPGRADING.md`](../../UPGRADING.md)).

Đường nâng từ bản 1, 2.0.0, 2.1.0 và 2.2.0 có test tự động `tools/tests/test_upgrade_paths.py` và đã chạy thử trên bản sao của từng bản phát hành: sau khi nâng, doctor in `doctor: OK`.

## Gói portable và hook trên Windows

`qkit-v3.1.0-portable.zip` chứa một thư mục `python/` (Python nhúng chính thức 3.12 của python.org, SQLite FTS5, giấy phép PSF trong `THIRD-PARTY-NOTICES.txt` và `python/LICENSE.txt`), zip của các gói (`q-<gói>-v3.1.0.zip`; trùng từng byte với zip lẻ của bản phát hành), `install-all.cmd` và `PORTABLE.txt`. Không cần cài Python, không cần quyền admin.

1. Giải nén vào một thư mục cố định (dự án sẽ gọi Python ở đó).
2. Chạy thử: `install-all.cmd --target <thư mục dự án> q-kb q-flow q-design q-write` (các gói có bộ cài) hoặc `install-all.cmd --target <thư mục dự án> q-kb q-flow` (chỉ một số gói). `q-code` và `q-review` dùng bằng plugin, nên đừng đưa vào lệnh này. Lệnh tự dùng Python đi kèm (đặt `AI_SKILLS_PYTHON` cho lần chạy nếu chưa có), kiểm SHA-256 từng zip gói rồi gọi bộ cài của từng gói; `q-write` được chép thư mục skill vào `.claude/skills/`.
3. Xem kế hoạch, chạy lại với `--apply` để ghi. Gỡ: `--uninstall --apply`. Chỉ một gói thì tham số khác được chuyển nguyên cho bộ cài của gói đó, ví dụ `install-all.cmd --target <thư mục dự án> q-flow --mode team --init-data`.
4. Để hook và cửa sổ lệnh mới dùng Python này: `setx AI_SKILLS_PYTHON "<thư mục>\python\python.exe"`.

Chạy `migrate.py` bằng Python đi kèm, từ thư mục đã giải nén: `python\python.exe -I -B plugins\<gói>-v3.1.0\setup\migrate.py --target <thư mục dự án>` (chạy thử; thêm `--apply` để ghi). Thư mục `plugins\<gói>-v3.1.0\` có sau khi `install-all.cmd` chạy cho gói đó (chạy thử cũng tạo). Nếu thư mục này bị sửa (file đổi hoặc thêm), bộ cài dừng và báo file lệch `MANIFEST.json`: xóa thư mục đó rồi chạy lại.

**Hook trên Windows** (lệnh hook của gói: `bash ".../hooks/run-hook.sh" <script>`; đã thử 02/12/2026, Windows 10):

| Máy | Kết quả |
|---|---|
| Có Git Bash, có Python | Hook chạy, khoảng 0,5 giây mỗi lần |
| Có Git Bash, không có Python | Hook không in gì, không báo lỗi; doctor báo ở dòng `no-python` |
| Có Git Bash, Python của gói portable qua `AI_SKILLS_PYTHON` | Hook chạy |
| Không có Git Bash (`bash` là trình mở WSL, hoặc không có `bash`) | Lệnh hook lỗi (mã 1 hoặc 127). Skill và lệnh vẫn dùng được; chỉ mất câu nhắc tự động |
