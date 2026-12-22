# Mạch văn — chuyển đoạn, tổng hợp, giải thích, phép liên kết

Phần của flow.md (tách thành 3 file: flow-open-lists.md, flow-connectives.md, flow-paragraphs.md).

Dùng cho Restructure, Summarize và Rewrite; Polish và Humanize không dùng file này. Phạm vi theo chế độ và phép thử bỏ: đầu `flow-open-lists.md`.

## 5. Chuyển đoạn và chuyển mục

- Câu đầu của đoạn hoặc mục mới nhặt lại một từ hay một cụm của phần vừa kết, rồi mới đưa ý mới.
- Câu nối và câu luận điểm đều cần đứng đầu. Khi cần câu nối với phần trước, câu nối đứng trước và câu luận điểm đứng ngay sau. Thường một câu làm được cả hai việc, ví dụ "Để giảm X, có hai cách …".
- Câu chuyển nêu ý của phần, không tường thuật việc văn bản làm; không viết "Phần trên đã xét X, phần này xét Y".
- Câu cuối mục nêu điều rút ra hoặc việc tiếp theo, không nhắc lại nội dung vừa viết. Không có điều rút ra mới thì mục kết ở sự kiện cuối cùng. Tóm tắt cuối phần chỉ dành cho phần rất dài hoặc phức tạp.
- Các mục ngang hàng trong một danh sách nối với câu dẫn chứ không nối với nhau, nên giữa chúng không cần câu chuyển.

## 6. Tổng hợp theo chủ đề

- Gói trao đổi qua lại (chat, mail, họp) theo chủ đề. Câu đầu nêu kết quả: điều đã chốt, đúng mức chắc của nguồn, và số việc còn mở. Không mở bằng câu kể ai trao đổi với ai. Sau đó là điều đã rõ theo từng chủ đề, rồi điều còn mở.
- Tên người chỉ ghi ở chỗ họ nhận việc, đặt điều kiện, khác ý, hoặc khi mức chắc của một ý phụ thuộc vào người nói. Chỉ tách theo từng bên khi hai bên khác ý. Mỗi mốc nói một lần.
- Không thêm quyết định, người phụ trách hay mốc thời gian mà nguồn không có. Khung biên bản họp do skill `digest` (minutes) quy định; mục này chỉ nói cách viết từng ý trong khung đó.

## 7. Giải thích cho người ngoài nhóm

- Định nghĩa thuật ngữ và từ viết tắt bằng lời thường ở lần dùng đầu, khi nguồn hoặc glossary cho nghĩa. Không có nghĩa thì không đoán (`voices.md`).
- Viết ra bước suy luận mà người trong nhóm hay bỏ qua. Người viết thấy hai câu liền nhau vì họ biết bước ở giữa; người đọc thì gặp một cú nhảy.
- Sau một nhận định trừu tượng, cho một ví dụ hoặc con số mà nguồn có.
- Câu đối lập chỉ dùng để chặn một cách hiểu sai có thật (`ai-tells-a-b.md` mục 1).

Trước: "Đã bật chế độ dự phòng cho cụm B, RPO giữ nguyên."
Sau: "Đã bật chế độ dự phòng cho cụm máy chủ B: nếu máy chính hỏng, máy phụ tự nhận việc. Lượng dữ liệu tối đa có thể mất khi có sự cố (RPO) không đổi."

## 8. Các phép liên kết tiếng Việt

Bảng dưới gọi tên các phép liên kết theo hệ thuật ngữ quen dùng trong ngôn ngữ học văn bản tiếng Việt và chỉ giữ những phép dùng được trong văn bản công việc. Cột cuối trỏ về mục tương ứng: mục 1–2 ở `flow-open-lists.md`, mục 3–4 ở `flow-connectives.md`, mục 5–8 ở file này.

| Nhóm | Phép | Cách dùng trong văn bản công việc | Mục |
|---|---|---|---|
| Chung cho mọi loại câu | Lặp từ vựng | Nhắc lại đúng thuật ngữ; không đổi từ cho hay | 4 |
| | Lặp ngữ pháp | Các mục ngang hàng viết cùng một khuôn câu | 2 |
| | Phép đối | Hai vế tương phản cùng khuôn; chỉ dùng khi cả hai vế mang thông tin | 3 |
| | Thế đồng nghĩa | Hạn chế trong văn kỹ thuật; chỉ dùng từ bao khi không thể nhầm | 4 |
| | Liên tưởng | Phần cũ có thể là thứ suy ra được ("cuộc họp … biên bản") | 4 |
| | Tuyến tính | Xếp câu theo đúng thứ tự thời gian, hoặc nhân trước quả sau, để thứ tự tự nói lên quan hệ mà không cần từ nối; đảo thứ tự thì phải có từ báo | 3 |
| Liên kết hợp nghĩa | Thế đại từ | "này / đó / vậy" + danh từ; chỉ một thứ có thể được trỏ tới | 4 |
| | Tỉnh lược yếu | Lược phần câu trước đã nói rõ (thường là chủ ngữ) khi chủ đề tiếp tục; câu vẫn đủ nòng cốt | 4 |
| | Nối lỏng | Từ nối đầu một câu đủ thành phần ("Tuy nhiên, …") | 3 |
| Liên kết trực thuộc | Tỉnh lược mạnh, nối chặt | Câu thiếu nòng cốt hoặc mở bằng "Nhưng …", "Nên …"; hợp với chat, hạn chế trong tài liệu | 3, 4 |
| Liên kết nội dung | Liên kết chủ đề | Giữ một chủ đề qua đầu các câu (song song), hoặc lấy phần mới của câu trước làm đầu câu sau (móc xích) | 4 |
| | Liên kết lôgic | Quan hệ giữa hai câu thể hiện bằng thứ tự (tuyến tính) hoặc bằng từ nối | 3 |

Hai từ trong bảng ít người còn nhớ từ thời đi học. "Tỉnh lược" là lược bớt phần mà câu trước đã nói rõ. "Tuyến tính" là để thứ tự câu tự nói lên quan hệ. Phép lặp ngữ âm (vần, nhịp) không có trong bảng vì văn bản công việc không dùng nó để liên kết; nhịp chỉ là cách soát câu (`craft-general.md` § 7).

Các phép trên chỉ là phương tiện. Thêm từ nối không cứu được một đoạn thiếu chủ đề và thiếu luận điểm, nên mục 2 (`flow-open-lists.md`) vẫn đi trước.

## Cơ sở

Cơ sở cho cả ba file `flow-*.md`. Mục 4 dựa trước hết vào Gopen & Swan, "The Science of Scientific Writing" (1990), và thêm Williams & Bizup, *Style* bản 12, các bài "Cohesion and Coherence" và "Emphasis". Mục 1, 2 và 5 theo Minto, *The Pyramid Principle*. Các nhóm quan hệ ở mục 3 theo Halliday & Hasan, *Cohesion in English*; bản thân bảng từ nối do skill tổng hợp. Mục 8 theo hệ phép liên kết của Trần Ngọc Thêm, *Hệ thống liên kết văn bản tiếng Việt*.
