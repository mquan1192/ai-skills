# Dấu hiệu văn AI — nhận ra và sửa (nhóm C–F)

Phần của ai-tells.md (tách thành 3 file: ai-tells-a-b.md, ai-tells-c-f.md, ai-tells-exceptions.md).

Đọc khi chạy chế độ Humanize hoặc Audit, và ở bước soát bản nháp của mọi chế độ. Danh mục nhóm, thứ tự độ mạnh và phần "Khi nào không sửa" phỏng theo skill `humanizer` (MIT, thông báo bản quyền ở `NOTICES.md` của skill); ví dụ tiếng Việt, tiếng Nhật viết mới cho skill này.

## C. Thổi phồng và mượn uy tín

Sự thật bên dưới thường đúng: giữ sự thật, bỏ phần trang trí.

| # | Dấu hiệu | Sửa |
|---|---|---|
| 12 | Từ AI dùng quá nhiều — EN: delve, crucial, pivotal, robust (nghĩa bóng), seamless, showcase, underscore, testament, tapestry, landscape (nghĩa trừu tượng), vibrant, meticulous, intricate, enhance · VI: "then chốt", "vượt trội", "toàn diện", "đột phá", "mạnh mẽ", "nâng tầm", "khai phóng", "hành trình" (nghĩa bóng), "bức tranh toàn cảnh" · JA: 「不可欠」「重要な役割を果たす」「包括的」「シームレス」 | Thay bằng từ thường hoặc bỏ; xem thêm `ng-vocab-<lang>.md` |
| 13 | Thổi phồng ý nghĩa: "đánh dấu bước ngoặt", "góp phần định hình", "để lại dấu ấn", "mở ra kỷ nguyên mới", "tương lai đầy hứa hẹn"; mục khuôn "Thách thức và triển vọng" | Giữ sự thật, bỏ ý nghĩa gán thêm; kết ở sự thật cụ thể cuối cùng hoặc kế hoạch thật nếu nguồn có |
| 14 | Liên hệ mơ hồ: "gắn liền với", "liên quan đến", "associated with" | Gọi tên quan hệ (sáng lập, phụ trách, gây ra). Không biết quan hệ thì giữ cách nói cũ |
| 15 | Cụm phân từ gắn thêm cho "sâu": EN "…, highlighting / reflecting / ensuring…"; VI "…, qua đó khẳng định…", "…, góp phần thể hiện…" | Giữ sự thật; bỏ cụm gắn thêm trừ khi nguồn chứng minh điều nó nói |
| 16 | Giọng quảng cáo: "nằm giữa lòng", "điểm đến không thể bỏ lỡ", "trải nghiệm tuyệt vời", "renowned", "breathtaking" | Nói thứ đó là gì. Tiếng Việt: câu so sánh nhất có thể là quảng cáo phải có chứng cứ (`vietnamese-register-terms.md` § 6) |
| 17 | Mượn uy tín: "các chuyên gia cho rằng", "nhiều nghiên cứu chỉ ra", danh sách báo đài đã nhắc tên | Nguồn (văn bản người dùng đưa) nêu tên nguồn thật thì dùng tên đó. Không có thì giữ nhận định và ghi chú "cần nguồn" ở cuối; chỉ bỏ ở chế độ Rewrite khi người dùng đồng ý. Thiếu trích dẫn một mình không phải dấu hiệu |
| 18 | Né "là / có": "đóng vai trò là", "đóng vai trò như", "serves as", "boasts", "features" | Dùng "là", "có" |

## D. Trình bày theo luật

| # | Dấu hiệu | Sửa |
|---|---|---|
| 19 | In đậm trang trí; danh sách mà mục nào cũng có nhãn đậm và dấu hai chấm | Bỏ in đậm; nhãn không mang thông tin riêng thì viết thành câu. Giữ in đậm cho kết luận hoặc chỗ dễ hiểu sai (`style-guide-principles.md` § 0 mục 5) |
| 20 | Tiêu đề trang trí: Viết Hoa Mọi Chữ (EN), emoji hay mũi tên trong tiêu đề, đường kẻ ngang giữa mọi mục, tiêu đề cấp 1 lặp lại tên tài liệu, tiêu đề viết cho hay ("Quyết định, trên một màn hình") | Tiêu đề gọi tên nội dung, viết hoa kiểu câu; bỏ trang trí. Dấu ➞, ※ ở đầu một dòng kết luận hay ghi chú (`page-form.md` § 3) không phải dấu hiệu |
| 21 | Ngoặc kép cong “…” khi người viết / định dạng đích dùng ngoặc thẳng | Theo quy ước của file. *Yếu* |

## E. Đồ thừa của chat và của bản nháp (bỏ ngay)

| # | Dấu hiệu | Sửa |
|---|---|---|
| 22 | Lời chatbot: "Câu hỏi rất hay!", "Chắc chắn rồi!", "Hy vọng thông tin này hữu ích", "Bạn có muốn em…?", "Dưới đây là…" · JA: 「お役に立てれば幸いです」(trong văn bản độc lập) | Bỏ lớp bọc, giữ nội dung. Lời chào và ký tên của thư thật thì giữ |
| 23 | Rào về giới hạn hiểu biết của mô hình rồi đoán lấp chỗ trống: "chưa có nhiều tài liệu công khai… có lẽ ông ấy…", "tính đến lần cập nhật dữ liệu cuối…" | Bỏ phần đoán; nói rõ nguồn không cho biết điều gì. Mốc thời gian và phạm vi thật của số liệu ("theo số liệu đến 30/11", "theo khảo sát nội bộ") không phải dấu hiệu: giữ nguyên |
| 24 | Câu đầu lặp lại tiêu đề ngay bên trên | Bỏ câu lặp |
| 25 | Viết về chính tài liệu thay vì chủ đề: "hàm này được thêm để thay cách cũ…", "mọi điểm chưa xác nhận đều được đánh dấu thay vì đoán" (câu dẫn bảng và "Nhận xét:" của khung báo cáo `style-guide-vi.md` § 1.1 không tính) | Nói về chủ đề. Lịch sử thay đổi chỉ để trong changelog, release note, hướng dẫn chuyển đổi. Giữ ghi chú nguồn người đọc theo được và lưu ý làm đổi việc người đọc phải làm. *Yếu* khi chỉ một câu |

## F. Sai người đọc

| # | Dấu hiệu | Sửa |
|---|---|---|
| 26 | Trả lời trong luồng mà kể lại vấn đề, quá trình chẩn đoán, bằng chứng, rồi mới tới quyết định ở dòng cuối | Quyết định lên đầu; chỉ giữ lý do có thể đổi việc người đọc đồng ý hay không (thường là một sự thật họ chưa có và liên kết cần để làm). Chẩn đoán đầy đủ để cho ticket / tài liệu. Chỉ áp dụng khi thấy được ngữ cảnh luồng |
