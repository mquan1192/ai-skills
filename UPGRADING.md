# Nâng cấp ai-skills

Trang này chỉ cách lên bản mới nhất từ bản đang dùng. Mỗi dòng của bảng dưới là một điểm xuất phát; bạn chỉ cần làm theo dòng của mình, rồi làm mục "Sau khi nâng".

Từ 2.2.0, cả bộ có một số phiên bản chung: mọi gói mang cùng số với bộ (ví dụ `kb` 2.2.0, `flow` 2.2.0). Số này ghi ở `metadata.version` của `.claude-plugin/marketplace.json` và trên tên zip của bản phát hành.

## Chọn đường nâng cấp

| Đang dùng | Cài bằng marketplace (`/plugin install …@ai-skills`) | Cài bằng chép thư mục (`setup/install.py`) |
|---|---|---|
| Bản 1 (skill tên `q-…`) | Cài gói mới, rồi trong thư mục gói chạy `python setup/migrate.py --target <thư mục dự án>` (chạy thử, chỉ in kế hoạch), xem kế hoạch, rồi thêm `--apply` | Như bên trái |
| 2.0, 2.1 | Lấy bản mới cho marketplace (bước 1 dưới đây), rồi cập nhật từng gói (bước 2) | Giải nén zip mới, rồi trong thư mục gói chạy `python setup/install.py --target <thư mục dự án>` (chạy thử), thêm `--apply` để ghi |
| 2.2 trở lên | Như dòng trên | Như dòng trên |

**Marketplace, hai bước:**

1. Marketplace từ GitHub: `claude plugin marketplace update ai-skills`. Marketplace là thư mục trên máy: giải nén zip mới đè lên thư mục đó, rồi chạy cùng lệnh.
2. Cập nhật từng gói: `claude plugin update <gói>@ai-skills` (ví dụ `claude plugin update kb@ai-skills`), rồi mở phiên mới. Lệnh in "restart required": gói mới chỉ có hiệu lực ở phiên mở sau đó.

Hai lệnh này lấy từ `claude plugin --help` của Claude Code; chưa thử trên bản Claude Code của nhóm, nhất là trường hợp marketplace là thư mục trên máy bị chép đè. Nếu gói không lên bản mới, gỡ rồi cài lại gói: `claude plugin uninstall <gói>@ai-skills`, rồi `claude plugin install <gói>@ai-skills`.

**Chép thư mục:** bộ cài so từng file với bản ghi cài (`<thư mục trạng thái>/install-record.json`). File bạn đã sửa được giữ nguyên; bản mới của file đó nằm ở `<thư mục trạng thái>/pending/` để bạn tự gộp. Trước khi ghi, bộ cài sao lưu vào `<thư mục trạng thái>/backup/<mốc>/`; hoàn tác bằng `--rollback <mốc>` (`--list-backups` liệt kê các mốc). Gói `writing-style` chưa có bộ cài: chép lại hai thư mục `skills/writing-style/` và `skills/digest/` vào `.claude/skills/`. Máy Windows không có Python: dùng `install-all.cmd --target <thư mục dự án>` của gói portable, chạy thử trước, thêm `--apply` để ghi.

| Gói | Thư mục trạng thái |
|---|---|
| `kb` | `.qkb/` |
| `flow` | `.workflow/` |
| `design` | `.design/` (bản 1: `.webdesign/`, `migrate.py` chuyển giúp) |

## Sau khi nâng

1. Chạy doctor từ thư mục gói, ở gốc dự án: `python -I -B <thư mục gói>/lib/aiskills/doctor.py --root .`. Doctor chỉ đọc, không sửa gì. Dòng cuối là `doctor: OK`, `doctor: WARN (n)` hoặc `doctor: FAIL (n)`.
2. Đọc các dòng `WARN` và `FAIL`:
   - `install … is older than the plugin`: bản cài trong dự án cũ hơn gói; chạy lại `setup/install.py` (chạy thử rồi `--apply`).
   - `copies … copied from an older plugin version`: script đã chép vào dự án là bản cũ; chạy lại bộ cài như trên.
   - `install … file(s) missing`: file đã cài bị xóa; chạy lại bộ cài.
   - `no-python`: hook không tìm thấy Python 3.8 trở lên; cài Python hoặc đặt `AI_SKILLS_PYTHON`, rồi xóa file đánh dấu mà dòng đó nêu.
3. Dòng `INFO couple` cho biết gói nào đang dùng được gói nào trong dự án này (ví dụ `flow:flow-card -> writing-style: in effect`), và khi thiếu gói kia thì skill tự làm phần tối thiểu ra sao. Đây chỉ là thông tin; mỗi gói vẫn chạy một mình.
4. Mở phiên mới, gõ `/` và tìm tên skill của gói, rồi làm mục "Kiểm đã chạy" trong README của gói.

## Luật tương thích

- Bản MINOR (ví dụ 2.2 → 2.3) không đổi tên gói, tên skill, tên lệnh và không bỏ khóa cấu hình. Khóa mới luôn có giá trị mặc định.
- Bỏ hoặc đổi tên một thứ đi qua hai bước: báo trước ở một bản MINOR (CHANGELOG của gói và bảng tên `shared/rename-map.json`, cột `remove_in`), rồi mới gỡ ở bản MAJOR. Bản MAJOR có mục Migration trong CHANGELOG.
- Tên cũ còn trong bảng tên thì `migrate.py` vẫn chuyển được, và skill chuyển hướng ở tên cũ còn đến bản ghi ở `remove_in`.
