Tiếng Việt · [English](README.en.md)

# code: gỡ lỗi có bằng chứng, thay đổi nhỏ có kiểm, script cho việc lặp lại

Phiên bản 2.2.0 · Apache License 2.0 · Một trong 6 gói độc lập của repo này. Tổng quan cả bộ: README.md ở gốc repo, hoặc README đi kèm các file zip. Gói chạy riêng, không cần gói nào khác.

## Phần 1. Đọc nhanh (cho mọi người)

### Gói này giúp gì

Gói có 3 skill cho mọi ngôn ngữ và mọi dự án, có git hay không đều dùng được. Gói không lặp lại các lệnh có sẵn của Claude Code cho soát code, đơn giản hóa code và soát bảo mật.

- `debug`: tìm nguyên nhân của một lỗi bằng chứng cứ. Phải có một lệnh tái hiện lỗi trước khi đưa ra giả thuyết; sau đó lập 3 đến 5 giả thuyết mà một phép thử có thể bác bỏ, thêm log tạm gắn nhãn, viết test hỏng trước khi sửa, và xóa hết log tạm trước khi báo kết quả.
- `change`: sửa hoặc thêm code theo một yêu cầu. Thay đổi nhỏ nhất đủ dùng, không đụng phần ngoài yêu cầu, chạy kiểm của chính dự án và cho xem kết quả trước khi báo xong. Phần cố ý làm tắt được đánh dấu để báo cáo cuối liệt kê đủ.
- `tool`: biến một việc lặp lại thành script theo hợp đồng script (tóm tắt trước, `--json`, mã thoát, lỗi kèm cách sửa, giới hạn đầu ra, chạy thử cho script có ghi).

### Bạn gõ gì, nhận được gì

Các câu lệnh trong bảng là ví dụ; thay phần mô tả việc bằng việc của bạn.

| Bạn gõ | Claude làm |
|---|---|
| `/code:debug test_total báo sai tổng khi giỏ hàng trống` | Dựng lệnh tái hiện, lập bảng giả thuyết, tìm nguyên nhân, sửa bằng test hỏng trước, xóa log tạm rồi báo cáo |
| `/code:change thêm mã giảm giá vào trang thanh toán` | Lập danh sách điều kiện xong, sửa nhỏ nhất, chạy kiểm của dự án, quét các dòng `shortcut:` rồi báo cáo |
| `/code:tool đếm số đơn hàng theo trạng thái` | Chỉ lập script khi việc đủ điều kiện; dựng khung script, viết phần việc thật, kiểm theo hợp đồng và báo cáo |

`debug` và `change` tự chạy khi yêu cầu của bạn khớp mô tả. `tool` chỉ chạy khi bạn gõ lệnh.

### Cài từ GitHub (tự cập nhật)

1. `/plugin marketplace add <owner>/ai-skills` (`<owner>`: xem `repository` trong `.claude-plugin/plugin.json`)
2. `/plugin install code@ai-skills`
3. Mở phiên mới. Gói chưa có bộ cài kiểu thư mục: dùng bằng plugin.

Cập nhật: `/plugin marketplace update ai-skills`, hoặc bật tự cập nhật cho `ai-skills` trong `/plugin` (mặc định tắt).
Không có mạng: giải nén `code-v2.2.0.zip`, gõ `/plugin marketplace add <nơi giải nén>/code-v2.2.0`, rồi `/plugin install code@ai-skills-code`. Mỗi gói chỉ cài một cách; cài cả hai sẽ có hai bản trùng nhau.

### Kiểm đã chạy

Mở phiên mới, gõ `/code:` và xem danh sách: có `code:debug`, `code:change` và `code:tool`.

### Gỡ · Cần gì

`/plugin uninstall code@ai-skills` (cài từ zip: `code@ai-skills-code`). Gói không ghi gì vào dự án nên không có phần nào cần gỡ thêm.
Cần: Claude Code; Python 3.8 trở lên cho các script đi kèm (dùng lệnh đầu tiên chạy được trong `python`, `python3`, `py -3`).

## Phần 2. Chi tiết (cho người làm kỹ thuật)

### Script đi kèm

Cả ba script chỉ dùng thư viện chuẩn Python, không dùng mạng. Dòng đầu của kết quả là dòng tóm tắt; muốn xem thêm thì chạy đúng lệnh mà script in ra. Mã thoát: 0 là đạt, 1 là có phát hiện, 2 là lệnh hoặc đường dẫn không dùng được.

