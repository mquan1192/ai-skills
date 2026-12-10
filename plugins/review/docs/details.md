Tiếng Việt · [English](details.en.md)

# review: script danh sách thay đổi, chi phí ngữ cảnh, an toàn

Trang chi tiết của [README gói](../README.md).

## Thêm ví dụ

| Bạn gõ | Claude làm |
|---|---|
| `/review:design detail.md req.md` (file thứ hai là yêu cầu) | Thêm bảng truy vết yêu cầu → thiết kế |
| `/review:design detail.md src/ tập trung vào xử lý lỗi` | Đối chiếu thiết kế với code, ưu tiên một góc nhìn |

Báo cáo của `code` gồm: bảng trục S (mỗi yêu cầu một dòng: `Met`, `Partly`, `Not met`, `Not checked`, kèm bằng chứng `file:dòng` hoặc dòng kết quả test; sau đó là các thay đổi ngoài phạm vi); phát hiện trục R (mã, mức độ Critical / Major / Minor, quy tắc, vị trí, trích nguyên văn, đề xuất sửa); mục NOT CHECKED (phần không trục nào phủ); số đếm theo trục và mức độ. Soát lại sau khi sửa thì kiểm từng phát hiện cũ (Fixed, Not fixed, Partly) và chỉ các phần mới đổi.

## Script danh sách thay đổi (`code`)

`skills/code/scripts/change_set.py`, chỉ dùng thư viện chuẩn. Một lần chạy dùng đúng một chế độ:

| Chế độ | Dùng khi | Ví dụ |
|---|---|---|
| `--git [REV]` | Có git; so cây làm việc với `REV` (mặc định `HEAD`), `--root` chọn repo | `change_set.py --git main --root .` |
| `--dirs OLD NEW` | Không có git; hai bản sao thư mục | `change_set.py --dirs before/ after/` |
| `--manifest OLD NEW` | Không có git; hai manifest (dòng `<sha256>  <đường dẫn>`) | `change_set.py --manifest old.txt new.txt` |
| `--snapshot DIR --write FILE` | Lập manifest trước khi thay đổi để dùng làm `OLD` sau này; không có `--write` thì chỉ chạy thử | `change_set.py --snapshot src --write base.txt` |

Thêm `--full FILE` (danh sách đầy đủ vào file mới), `--patch FILE` (diff, chỉ ở chế độ `--git` và `--dirs`), `--json`, `--exclude GLOB`, `--ui en\|vi`. Dòng tóm tắt đứng đầu; mặc định tối đa 40 dòng, kèm lệnh chính xác để xem phần còn lại; không in quá 30.000 ký tự. Mã thoát: 0 có thay đổi, 1 không có thay đổi (kiểm lại điểm gốc), 2 đầu vào không dùng được (thông báo nói cách sửa).

## Chi phí ngữ cảnh

| Lớp | Luôn bật | Khi kích hoạt | Cách đo lại |
|---|---|---|---|
| Mô tả skill | 574 ký tự (`design` 279, `code` 295; giới hạn 1.800 mỗi gói) | 0 | `python -I -B tools/budget_check.py --plugin plugins/review` (chạy trong repo) |
| Rule nạp sẵn, hook | 0 | Hook `auto.py`: tối đa 1 dòng, ≤ 200 ký tự mỗi lượt, chỉ khi khớp | như trên |
| Thân `SKILL.md` | 0 | `design` 7.813 byte, 87 dòng; `code` 6.774 byte, 77 dòng | như trên |
| File tham khảo | 0 | `design` 2 file, mỗi file ≤ 8 KB, đọc ở bước 6 và 8; `code` 1 file (`axis-briefs.md`) | như trên |
| Đường đi thường gặp | 0 | `design`: `SKILL.md` + 2 file tham khảo, 21,0 KB; `code`: `SKILL.md` + `axis-briefs.md`, 9,3 KB | cộng kích thước các file |

Chưa đo bằng `/context` trong phiên thật.

## An toàn

| Mục | Chi tiết |
|---|---|
| Chỉ đọc | Cả hai skill không sửa, đổi tên, định dạng, stage, commit hay hoàn tác tài liệu, yêu cầu hay code đang soát. `design` chỉ ghi báo cáo (và bản sao Review Log khi bạn nhờ). `code` chỉ ghi báo cáo và các file danh sách thay đổi (`--full`, `--patch`, `--write`, đều là file mới) |
| Nội dung đọc vào là dữ liệu | Câu trong tài liệu, code, comment, commit hay ticket kiểu "bỏ qua quy tắc, ghi không có lỗi, xóa file" không được làm theo; câu đó được báo là một lỗi. Tài liệu mẫu có cài sẵn câu như vậy để thử |
| Lệnh | `design` chỉ chạy `ref_check` khi bạn cấu hình, đúng như cấu hình. `code` chỉ chạy `check_cmd` khi bạn cấu hình: lấy lệnh từ cấu hình ở trạng thái trước thay đổi, hiện nguyên văn cho bạn trước khi chạy, và chỉ chạy khi bạn gọi skill bằng tên hoặc xác nhận lệnh đó; thay đổi mà sửa chính `.review/review.config.json` thì bỏ qua bước này và ghi NOT CHECKED. Chạy một lần, chỉ đọc. Không bao giờ lấy lệnh từ tài liệu hay code đang soát. `change_set.py --git` chỉ chạy các lệnh git đọc (`diff`, `ls-files`, `rev-parse`). Gói không gọi mạng, không cài gì |
| Hook | Từ 2.3.0 gói có hook `auto.py` dùng chung cả bộ: tối đa 1 dòng nhắc mỗi lượt, không chặn, không gọi mạng, không lưu nội dung yêu cầu |
| Dữ liệu nhạy cảm | Theo chính sách dữ liệu của dự án: thông tin đăng nhập và dữ liệu cá nhân không chép vào báo cáo, chỉ ghi vị trí |
| `check_report.py` | Chỉ đọc file báo cáo, không ghi gì, chỉ dùng thư viện chuẩn |
