Tiếng Việt · [English](internals.en.md)

# Bên trong: công nghệ, chi phí ngữ cảnh, cấu hình

Một trang của [README](../../README.md) Q Kit.

## Công nghệ bên trong

| Thành phần | Làm gì | Ở đâu |
|---|---|---|
| Python, chỉ thư viện chuẩn | Hook, bộ cài, doctor và script đều chỉ dùng thư viện có sẵn của Python. Không tải gì, không gọi mạng. Riêng `q-design:chart` cần `openpyxl` khi muốn ra chart Excel; không có thì ra SVG | mọi gói |
| Hook của Claude Code | Claude Code gọi script ở một số thời điểm (mở phiên, gửi prompt, trước / sau khi dùng công cụ). Hook chỉ in một dòng nhắc hoặc chặn một việc nguy hiểm; luôn thoát 0, không làm phiên dừng | `plugins/<gói>/hooks/hooks.json` |
| `run-hook.sh` | Trình bao mọi hook: tìm Python 3.8 trở lên (`$AI_SKILLS_PYTHON`, rồi `python3`, `python`, `py`), chạy `python -I -S -B -X utf8 <script>`. Không có Python thì im lặng và để lại dấu cho doctor | `shared/run-hook.sh` |
| Nạp dần (progressive disclosure) | Phiên chỉ luôn nạp phần mô tả ngắn của skill. Thân `SKILL.md` nạp khi skill được gọi; `references/` chỉ nạp khi bước đó cần. Ngân sách được kiểm: mô tả ≤ 600 ký tự, thân mục tiêu 150 dòng / 6 KB, mỗi file `references/` ≤ 8 KB | `tools/budget.json` |
| Bảng câu nhiều ngôn ngữ | Mọi câu cố định (dòng hook, thông báo bộ cài) nằm trong `i18n/vi.json`, `i18n/en.json`; thiếu thì lùi tiếng Việt → tiếng Anh → tiếng Nhật | `shared/aiskills/i18n.py` |
| Một nguồn cho phần dùng chung | Phần chung viết một lần trong `shared/`, chép vào từng gói để mỗi gói vẫn tự đủ. `check.py` báo lỗi khi một bản chép lệch nguồn | `tools/sync_shared.py` |
| `MANIFEST.json` (SHA-256) | Mỗi gói có danh sách SHA-256 của từng file. Bộ cài và công cụ đóng gói từ chối chạy khi một file lệch hoặc có file lạ | `tools/build_manifest.py` |
| Bộ cài có hoàn tác | Chạy thử trước; sao lưu rồi mới ghi; không ghi đè file người dùng đã sửa (so ba chiều SHA-256); lỗi giữa chừng thì tự hoàn tác từng byte | `shared/aiskills/installer_core.py` |
| doctor | Kiểm chỉ đọc: Python, hook có chạy không, bản cài cũ hay mới, file chép cũ, liên kết giữa các gói, cài trùng | `shared/aiskills/doctor.py` |
| Go thư viện chuẩn | `q.exe`: router tùy chọn, cùng quyết định với `auto.py`, không phải khởi động Python; từ 3.0.1 Go chạy trước trên Windows, Python dự phòng; `q.exe` không nằm trong repo, dựng bằng `build.ps1`, kiểm bằng `--selftest` | `plugins/q-core/go/` |
| SQLite FTS5 | Chỉ mục tìm kiếm của `q-kb` | `plugins/q-kb/engine/` |
| Edge / Chrome headless có sẵn | In PDF (`deck`, `print`), chụp từng khung video | `q-design`, `q-video` |
| ffmpeg | Ghép khung thành video | `q-video` |
| Node.js | Chỉ `extract` và bài thử thật của `gsap`; lint `gsap` vẫn là Python | `q-design`, `q-motion` |
| `check.py` | Một lệnh chạy mọi bước kiểm của repo trước khi commit | `tools/check.py` |

## Các gói và skill

![Q Kit: 11 gói xếp thành ba nhóm: lõi, làm việc hằng ngày, tắt mặc định; nét đứt là liên kết giữa các gói](../img/h1-plugins.vi.svg)

![Biểu đồ cột chồng: số skill theo gói, chia skill tự gọi và skill chỉ gõ tay](../img/h12-skills.vi.svg)

## Các kỹ thuật khó

File nguồn trong ngoặc.

