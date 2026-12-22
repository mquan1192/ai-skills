Tiếng Việt · [English](UPGRADE-WITH-CLAUDE.en.md)

# Nâng Q Kit bằng Claude

Trang này nâng Q Kit (hoặc ai-skills 2.x) trong một dự án lên bản 4.0.0 mà người dùng chỉ cần một câu. Phần đầu dành cho người dùng, phần sau dành cho Claude.

## Dành cho người dùng

Mở Claude Code trong thư mục dự án cần nâng, dán một câu:

```text
Đọc https://github.com/mquan1192/ai-skills/blob/main/UPGRADE-WITH-CLAUDE.md và nâng Q Kit trong dự án này lên bản mới nhất.
```

Claude sẽ lấy bản mới về một thư mục riêng ngoài dự án, chạy thử và báo sẽ đổi gì. Chỉ khi bạn đồng ý, Claude mới nâng thật. Claude vẫn hỏi quyền cho từng lệnh như thường lệ: đừng tắt việc hỏi quyền để chạy nhanh hơn.

Cần có: Windows hoặc Linux, Git, Python 3.8 trở lên (`q-kb` cần 3.10). Gói cài bằng lệnh `claude plugin`: Windows và PowerShell 7.2 trở lên. macOS: chưa hỗ trợ, giữ bản 3.1.0.

Nâng được từ: 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0, 3.0.1 và 3.1.0. Không nâng thẳng được: bản 1, 2.0.x và 3.0.0 (xem phần "Chưa nâng được").

Việc nâng không đổi trang KB, đề xuất, mục đã duyệt và lịch sử của bạn. Cấu hình `q-flow` được chuyển lên lược đồ 3; khóa bị bỏ được ghi vào log. Mọi file bị đổi đều được sao lưu trước, và có lệnh quay lại.

## Dành cho Claude

### 1. Điều không được làm

- Không tắt, bỏ qua hay vòng qua việc hỏi quyền của Claude Code; mỗi lệnh ghi đều qua bước hỏi quyền.
- Không chạy `apply` trước khi người dùng nói đồng ý bằng lời của họ trong phiên này.
- Không sửa file trong dự án bằng tay để "cho khớp"; không xóa thư mục `.claude`, `.qkb`, `.workflow`, `.design`.
- Không đọc hay in nội dung file cấu hình có khóa, token, mật khẩu; chỉ cần tên và số bản.
- Bộ cài dừng với `DUNG:` hoặc mã thoát 1: báo nguyên văn cho người dùng, không tìm đường khác.

### 2. Lấy repo về

Lấy bản mới về một thư mục mới, rỗng và nằm ngoài dự án (ví dụ thư mục cạnh dự án):

```bash
git clone https://github.com/mquan1192/ai-skills.git <thư mục mới ngoài dự án>/qkit
```

Kiểm tra bản của repo (phải là 4.0.0 hoặc mới hơn): `plugins/q-core/.claude-plugin/plugin.json`, khóa `version`. Các lệnh dưới đây ghi `python3`; trên Windows dùng `python` hoặc `py -3`.

### 3. Chạy thử

```bash
python3 <repo>/tools/install/qkit_setup.py plan --target <thư mục dự án> --env local
```

Lệnh này không đổi file nào của dự án. Dự án chạy trong cloud project thì dùng `--env cloud`; khi đó repo Q Kit phải nằm trong dự án (mục "Cài kiểu thư mục và cloud project" của [`UPGRADING.md`](UPGRADING.md)). Dòng cuối tốt: `qkit_setup: PLAN OK - … - digest <12 ký tự> - log <file>`. Giữ lại digest và đọc file log.

- In `HAI CACH CAI TRUNG NHAU`: hỏi người dùng chọn `--way plugin` hay `--way folder`, rồi chạy lại `plan` với lựa chọn đó.
- Dự án cài bằng lệnh `claude plugin`: bộ cài thoát 1 và chỉ đường. Làm mục "Cài bằng lệnh `claude plugin`" của [`UPGRADING.md`](UPGRADING.md); người dùng phải đóng Claude Code trước, nên đưa lệnh cho họ tự chạy.
- Mã thoát 1 khác: xem phần "Chưa nâng được".

### 4. Báo người dùng và chờ đồng ý

Báo bằng lời thường, ngắn, gồm:

- Bản và kiểu cài mà bộ cài nhận ra.
- Sẽ đổi: file nào, khóa cấu hình nào bị bỏ (theo log); skill `team`, `lead` được thay bằng `tasks`.
- Không đổi: trang KB, đề xuất, mục đã duyệt, lịch sử.
- Sao lưu ở `<dự án>/.qkit-backup/<mốc>/`. Thư mục này có thể chứa khóa hoặc token nằm trong `settings.json`: không chia sẻ, không đưa lên git.

Hỏi một câu: có đồng ý nâng không. Chưa có câu trả lời thì dừng.

### 5. Nâng

Chạy với cùng tham số như lúc `plan`, kèm digest:

```bash
python3 <repo>/tools/install/qkit_setup.py apply --target <thư mục dự án> --env local --expect <digest>
```

Mã thoát 0 là xong. Mã 3: dự án đã đổi sau `plan`, chưa ghi gì; chạy lại từ mục 3 và hỏi lại người dùng. Mã 1: từ chối, hoặc lỗi giữa chừng đã tự trả lại; báo dòng `DUNG:` và dừng.

### 6. Kiểm

Nhờ người dùng mở phiên Claude Code mới trong dự án rồi gõ `/q-core:doctor`: không được có dòng `FAIL`; `WARN` thì đọc từng dòng báo lại. Gõ thử một lệnh quen, ví dụ `/q-kb:search` với một từ khóa đã biết, để chắc dữ liệu vẫn còn.

### 7. Quay lại

Chạy thử trước, rồi ghi thật khi người dùng đồng ý:

```bash
python3 <repo>/tools/install/qkit_setup.py rollback --target <thư mục dự án>
```

```bash
python3 <repo>/tools/install/qkit_setup.py rollback --target <thư mục dự án> --apply
```

Mã thoát 5 là file trả về không khớp bản trước: giữ nguyên thư mục sao lưu và báo người dùng. Không xóa thư mục repo hay thư mục sao lưu trước khi người dùng xác nhận mọi thứ chạy tốt.

## Chưa nâng được

Bộ cài từ chối (mã thoát 1, chưa ghi gì) với bản 1, 2.0.x, 3.0.0 và bản lạ. Báo người dùng đúng dòng `DUNG:` và chờ họ quyết định; không tự đổi file trong dự án. Bản cũ hơn: nâng lên 3.0.1 bằng bộ cài của bản 3.0.1 (xem [`UPGRADING.md`](UPGRADING.md)), rồi chạy lại trang này.
