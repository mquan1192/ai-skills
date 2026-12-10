# Hướng dẫn văn phong — ngôn ngữ, số liệu và lỗi hay gặp (thuật ngữ, số liệu, nguồn)

Phần của style-guide.md (tách thành 4 file: style-guide-principles.md, style-guide-vi.md, style-guide-ja-en.md, style-guide-general.md).

Chi tiết cho các nguyên tắc chính của `SKILL.md`. Glossary và quy tắc riêng của dự án (khóa `project_rules`, `glossary` trong `.writing-style/style.config.json`) được ưu tiên hơn file này.

## 4. Thuật ngữ

- Giữ thuật ngữ dự án hoặc nguồn đã dùng (tên mô-đun, thuật toán, màn hình, sản phẩm, phiên bản; ví dụ API, GPU, Pipeline, Benchmark). Không đổi tên thuật toán, mô-đun hay phiên bản; không "chuẩn hóa" một thuật ngữ chưa được định nghĩa.
- Một thứ, một tên (W-2): khi một thứ đã có tên trong tài liệu ("gói cập nhật") thì giữ tên đó; không đổi sang "bản cập nhật", "file gửi lên" cho cùng thứ.
- Tài liệu chuyên ngành: chỉ thêm chú thích thuật ngữ EN / JA / VI khi được yêu cầu hoặc khi khái niệm cần giải thích; không thêm vào mọi văn bản.
- Viết tắt: dùng ít. Xử lý mỗi từ viết tắt ở lần dùng đầu — "dạng đầy đủ (VIẾT TẮT)" — hoặc trong một danh sách thuật ngữ của tài liệu, để người ngoài nhóm không gặp từ viết tắt chưa giải thích:
  - Từ phổ biến, không mơ hồ (ví dụ TC = test case, OK / NG = đạt / không đạt, SRS = đặc tả yêu cầu phần mềm) và từ nguồn hay glossary đã định nghĩa: viết đầy đủ.
  - Từ riêng của nhóm / dự án mà nguồn không định nghĩa (tên môi trường, vai trò, hệ thống, nhóm): không đoán dạng đầy đủ. Giữ nguyên và đánh dấu ở lần dùng đầu, ví dụ "STG (cần xác nhận dạng đầy đủ)"; nhiều từ chưa rõ thì thêm một yêu cầu ngắn ở cuối.

## 5. Số liệu và phép tính

- Giữ đúng giá trị, đơn vị và mốc thời gian. Không tự tính số mới trừ khi được yêu cầu; nếu được yêu cầu, dùng số có nguồn và kiểm công thức.
- Ngày tương đối ("hôm nay", "thứ Sáu tới", "tuần sau") giữ như nguồn; không đổi thành ngày lịch trừ khi được yêu cầu.
- Không làm tròn làm đổi nghĩa; không đổi mẫu số hay điều kiện so sánh.
- Giữ cỡ mẫu, bộ dữ liệu thử và điều kiện đánh giá khi nguồn có.
- Số đo (hiệu năng, thời gian, số lần chạy thử): ghi số lần chạy, độ dao động (min–max hoặc độ lệch), công cụ đo và yếu tố giới hạn khi biết; chạy một lần thì ghi "1 lần". Nguồn không có thì không thêm — giữ điều nguồn có, không ngụ ý nhiều hơn.
- Từ mơ hồ cần con số hay định nghĩa (W-4): "nhanh", "ổn định", "dễ dùng", "tối ưu", "đáng kể" → ghi giá trị đo; chưa đo thì viết "chưa đo" (khi sửa văn bản của người khác: giữ từ và đánh dấu, không bịa số).
- Tách bạch: mốc chuẩn và thực tế, giá trị tuyệt đối và tỉ lệ, dữ liệu quan sát và tự khai, số đo và ý kiến, tương quan và nhân quả.

## 6. Dữ liệu thiếu — giữ đúng trạng thái

| Ghi | Nghĩa |
|---|---|
| `0` | giá trị thật bằng không |
| để trống | chưa nhập / không có dữ liệu |
| N/A | không áp dụng |
| chưa đo | chưa có kết quả đánh giá |
| chưa xác nhận | có thông tin nhưng chưa được xác nhận |

Không đổi cái này thành cái kia.

## 7. Nguồn và tham chiếu

- Nhiều tài liệu: biết nguồn của từng câu; giữ đúng mã, phiên bản, ngày và dạng tham chiếu như `(Tài liệu - 3.5)`.
- Không gộp nội dung mâu thuẫn thành một kết luận: viết một dòng ngắn nêu điều cần xác nhận. Không bịa nguồn hay trích dẫn.

## 8. Giới hạn của kết luận

Giữ mọi giới hạn ảnh hưởng tới kết luận: thiếu dữ liệu, mẫu nhỏ, điều kiện thử khác, bên yêu cầu chưa xác nhận, chưa thử trên môi trường thật, chỉ là kết quả thử nghiệm hay bản mẫu. Xu hướng của một chỉ số chưa phải bằng chứng cải thiện.

## 9. Những điều cần tránh

- Khen, chào hỏi hay câu rào đón nguồn không cần; nhắc lại yêu cầu của người dùng; giải thích thay đổi không ai hỏi.
- Nhiều tiêu đề cho nội dung đơn giản; bảng khi một đoạn văn hay gạch đầu dòng đã rõ. Bảng dành cho số liệu, lịch, việc cần làm và so sánh theo thuộc tính. Lý lẽ viết thành đoạn văn trước bảng, sau bảng có câu nhận xét; một ô bảng chứa một ý, không chứa nhiều quy tắc.
- Rút ngắn bằng cách bỏ ý; giọng quảng cáo; câu chung chung kiểu tư vấn.
- Phép thử "dự án khác" (W-1): câu đặt vào tài liệu của dự án khác vẫn đúng y nguyên là câu không nói gì — bỏ đi, hoặc thay bằng cơ chế hay con số cụ thể mà nguồn có. W-1 áp cho câu nội dung, không áp cho câu nêu cấu trúc hay quan hệ ("Có hai nguyên nhân.", "Tuy nhiên, kết quả ở chi nhánh thì khác.").
- Dòng không quyết gì (W-5): "xử lý các trường hợp ngoại lệ", "sẽ xem xét", "TBD" → nói ai làm gì, khi nào **nếu nguồn có**; nguồn không có thì đổi dòng đó thành câu hỏi mở kèm người phải trả lời ("Cần xác nhận: … — <ai trả lời>"). Không bịa người phụ trách hay ngày.
- Thêm giả thuyết, việc cần làm hay hạn chót; đổi kết luận hay trách nhiệm; biến đề xuất thành quyết định; kết luận vượt quá số liệu.

## 10. Lỗi hay gặp (soát nhanh)

| Lỗi | Ví dụ lệch nghĩa |
|---|---|
| Nâng trạng thái | "có thể cải thiện" → "đã cải thiện"; 可能性があります → です |
| Mất điều kiện | "sau khi nhận file X sẽ phân tích" → "sẽ phân tích sớm" |
| Bịa người / hạn | "nhờ kiểm tra" → "nhờ kiểm tra trước thứ Sáu" |
| Gộp nguồn | hai giá trị khác nhau → một giá trị |
| Mất ngoại lệ | "mọi trường hợp trừ B" → "mọi trường hợp" |
| Thừa cấu trúc | tin chat 3 dòng → tài liệu có tiêu đề và nhiều mục |