| Kỹ thuật | Cách làm |
|---|---|
| 🪝 Router một tiến trình | Gói chỉ đăng ký lúc mở phiên; `q-core` nhận mọi sự kiện, lỗi hay quá 2 giây thì im lặng, thoát 0 (`shared/aiskills/auto.py`, `plugins/q-core/go/main.go`) |
| 🧪 Red proof bằng đột biến | Test cố tình làm hỏng đầu vào hoặc bộ kiểm; bộ kiểm phải báo FAIL thì mới được tin (`tests/red_proof_*.py`) |
| 🔒 Quét từ riêng tư | Quét thư mục, zip, Office, lịch sử git; chỉ in `term#n`, không in chính từ đó (`tools/scan_terms.py`) |
| 🌐 Render không ra mạng | Trình duyệt chạy với DNS trỏ "không tìm thấy" và proxy không dùng được; HTML tải từ mạng thì dừng, không ghi gì (`html_to_pdf.py`, `deck_pdf.py`) |
| 📏 Ngân sách mô tả | Trần ký tự: mỗi skill 600, mỗi gói 1.800, cả bộ 5.000; trần số gói 12, số skill 50; skill gõ tay không tính (`tools/budget_check.py`, `tools/budget.json`) |
| 📦 Cài có hoàn tác | Chạy thử mặc định, sao lưu trước khi ghi, `--rollback <mốc>` (`shared/aiskills/installer_core.py`) |
| 🧭 Bí danh tên cũ | `shared/rename-map.json` chỉ thêm dòng, mỗi dòng có `since`, `remove_in`; skill chuyển hướng chỉ còn cho bản 1; bí danh 2.x bỏ ở 3.1.0 (`tools/rename_map_check.py`) |

## Chi phí ngữ cảnh

Mô tả của skill tự động và luật trong `CLAUDE.md` được nạp vào mọi phiên, kể cả khi không dùng tới. Bộ gói giữ phần này nhỏ: tổng 3.949 ký tự mô tả (trần 4.000) và 446 ký tự luật (trần 1.600); mỗi gói tối đa 1.800 ký tự mô tả. Skill tay (1.398 ký tự mô tả) không tính.

![Biểu đồ cột chồng: số ký tự luôn nạp theo gói; design 1.407, writing-style 789, kb 671, review 574, flow 537, code 417](../img/h4-budget.vi.svg)

| Gói | Mô tả skill | Luật `CLAUDE.md` | Cộng |
|---|---:|---:|---:|
| `design` | 1.407 | 0 | 1.407 |
| `kb` | 671 | 0 | 671 |
| `flow` | 322 | 215 | 537 |
| `writing-style` | 558 | 231 | 789 |
| `review` | 574 | 0 | 574 |
| `code` | 417 | 0 | 417 |

Số lấy từ `tools/budget_check.py` ngày 09/12/2026; số liệu của biểu đồ ở `docs/img/h4-budget.vi.csv`.

## Số đo của 3.0.0

Hai thay đổi lớn của 3.0.0 về chi phí: router một tiến trình và mô tả skill ngắn hơn.

![Biểu đồ cột nhóm: thời gian một sự kiện hook, UserPromptSubmit 1.407,8 ms với 6 tiến trình, 332,8 ms với 1 tiến trình, 215,1 ms khi gọi thẳng Python](../img/h14-hook.vi.svg)

- Bản 2.4 chạy 6 tiến trình Python cho mỗi sự kiện (mỗi gói một tiến trình, tranh một khóa); 3.0.0 chạy 1 tiến trình qua `q-core`.
- `run-hook.sh` (bash) tốn thêm khoảng 110 ms so với gọi thẳng Python. Router Go `q.exe` bỏ được bước khởi động Python.
- Số đo trên một máy, 20 lần, lấy trung vị, ngày 14/12/2026; chỉ dùng để so sánh. Số của bản 2.4 có thể thấp hơn thực.

![Biểu đồ cột nhóm: số ký tự mô tả luôn nạp của 12 skill cũ tự gọi, trước và sau 3.0.0, theo gói](../img/h13-desc.vi.svg)

- 12 skill cũ tự gọi: 3.607 → 2.699 ký tự. Mô tả mới 150–250 ký tự, nói skill làm gì; lúc dùng và skill gần nghĩa nên dùng thay nằm ở `when_to_use`.
- `q-code` tăng nhẹ vì mô tả `debug` thêm các bước thật của skill.
- Số liệu của hai biểu đồ: `docs/img/h13-desc.vi.csv`, `docs/img/h14-hook.vi.csv`.

## Cấu hình dùng chung

File tùy chọn `.qkit.json` ở gốc dự án áp cho mọi gói (tên cũ `.ai-skills.json` vẫn đọc khi chưa có file mới). Thứ tự đọc: cấu hình của gói → `.qkit.json` → mặc định.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo`: một phiên tự làm hết. `team`: bật thêm phần cho nhiều phiên |
| `language` | `auto` | Ngôn ngữ trả lời và câu nhắc; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `approver` | `user` | Người duyệt các bước có rủi ro |

Câu cố định thiếu ở ngôn ngữ đã chọn thì lùi theo thứ tự tiếng Việt → tiếng Anh → tiếng Nhật.
