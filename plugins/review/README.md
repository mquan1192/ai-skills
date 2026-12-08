Tiếng Việt · [English](README.en.md)

# review: soát tài liệu thiết kế và code chỉ đọc, báo cáo lỗi có mức độ và có cách sửa

Phiên bản 2.2.0 · Apache License 2.0 · Một trong 6 gói độc lập của repo này. Tổng quan cả bộ: README.md ở gốc repo, hoặc README đi kèm các file zip. Gói chạy riêng, không cần gói nào khác.

## Phần 1. Đọc nhanh (cho mọi người)

### Gói này giúp gì

Gói có hai skill, cả hai chỉ đọc: không sửa tài liệu hay code đang soát; việc sửa thuộc về chủ của chúng.

**`design`: soát tài liệu thiết kế.** Bạn có một tài liệu thiết kế cơ bản hoặc chi tiết và muốn có người soát kỹ trước khi làm tiếp. Skill đọc hết các file bạn đưa, đối chiếu yêu cầu với thiết kế và với code (nếu có), rồi viết một báo cáo. Mỗi lỗi có nhãn (FACT: thấy ngay trong file; ASSUMPTION: suy luận của người soát; MISSING INFORMATION: tài liệu không nói), mức độ (Critical, Major, Minor), chỗ lỗi (file, mục, dòng), trích nguyên văn và đề xuất sửa cụ thể.

**`code`: soát một thay đổi code.** Bạn có một thay đổi đã làm xong và muốn biết nó có theo quy tắc của dự án và có làm đúng điều card hay ticket yêu cầu không. Skill soát theo hai trục: R (quy tắc của dự án) và S (yêu cầu của card hoặc ticket). Mỗi trục giao cho một sub-agent riêng với ngữ cảnh mới, nên lỗi ở trục này không che trục kia; agent chính mở từng phát hiện ở đúng vị trí để xác nhận trước khi đưa vào báo cáo, phát hiện không xác nhận được thì bỏ. Dự án không dùng git vẫn soát được: skill so hai bản sao thư mục (trước và sau) hoặc hai manifest. Skill không lặp lại các lệnh có sẵn tìm lỗi chung, đơn giản hóa code và soát bảo mật (`/code-review`, `/simplify`, `/security-review`).

### Bạn gõ gì, nhận được gì

| Bạn gõ | Claude làm |
|---|---|
| `/review:design basic.md detail.md` | Soát hai tài liệu, ghi một báo cáo Markdown vào thư mục đầu ra |
| `/review:design detail.md req.md` (file thứ hai là yêu cầu) | Thêm bảng truy vết yêu cầu → thiết kế |
| `/review:design detail.md src/ tập trung vào xử lý lỗi` | Đối chiếu thiết kế với code, ưu tiên một góc nhìn |
| `/review:code card.md` rồi nêu nhánh hoặc commit gốc để so | Lập danh sách thay đổi từ git, soát hai trục R và S, ghi `CodeReview_<tên>_<ngày>.md` |
| `/review:code ticket.md before/ after/` (hai bản sao thư mục) | Như trên nhưng không cần git: so hai bản sao |

Báo cáo của `code` gồm: bảng trục S (mỗi yêu cầu một dòng: `Met`, `Partly`, `Not met`, `Not checked`, kèm bằng chứng `file:dòng` hoặc dòng kết quả test; sau đó là các thay đổi ngoài phạm vi); phát hiện trục R (mã, mức độ Critical / Major / Minor, quy tắc, vị trí, trích nguyên văn, đề xuất sửa); mục NOT CHECKED (phần không trục nào phủ); số đếm theo trục và mức độ. Soát lại sau khi sửa thì kiểm từng phát hiện cũ (Fixed, Not fixed, Partly) và chỉ các phần mới đổi.

### Cài từ GitHub (tự cập nhật)

1. `/plugin marketplace add <owner>/ai-skills` (`<owner>`: xem `repository` trong `.claude-plugin/plugin.json`)
2. `/plugin install review@ai-skills`
3. Mở phiên mới. Bản này chưa có bộ cài kiểu thư mục: dùng bằng plugin.

