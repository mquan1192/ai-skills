Tiếng Việt · [English](details.en.md)

# code: script đi kèm và quy tắc từng skill

Trang chi tiết của [README gói](../README.md).

## Script đi kèm

Cả ba script chỉ dùng thư viện chuẩn Python, không dùng mạng. Dòng đầu của kết quả là dòng tóm tắt; muốn xem thêm thì chạy đúng lệnh mà script in ra. Mã thoát: 0 là đạt, 1 là có phát hiện, 2 là lệnh hoặc đường dẫn không dùng được.

| Script | Việc | Mã thoát 1 khi |
|---|---|---|
| `skills/debug/scripts/log_tags.py` | Tìm các dòng log `[DBG-<nhãn>]` còn sót (`--label` chỉ một nhãn) | Còn dòng log gắn nhãn |
| `skills/change/scripts/shortcuts.py` | Liệt kê các chú thích `shortcut: <việc bỏ qua và lý do>` dạng `đường-dẫn:dòng: nội dung` | Có chú thích `shortcut:` không ghi lý do |
| `skills/script/scripts/script_skeleton.py` | `new <tên>.py --kind read\|write` ghi khung script đã theo hợp đồng (chạy thử, thêm `--apply` để ghi; khung `write` có sẵn chạy thử và `--apply`); `check` kiểm một script Python theo hợp đồng | `check` có dòng `FAIL` |

Tùy chọn chung của `log_tags.py` và `shortcuts.py`: `--exclude GLOB`, `--json`, `--full FILE`, `--ui en|vi`.

## Quy tắc của từng skill

- `debug`: không giả thuyết khi chưa có lệnh tái hiện; 3 đến 5 giả thuyết, mỗi giả thuyết có điều sẽ thấy nếu đúng và phép thử nhanh nhất để bác bỏ; log tạm gắn `[DBG-<nhãn>]` với nhãn là tên giả thuyết (giả thuyết 2 là `H2`); test hỏng trước khi sửa; một nguyên nhân, một bản sửa; xóa log tạm rồi chạy `log_tags.py`, "xong" cần mã thoát 0. Dừng và hỏi khi cần dữ liệu hoặc quyền truy cập chưa có, khi mọi giả thuyết đã bị bác bỏ hai lần, hoặc khi bản sửa đòi đổi thiết kế hay giao diện công khai.
- `change`: nêu lại yêu cầu thành danh sách kiểm được; sửa nhỏ nhất, không định dạng lại hay đổi tên phần không cần sửa; theo phong cách của dự án, không thêm thư viện mới khi chưa hỏi; đánh dấu `shortcut:` cho phần cố ý làm tắt; chạy kiểm của dự án và cho xem dòng kết quả. Báo cáo gồm danh sách việc kèm bằng chứng, file đã đổi, lệnh kiểm và kết quả, danh sách `shortcut:`, rủi ro. Dừng và hỏi khi yêu cầu mâu thuẫn với code, khi thay đổi vượt yêu cầu, hoặc khi một kiểm hỏng vì lý do ngoài thay đổi này.
- `script`: chỉ dựng script khi việc đã làm từ 3 lần, hoặc đã thấy một lỗi trong việc đó, hoặc máy kiểm được kết quả; nếu không thì làm tay và nói vì sao không dựng. Hợp đồng gồm 7 điểm: dòng tóm tắt trước và tối đa 40 dòng hoặc 4 KB trên màn hình; `--json`; mã thoát 0, 1, 2; lỗi nêu quy tắc và cách sửa; lệnh ghi hoặc xóa chạy thử mặc định, `--apply` mới làm; khi đầu ra bị cắt thì in đúng lệnh lấy phần còn lại; không quá 30.000 ký tự một lần chạy.