| Script | Việc | Mã thoát 1 khi |
|---|---|---|
| `skills/debug/scripts/log_tags.py` | Tìm các dòng log `[DBG-<nhãn>]` còn sót (`--label` chỉ một nhãn) | Còn dòng log gắn nhãn |
| `skills/change/scripts/shortcuts.py` | Liệt kê các chú thích `shortcut: <việc bỏ qua và lý do>` dạng `đường-dẫn:dòng: nội dung` | Có chú thích `shortcut:` không ghi lý do |
| `skills/tool/scripts/script_skeleton.py` | `new <tên>.py --kind read\|write` ghi khung script đã theo hợp đồng (chạy thử, thêm `--apply` để ghi; khung `write` có sẵn chạy thử và `--apply`); `check` kiểm một script Python theo hợp đồng | `check` có dòng `FAIL` |

Tùy chọn chung của `log_tags.py` và `shortcuts.py`: `--exclude GLOB`, `--json`, `--full FILE`, `--ui en|vi`.

### Quy tắc của từng skill

- `debug`: không giả thuyết khi chưa có lệnh tái hiện; 3 đến 5 giả thuyết, mỗi giả thuyết có điều sẽ thấy nếu đúng và phép thử nhanh nhất để bác bỏ; log tạm gắn `[DBG-<nhãn>]` với nhãn là tên giả thuyết (giả thuyết 2 là `H2`); test hỏng trước khi sửa; một nguyên nhân, một bản sửa; xóa log tạm rồi chạy `log_tags.py`, "xong" cần mã thoát 0. Dừng và hỏi khi cần dữ liệu hoặc quyền truy cập chưa có, khi mọi giả thuyết đã bị bác bỏ hai lần, hoặc khi bản sửa đòi đổi thiết kế hay giao diện công khai.
- `change`: nêu lại yêu cầu thành danh sách kiểm được; sửa nhỏ nhất, không định dạng lại hay đổi tên phần không cần sửa; theo phong cách của dự án, không thêm thư viện mới khi chưa hỏi; đánh dấu `shortcut:` cho phần cố ý làm tắt; chạy kiểm của dự án và cho xem dòng kết quả. Báo cáo gồm danh sách việc kèm bằng chứng, file đã đổi, lệnh kiểm và kết quả, danh sách `shortcut:`, rủi ro. Dừng và hỏi khi yêu cầu mâu thuẫn với code, khi thay đổi vượt yêu cầu, hoặc khi một kiểm hỏng vì lý do ngoài thay đổi này.
- `tool`: chỉ dựng script khi việc đã làm từ 3 lần, hoặc đã thấy một lỗi trong việc đó, hoặc máy kiểm được kết quả; nếu không thì làm tay và nói vì sao không dựng. Hợp đồng gồm 7 điểm: dòng tóm tắt trước và tối đa 40 dòng hoặc 4 KB trên màn hình; `--json`; mã thoát 0, 1, 2; lỗi nêu quy tắc và cách sửa; lệnh ghi hoặc xóa chạy thử mặc định, `--apply` mới làm; khi đầu ra bị cắt thì in đúng lệnh lấy phần còn lại; không quá 30.000 ký tự một lần chạy.

### Chi phí ngữ cảnh

| Lớp | Luôn bật | Khi kích hoạt | Cách đo lại |
|---|---|---|---|
| Mô tả skill | 411 ký tự (`debug` và `change`); `tool` (185) chỉ gọi tay nên không nằm trong ngữ cảnh; trần 1.800 cho mỗi gói | 0 | `python tools/budget_check.py --plugin plugins/code` (chạy trong repo) |
| Rule nạp sẵn, hook | 0 | 0 | như trên |
| Thân `SKILL.md` | 0 | `debug` 3.767 byte · `change` 3.776 byte · `tool` 3.834 byte | như trên |

### An toàn

- Gói không có hook, không có bộ cài, không có cấu hình, không dùng mạng và không ghi vào dự án trừ những gì bạn nhờ: sửa code (`change`, `debug`), ghi file script (`tool`, chỉ khi có `--apply`).
- `tool` không thêm lời gọi mạng, telemetry hay thư viện ngoài khi bạn chưa đồng ý.
- `MANIFEST.json` ghi SHA-256 từng file của gói.

### Kiểm thử · Giới hạn đã biết · Giấy phép

- Kiểm thử, chạy từ gốc repo: `python -I -B plugins/code/tests/test_code_scripts.py` (ba script và cấu trúc ba `SKILL.md`); `python -I -B plugins/code/tests/red_proof_code_scripts.py` (chứng minh các kiểm hỏng khi đầu vào sai). Các ca nên gọi skill và các ca thuộc lệnh có sẵn (không được gọi skill) nằm trong `evals/`.
- Giới hạn: đây là bản đầu của gói. `script_skeleton.py check` chỉ đọc script Python; script ngôn ngữ khác phải tự kiểm 7 điểm của hợp đồng. Gói chưa có bộ cài kiểu thư mục.
- Giấy phép Apache-2.0.