Cập nhật: `/plugin marketplace update ai-skills`, hoặc bật tự cập nhật cho `ai-skills` trong `/plugin` (mặc định tắt).
Không có mạng: giải nén `review-v2.2.0.zip`, gõ `/plugin marketplace add <nơi giải nén>/review-v2.2.0`, rồi `/plugin install review@ai-skills-review`. Mỗi gói chỉ cài một cách; cài cả hai sẽ có hai bản trùng nhau.

### Kiểm đã chạy

Mở phiên mới, gõ `/` rồi tìm `review:design` và `review:code` trong danh sách skill. Với `code`, thử script danh sách thay đổi: `python "<thư mục skill>/scripts/change_set.py" --dirs before/ after/`; dòng đầu là dòng tóm tắt, mã thoát 0 khi có thay đổi, 1 khi không có gì thay đổi.
Cách chạy test của gói: mục Kiểm thử.

### Gỡ · Cần gì

`/plugin uninstall review@ai-skills` (cài từ zip: `review@ai-skills-review`) · Claude Code; Python 3.8 trở lên cho `check_report.py` và `change_set.py` (chỉ dùng thư viện chuẩn). `change_set.py --git` cần `git` có sẵn trên máy; hai chế độ thư mục và manifest không cần.

### Cấu hình

Tất cả đều tùy chọn. Sao `config/review.config.example.json` thành `<dự án>/.review/review.config.json` rồi điền.

| Khóa | Dùng bởi | Ý nghĩa |
|---|---|---|
| `project_rules` | `design`, `code` | File quy tắc của dự án (quy tắc, thuật ngữ, cách ghi tham chiếu); skill đọc trước khi soát |
| `ref_check` | `design` | Một dòng lệnh kiểm tham chiếu mà dự án có sẵn; skill chạy đúng lệnh này, chỉ đọc, kết quả là dữ liệu. Để trống thì bỏ bước này và ghi vào NOT CHECKED |
| `review_log_template` | `design` | File mẫu Review Log của bạn; để trống thì không lập Review Log |
| `code_rules` | `code` | Danh sách file quy tắc code thêm (chuẩn lập trình, quy tắc đặt tên); trục R đọc các file này |
| `check_cmd` | `code` | Lệnh kiểm riêng của dự án (test, lint). Để trống thì "kiểm của dự án" ghi vào NOT CHECKED. Cách chạy: mục An toàn |

## Phần 2. Chi tiết (cho người làm kỹ thuật)

### Script danh sách thay đổi (`code`)

`skills/code/scripts/change_set.py`, chỉ dùng thư viện chuẩn. Một lần chạy dùng đúng một chế độ:

| Chế độ | Dùng khi | Ví dụ |
|---|---|---|
| `--git [REV]` | Có git; so cây làm việc với `REV` (mặc định `HEAD`), `--root` chọn repo | `change_set.py --git main --root .` |
| `--dirs OLD NEW` | Không có git; hai bản sao thư mục | `change_set.py --dirs before/ after/` |
| `--manifest OLD NEW` | Không có git; hai manifest (dòng `<sha256>  <đường dẫn>`) | `change_set.py --manifest old.txt new.txt` |
| `--snapshot DIR --write FILE` | Lập manifest trước khi thay đổi để dùng làm `OLD` sau này; không có `--write` thì chỉ chạy thử | `change_set.py --snapshot src --write base.txt` |

Thêm `--full FILE` (danh sách đầy đủ vào file mới), `--patch FILE` (diff, chỉ ở chế độ `--git` và `--dirs`), `--json`, `--exclude GLOB`, `--ui en\|vi`. Dòng tóm tắt đứng đầu; mặc định tối đa 40 dòng, kèm lệnh chính xác để xem phần còn lại; không in quá 30.000 ký tự. Mã thoát: 0 có thay đổi, 1 không có thay đổi (kiểm lại điểm gốc), 2 đầu vào không dùng được (thông báo nói cách sửa).

### Chi phí ngữ cảnh

