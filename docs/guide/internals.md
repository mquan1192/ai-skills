Tiếng Việt · [English](internals.en.md)

# Bên trong: công nghệ, chi phí ngữ cảnh, cấu hình

Một trang của [README](../../README.md) ai-skills.

## Công nghệ bên trong

| Thành phần | Làm gì | Ở đâu |
|---|---|---|
| Python, chỉ thư viện chuẩn | Hook, bộ cài, doctor và script đều chỉ dùng thư viện có sẵn của Python. Không tải gì, không gọi mạng. Riêng `design:chart` cần `openpyxl` khi muốn ra chart Excel; không có thì ra SVG | mọi gói |
| Hook của Claude Code | Claude Code gọi script ở một số thời điểm (mở phiên, gửi prompt, trước / sau khi dùng công cụ). Hook chỉ in một dòng nhắc hoặc chặn một việc nguy hiểm; luôn thoát 0, không làm phiên dừng | `plugins/<gói>/hooks/hooks.json` |
| `run-hook.sh` | Trình bao mọi hook: tìm Python 3.8 trở lên (`$AI_SKILLS_PYTHON`, rồi `python3`, `python`, `py`), chạy `python -I -S -B -X utf8 <script>`. Không có Python thì im lặng và để lại dấu cho doctor | `shared/run-hook.sh` |
| Nạp dần (progressive disclosure) | Phiên chỉ luôn nạp phần mô tả ngắn của skill. Thân `SKILL.md` nạp khi skill được gọi; `references/` chỉ nạp khi bước đó cần. Ngân sách được kiểm: mô tả ≤ 600 ký tự, thân mục tiêu 150 dòng / 6 KB, mỗi file `references/` ≤ 8 KB | `tools/budget.json` |
| Bảng câu nhiều ngôn ngữ | Mọi câu cố định (dòng hook, thông báo bộ cài) nằm trong `i18n/vi.json`, `i18n/en.json`; thiếu thì lùi tiếng Việt → tiếng Anh → tiếng Nhật | `shared/aiskills/i18n.py` |
| Một nguồn cho phần dùng chung | Phần chung viết một lần trong `shared/`, chép vào từng gói để mỗi gói vẫn tự đủ. `check.py` báo lỗi khi một bản chép lệch nguồn | `tools/sync_shared.py` |
| `MANIFEST.json` (SHA-256) | Mỗi gói có danh sách SHA-256 của từng file. Bộ cài và công cụ đóng gói từ chối chạy khi một file lệch hoặc có file lạ | `tools/build_manifest.py` |
| Bộ cài có hoàn tác | Chạy thử trước; sao lưu rồi mới ghi; không ghi đè file người dùng đã sửa (so ba chiều SHA-256); lỗi giữa chừng thì tự hoàn tác từng byte | `shared/aiskills/installer_core.py` |
| doctor | Kiểm chỉ đọc: Python, hook có chạy không, bản cài cũ hay mới, file chép cũ, liên kết giữa các gói, cài trùng | `shared/aiskills/doctor.py` |
| `check.py` | Một lệnh chạy mọi bước kiểm của repo trước khi commit | `tools/check.py` |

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

## Cấu hình dùng chung

File tùy chọn `.ai-skills.json` ở gốc dự án áp cho mọi gói. Thứ tự đọc: cấu hình của gói → `.ai-skills.json` → mặc định.

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `mode` | `solo` | `solo`: một phiên tự làm hết. `team`: bật thêm phần cho nhiều phiên |
| `language` | `auto` | Ngôn ngữ trả lời và câu nhắc; `auto` theo ngôn ngữ bạn viết, không rõ thì tiếng Việt |
| `approver` | `user` | Người duyệt các bước có rủi ro |

Câu cố định thiếu ở ngôn ngữ đã chọn thì lùi theo thứ tự tiếng Việt → tiếng Anh → tiếng Nhật.
