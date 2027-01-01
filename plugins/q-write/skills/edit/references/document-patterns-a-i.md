# Mẫu theo loại tài liệu (bố cục, A–I)

Phần của document-patterns.md (tách thành 2 file: document-patterns-a-i.md, document-patterns-j-r.md).

Thứ tự tham chiếu cho từng loại tài liệu. Chỉ dùng các phần mà nguồn có; không tạo mục rỗng, không ép đủ mọi mục. Ở chế độ `Polish`, giữ nguyên cấu trúc của người dùng.

## Bố cục (mọi báo cáo và loại tài liệu)
Áp dụng khi tái cấu trúc, viết lại hoặc dựng tài liệu; ở chế độ `Polish` chỉ áp dụng khi người dùng yêu cầu đổi bố cục. Bố cục đổi hình thức, không đổi độ dài: ở chế độ `Summarize`, kết quả vẫn ngắn hơn rõ rệt (tiêu đề ngắn, danh sách thay cho câu dài).
1. Tiêu đề và đề mục của báo cáo, tài liệu nêu nội dung, không phải câu hỏi ("Kết quả kiểm thử", không phải "Kiểm thử thế nào?"). Riêng báo cáo tiếng Anh được dùng câu hỏi của người đọc khi đoạn dưới trả lời đúng câu đó. Bài viết: xem K (`document-patterns-j-r.md`).
2. Danh sách cho các mục ngang hàng cùng loại, các bước, điều kiện và phát hiện (kể cả trong ô bảng tính), mỗi mục một dòng, có một câu dẫn nói các mục là gì. Lập luận có quan hệ "vì", "nhưng", "nên" giữ ở văn xuôi (`flow-open-lists.md` § 2).
3. Đề mục tóm đại ý của phần dưới trong khoảng 8 chữ ("Chi phí: có thể giảm khoảng 20 triệu/tháng"), không phải câu mô tả dài (`page-form.md` § 2). Với định dạng có cỡ chữ (bảng tính, văn bản, slide), tiêu đề và đầu cột bảng lớn hơn và đậm hơn nội dung; trong Markdown hoặc chat, dùng cấp đề mục.
4. Biểu đồ và hình: không chồng chữ (nhãn, chú giải, tên trục, nhãn dữ liệu). Kiểm tra bản đã dựng, không chỉ mã nguồn; sửa bằng cách đổi cỡ, dời chú giải, rút gọn nhãn hoặc đổi loại biểu đồ.
5. Báo cáo tiếng Việt (báo cáo ngắn một màn hình: khung rút gọn của `style-guide-vi.md` § 1.1) theo trình tự: tiêu đề → tóm tắt (kết quả chính, ý nghĩa, việc cần quyết) → mục đích / phạm vi → phương pháp → kết quả → điều kiện → kết luận chung. Mỗi bảng có một câu dẫn; sau bảng số liệu có "Nhận xét:" / "Kết luận:" nêu số chính; kết luận chung kèm "Định hướng:". Số theo định dạng Việt (1.234,5), ngày dd/mm/yyyy (không thêm năm khi nguồn không có). Lời văn: `style-guide-vi.md` § 1.1. Khung mục ba ngôn ngữ của báo cáo, tờ trình, báo cáo sự cố, bàn giao: skill `report` (`references/frames.md`, `references/frames-project.md`).

## A. Chat / Slack
- Ngắn, tự nhiên, lịch sự; mục đích nằm ở dòng đầu.
- Đoạn ngắn, hoặc gạch đầu dòng khi có nhiều ý.
- Ít hoặc không mở đầu / kết thúc xã giao. Tin nhắn vẫn là tin nhắn, không thành thư chính thức.

## B. Email công việc
1. Mục đích liên hệ: 1–2 câu có hệ quả (việc nào, mốc nào, cần gì), không phải một nhãn
2. Thông tin chính
3. Việc người nhận cần xác nhận hoặc thực hiện
4. Hạn chót, chỉ khi nguồn có

Giữ quan hệ cấp bậc giữa người gửi và người nhận. Không tự thêm hạn chót hay yêu cầu phản hồi.

## C. Báo cáo tiến độ
1. Tình trạng chung
2. Đã làm
3. Đang làm
4. Vấn đề / rủi ro
5. Kế hoạch tiếp theo