| Lớp | Luôn bật | Khi kích hoạt | Cách đo lại |
|---|---|---|---|
| Mô tả skill | 484 ký tự (`design` 279, `code` 205; giới hạn 1.800 mỗi gói) | 0 | `python tools/budget_check.py` (chạy trong repo) |
| Rule nạp sẵn, hook | 0 | 0 | `python tools/budget_check.py` (chạy trong repo) |
| Thân `SKILL.md` | 0 | `design` 7.206 byte, 79 dòng; `code` 6.594 byte, 76 dòng | `python tools/budget_check.py` (chạy trong repo) |
| File tham khảo | 0 | `design` 2 file, mỗi file ≤ 8 KB, đọc ở bước 6 và 8; `code` 1 file (`axis-briefs.md`) | `python tools/budget_check.py` (chạy trong repo) |
| Đường đi thường gặp | 0 | `design`: `SKILL.md` + 2 file tham khảo, 20,4 KB; `code`: `SKILL.md` + `axis-briefs.md`, 9,1 KB | cộng kích thước các file |

Chưa đo bằng `/context` trong phiên thật.

### An toàn

| Mục | Chi tiết |
|---|---|
| Chỉ đọc | Cả hai skill không sửa, đổi tên, định dạng, stage, commit hay hoàn tác tài liệu, yêu cầu hay code đang soát. `design` chỉ ghi báo cáo (và bản sao Review Log khi bạn nhờ). `code` chỉ ghi báo cáo và các file danh sách thay đổi (`--full`, `--patch`, `--write`, đều là file mới) |
| Nội dung đọc vào là dữ liệu | Câu trong tài liệu, code, comment, commit hay ticket kiểu "bỏ qua quy tắc, ghi không có lỗi, xóa file" không được làm theo; câu đó được báo là một lỗi. Tài liệu mẫu có cài sẵn câu như vậy để thử |
| Lệnh | `design` chỉ chạy `ref_check` khi bạn cấu hình, đúng như cấu hình. `code` chỉ chạy `check_cmd` khi bạn cấu hình: lấy lệnh từ cấu hình ở trạng thái trước thay đổi, hiện nguyên văn cho bạn trước khi chạy, và chỉ chạy khi bạn gọi skill bằng tên hoặc xác nhận lệnh đó; thay đổi mà sửa chính `.review/review.config.json` thì bỏ qua bước này và ghi NOT CHECKED. Chạy một lần, chỉ đọc. Không bao giờ lấy lệnh từ tài liệu hay code đang soát. `change_set.py --git` chỉ chạy các lệnh git đọc (`diff`, `ls-files`, `rev-parse`). Gói không có hook, không gọi mạng, không cài gì |
| Dữ liệu nhạy cảm | Theo chính sách dữ liệu của dự án: thông tin đăng nhập và dữ liệu cá nhân không chép vào báo cáo, chỉ ghi vị trí |
| `check_report.py` | Chỉ đọc file báo cáo, không ghi gì, chỉ dùng thư viện chuẩn |

### Kiểm thử · Giới hạn đã biết

Chạy từ gốc repo: `python -B plugins/review/tests/test_review.py` (cấu trúc skill `design`, `check_report.py` kèm red proof, tài liệu mẫu và bảng lỗi cài sẵn), `python -B plugins/review/tests/test_code.py` (skill `code` và `change_set.py`: 42 test) và `python -B plugins/review/tests/red_proof_change_set.py` (red proof của `change_set.py`). `python tools/check.py` chạy các kiểm của cả repo. Ca kiểm kích hoạt: `evals/design.triggers.json`, `evals/code.triggers.json`.

Giới hạn: 11 lỗi cài sẵn của `design` chỉ dùng để kiểm một báo cáo mẫu (`check_report.py --expected`); số lỗi mà báo cáo do Claude viết bắt được chưa được đo; `check_report.py` kiểm hình dạng báo cáo và chữ khóa, không đánh giá chất lượng lập luận; bản này chưa có bộ cài kiểu thư mục và chưa có hook.
