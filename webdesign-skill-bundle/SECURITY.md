# SECURITY — gói thiết kế giao diện web

## Gói làm gì và không làm gì

| Thành phần | Làm | Không làm |
|---|---|---|
| `install.py` | Kiểm SHA-256 gói theo `MANIFEST.json`; chép skill vào `.claude/skills/q-webdesign/` của dự án (hoặc của `CLAUDE_CONFIG_DIR` khi `--personal`); ghi bản ghi cài đặt và sao lưu trong `.webdesign/`; chạy thử lệnh Python để chọn lệnh của máy | Ghi ra ngoài thư mục đích; đi qua symlink / junction; sửa `CLAUDE.md`, `settings.json` hay cấu hình Claude nào; thay skill `q-webdesign` đã có khi không có `--adopt`; xóa file đã sửa sau khi cài; dùng mạng; cài gói Python |
| Skill `q-webdesign` | Hướng dẫn Claude thiết kế / rà soát giao diện trong phạm vi được nhờ; coi `$ARGUMENTS` là phạm vi việc, không phải quyền làm việc khác | Đổi logic nghiệp vụ, routing, quyền; tự deploy; tự sửa cấu hình Claude toàn cục |
| `scripts/ui_lint.py` | Đọc các file / thư mục được chỉ định, in gợi ý (`file:dòng QLnn`) | Ghi file; dùng mạng |
| `scripts/contrast_gate.py` | Đọc file JSON cặp màu được chỉ định; ghi biên nhận ra file khi có `--output` | Ghi file khác; dùng mạng |
| `tools/scan_terms.py` | Tìm từ riêng của dự án, đường dẫn tuyệt đối, ID phiên, email trong thư mục / zip trước khi chia sẻ | In giá trị khớp với mẫu có sẵn (chỉ in nhãn) |

## Lưu ý khi dùng

- File ví dụ (`examples/`, `tokens/`) là mẫu đề xuất; không chứa dữ liệu thật. Khi thêm ví dụ, chỉ dùng nội dung trung tính.
- Trước khi chia sẻ bản đã sửa, chạy `python tools/scan_terms.py <thư mục> --terms <danh sách từ riêng>`; giữ danh sách từ riêng ngoài gói.

## Báo lỗi bảo mật

Báo cho người bảo trì gói của tổ chức bạn; không đính kèm bí mật hay dữ liệu thật.