Tách rõ: đã làm / đang làm / dự kiến / chờ xác nhận.

## D. Báo cáo kỹ thuật / sự cố
Báo cáo sự cố gửi khách hoặc cấp trên theo khung của skill `report` (`references/frames-project.md` § 1). Khung dưới đây cho ghi chép kỹ thuật trong nhóm.

1. Triệu chứng hoặc vấn đề
2. Điều kiện xảy ra
3. Phương pháp và phạm vi kiểm tra
4. Kết quả thực tế
5. Nguyên nhân đã xác nhận hoặc giả thuyết
6. Cách sửa / biện pháp
7. Kết quả kiểm thử lại hoặc vấn đề còn lại

Không phải báo cáo nào cũng cần đủ bảy mục. Giữ nguyên chính xác: log, mã lỗi, tham số; thuật toán, module, API, giao diện; môi trường và điều kiện kiểm thử; số lần chạy, tỷ lệ, thời gian xử lý; đạt / không đạt; trường hợp ngoại lệ. Giả thuyết không bao giờ được viết như nguyên nhân gốc đã xác nhận.

## E. Phân tích và thiết kế hệ thống
Giữ ba tầng tách biệt:
- **WHAT** (cái gì): yêu cầu / nghiệp vụ, hệ thống phải làm gì; đầu vào, đầu ra, quy tắc nghiệp vụ; phạm vi, điều kiện, tiêu chí nghiệm thu.
- **WHO / WHERE / WHEN** (ai / ở đâu / khi nào): ai thực hiện, ở bước nào, hệ thống hoặc nhóm nào chịu trách nhiệm, thứ tự và thời điểm.
- **HOW** (như thế nào): kiến trúc, module, giao diện; thuật toán, xử lý dữ liệu; công nghệ và cấu hình.

Không trộn yêu cầu đã xác nhận với phương án triển khai đề xuất; không thêm chức năng, không đổi phạm vi.

## F. Backlog / ticket (Jira hoặc công cụ tương tự)
Tiêu đề: ngắn, nêu rõ mục tiêu, theo dạng "động từ + đối tượng + kết quả mong đợi"; giữ mã công việc và tên chức năng.

Mô tả (chỉ các phần có nội dung):
1. Bối cảnh / mục đích: 1–2 câu nêu hiện trạng, vấn đề và hệ quả, không phải một nhãn
2. Phạm vi
3. Yêu cầu cụ thể
4. Kết quả mong đợi / tiêu chí nghiệm thu, chỉ khi nguồn có
5. Tham chiếu, giữ nguyên

Không tự bịa tiêu chí nghiệm thu, không biến đề xuất thành yêu cầu đã thống nhất.

## G. Biên bản họp
Khung, cách đọc transcript và nhãn cho thông tin thiếu: skill `digest` (`references/minutes.md`). Sửa một biên bản có sẵn: giữ khung của nó, tách ý kiến từng bên với kết luận, không biến ý kiến thành quyết định.

## H. Hướng dẫn sử dụng / SOP
1. Mục đích và phạm vi
2. Điều kiện tiên quyết / chuẩn bị
3. Các bước theo thứ tự
4. Kết quả cần kiểm tra
5. Lưu ý quan trọng
6. Lỗi thường gặp và cách xử lý

Viết cụ thể: ai, khi nào, ở màn hình / sheet / chức năng nào, nhập giá trị gì, điều không được làm, kiểm tra kết quả ở đâu. Không đưa lý thuyết dài vào trong các bước.

## I. Báo cáo đánh giá / KPI / hiệu quả
1. Mục tiêu đánh giá
2. Phạm vi và nguồn dữ liệu
3. Phương pháp đo
4. Kết quả chính
5. Phân tích và hạn chế
6. Kết luận, đề xuất

Giữ các phân biệt về dữ liệu trong `style-guide-general.md` § 5–§ 6. Khi so sánh giữa các kỳ, giữ nguyên điều kiện đo và cách chuẩn hóa. Không khẳng định cải thiện chỉ dựa vào một chỉ số khi nguồn không đủ cơ sở. Mỗi bảng kết quả có câu dẫn và "Nhận xét:" nêu số chính; phần kết luận kèm "Định hướng:".
