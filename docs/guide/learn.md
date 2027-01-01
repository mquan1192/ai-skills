Tiếng Việt · [English](learn.en.md)

# Để Claude nhớ cách bạn làm việc

`/q-core:learn` rút ra những điều bạn đã phải nhắc nhiều lần và ghi vào đúng chỗ, để phiên sau Claude biết sẵn. Skill chỉ chạy khi bạn gõ và chỉ ghi những dòng bạn đã xem và đồng ý.

## Dùng khi nào

| Bạn gõ | Nhận được |
|---|---|
| `/q-core:learn` | Điều nên nhớ từ phiên đang mở |
| `/q-core:learn history` | Điều nên nhớ từ các phiên cũ của dự án này. Claude Code mặc định xóa phiên cũ sau 30 ngày, nên chạy hai đến bốn tuần một lần |
| `/q-core:learn show` | Những gì đang được ghi về bạn |
| `/q-core:learn forget <chữ>` | Các dòng khớp; bạn đồng ý dòng nào thì xóa dòng đó |
| `/q-core:learn export [file]` | Một file để mang sang máy khác |
| `/q-core:learn merge <file>` | Gộp file của máy khác vào máy này |

## Ghi vào đâu

| Chỗ | Chứa gì | Có vào git không |
|---|---|---|
| `<claude home>/rules/about-me.md` | Thói quen đúng với mọi dự án. File duy nhất được mang sang máy khác | Không |
| `<claude home>/rules/this-machine.md` | Điều đúng với mọi việc trên máy này nhưng gắn với công ty, quy định nội bộ, công cụ riêng. Không bao giờ được xuất. Điều riêng của một khách thì nằm ở dự án của khách đó, vì file này được nạp ở mọi dự án | Không |
| `CLAUDE.md` hoặc KB của dự án | Quy ước của dự án | Thường là có, cả nhóm đọc được |
| Bộ nhớ riêng của dự án trong `<claude home>/projects/` | Điều chỉ riêng bạn muốn ở dự án này | Không |

`<claude home>` là `~/.claude`, hoặc thư mục trong `CLAUDE_CONFIG_DIR`. Hai file đầu là văn bản thường, mỗi file tối đa 40 dòng, và Claude Code nạp chúng ở mọi dự án trên máy, kể cả khi đã gỡ Q Kit. Muốn sửa hay xóa thì mở bằng trình soạn thảo cũng được. Nếu bạn để `<claude home>` trong một repo git thì các file này cũng vào git. Phiên cloud chạy trên máy tạm: hai file đầu và file `export` mất theo máy, nên hãy chép phần `export` in ra trong chat, hoặc đưa hai file vào setup script của môi trường.

Ví dụ một dòng (dữ liệu giả):

```text
- Nêu kết luận trước, tối đa ba dòng; cần chi tiết thì hỏi thêm. (2026-12-30)
```

## Hai máy, không chung tài khoản hay mạng

1. Máy A: `/q-core:learn export`. Claude bỏ tên công ty, khách, dự án, người, máy chủ, rồi cho bạn xem toàn bộ nội dung trước khi ghi file.
2. Chép file sang máy B theo cách mà nơi làm việc cho phép.
3. Máy B: `/q-core:learn merge <file>`. Dòng cùng ý được gộp thành một. Hai dòng trái nhau thì Claude đưa ra cả hai kèm ngày và hỏi bạn.
4. Muốn hai máy giống nhau thì làm lại theo chiều ngược lại.

Dòng nào trong file mà bảo Claude chạy lệnh, mở địa chỉ, nạp file khác bằng `@`, bỏ qua bước kiểm, tự push hay đồng ý sẵn thay bạn thì không được nhận; Claude nêu ra để bạn biết.

## Cần biết

- Skill cấm ghi mật khẩu, khóa, token, sức khỏe, gia đình, tiền bạc. Đây là chỉ dẫn cho Claude, không có chương trình kiểm thay: bạn vẫn nên đọc bảng trước khi đồng ý.
- Chỉ câu bạn tự gõ được tính, kể cả câu gõ lúc Claude đang làm. Prompt do chương trình gửi, đoạn dán dài, kết quả công cụ, bản tóm tắt phiên không được tính. Một đoạn dán ngắn thì không phân biệt được với chữ bạn gõ: hãy xem câu trích trong bảng.
- `history` đọc lại những gì bạn từng gõ. Skill bảo script che mật khẩu, khóa trước khi in, nhưng việc che không chắc chắn trọn vẹn. Lỡ gõ mật khẩu vào chat thì nên đổi.
- Dòng đã xóa bằng `forget` có thể được `history` đề xuất lại khi phiên cũ còn đó; không tự ghi lại.
- Dòng ghi nhớ là lời dặn, Claude có thể quên. Điều bắt buộc phải đúng thì nên làm thành hook hoặc quyền; skill đề xuất khi thấy cùng một lỗi lặp lại ba lần.
- Đã thử với Claude Code 2.1.358 trên Linux, bằng các phiên giả lập. Chưa thử trên Windows.
