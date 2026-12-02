# Tiếng Việt — xưng hô, từ tiếng Anh, chính tả máy (xưng hô, văn thể)

Phần của vietnamese-register.md (tách thành 2 file: vietnamese-register-address.md, vietnamese-register-terms.md).

Đọc cho mọi văn bản tiếng Việt viết, sửa hay dịch sang (cùng `style-guide-vi.md` § 1). Ma trận xưng hô, quy tắc giữ từ tiếng Anh, danh sách từ dịch sai, quy tắc Unicode và dấu thanh phỏng theo bộ skill `vietnamese-language-skill` (MIT, thông báo bản quyền ở `NOTICES.md` của skill); phần áp dụng cho văn bản công việc và ví dụ viết lại cho skill này. Quy ước của dự án (`project_rules`, `glossary`) và của file có sẵn được ưu tiên.

## 1. Chọn cách xưng hô theo loại văn bản và kênh

Tiếng Việt không có "you" trung tính. Sai đại từ không chỉ hơi lạ mà làm văn bản như của một tổ chức khác.

| Loại văn bản / kênh | Gọi người đọc | Tự xưng | Ghi chú |
|---|---|---|---|
| Thiết kế, đặc tả, RFC, báo cáo kỹ thuật, postmortem, runbook, biên bản | Không xưng hô; dùng tên vai trò ("người vận hành", "lập trình viên") | Tên nhóm / tổ chức, hoặc không xưng | "bạn" ở đây là lỗi; dùng câu không chủ ngữ: "Cần cấu hình biến môi trường", "Hệ thống tự retry 3 lần" |
| Báo cáo gửi cấp trên, đối tác | Không xưng trong thân báo cáo; thư kèm theo theo dòng dưới | "nhóm dự án", tên đơn vị | Khung § 1.1 của `style-guide-vi.md` |
| README, hướng dẫn người dùng cuối, chữ trên giao diện, release note công khai | Theo quy ước sản phẩm có sẵn; chưa có quy ước thì "bạn" trong câu mô tả. Bước làm luôn viết mệnh lệnh không chủ ngữ ("Mở Cài đặt"), không "bạn hãy" | "chúng tôi" | Đây là quy tắc chung về "bạn"; các file khác trỏ về đây |
| Mail / chat công việc nội bộ | Theo quan hệ thật: "anh / chị / em", tên riêng | "em", "tôi", "mình" | Giữ đúng thứ bậc của nguồn; không đổi xưng hô khi sửa |
| Mail B2B, báo giá, đề xuất gửi đối tác | "anh/chị" (chưa rõ giới tính), "Quý công ty" (văn bản trang trọng) | "em" nếu người viết trẻ hơn / cấp dưới; "tôi" khi ngang hàng hoặc chưa rõ; "chúng tôi", "bên em" khi nói thay công ty | "bạn" trong mail B2B đọc như thư hàng loạt. Tuổi và thâm niên thắng chức danh: người mua trẻ chức nhưng lớn tuổi vẫn là "anh/chị" |
| Thông báo dịch vụ, trạng thái gửi người dùng dịch vụ | "Quý khách" | "chúng tôi" | Ngôn ngữ thường, không thuật ngữ |
| Thông báo trang trọng, thông cáo | "Quý vị" | "chúng tôi" | |

- **Một cách xưng hô cho cả văn bản.** "Quý khách" ở đầu và "bạn" ở cuối là lỗi dễ thấy nhất. Muốn thân hơn ở một phần thì đổi độ dài câu và từ, không đổi đại từ.
- **"chúng tôi" và "chúng ta".** "chúng tôi" (không gồm người đọc) cho văn bản của tổ chức; "chúng ta" chỉ khi thật sự gồm người đọc. "chúng ta" trên trang giới thiệu công ty là lỗi hay gặp của AI.
- **"em" không phải tự hạ mình.** Người trẻ hơn / cấp dưới viết "em xin gửi anh báo giá" là đúng mực. Người cấp cao xưng "em" với người cấp dưới thì lạ.
- **Danh từ ngôi thứ ba không phải lời gọi.** "người dùng", "bên mua" dùng trong điều khoản, mô tả; không viết "Người dùng hãy đăng ký" — viết "Quý khách vui lòng đăng ký".
- **Mở và kết thư theo mức quan hệ.** "Kính gửi anh/chị …" (lần đầu, trang trọng) · "Chào anh/chị …" (đã quen) · "Anh/chị ơi" (chat, không dùng trong mail). "Thân mến" chỉ với người đã quen.

## 2. Văn thể theo loại văn bản (bổ sung `style-guide-vi.md` § 1)

- Release note: thì quá khứ, mở bằng việc đã làm: "Đã sửa lỗi…", "Đã thêm…".
- User story: "Là [vai trò], tôi muốn [việc], để [lợi ích]". Không "Như một [vai trò]" (dịch máy từ "As a").
- Thông báo lỗi cho lập trình viên: nói điều gì xảy ra và cần làm gì; không "Quý khách"; không đổ lỗi người dùng.
- Khảo sát mới: tránh thang "đồng ý / không đồng ý" (người trả lời có xu hướng đồng ý); hỏi trực tiếp về tính chất cần đo ("Mức độ dễ tìm thấy nút Lưu"). Khi sửa câu chữ một bảng hỏi đang dùng, không đổi thang đo; chỉ nêu ghi chú.
