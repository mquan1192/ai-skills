# Mẫu theo loại tài liệu (J–R)

Phần của document-patterns.md (tách thành 2 file: document-patterns-a-i.md, document-patterns-j-r.md).

Thứ tự tham chiếu cho từng loại tài liệu. Chỉ dùng các phần mà nguồn có; không tạo mục rỗng, không ép đủ mọi mục. Ở chế độ `Polish`, giữ nguyên cấu trúc của người dùng.

## J. Đề xuất hướng đi / phương án
1. Bối cảnh và vấn đề: 1–2 câu có hệ quả (vấn đề gì, nếu để nguyên thì sao), không phải một nhãn
2. Hiện trạng / dữ liệu sẵn có
3. Các phương án
4. Lợi ích, hạn chế, rủi ro
5. Điều kiện cần xác nhận
6. Khuyến nghị và bước tiếp theo

Tách việc đã làm với hướng đi tương lai; tính khả thi chưa kiểm chứng không phải lợi ích đã đạt.

## K. Bài viết, blog, bài chia sẻ kỹ thuật
1. Mở bằng điều cụ thể: một con số, một tình huống, hoặc kết luận chính; bài kể một câu chuyện thì mở bằng câu đố và giữ lời giải lại (`craft-general.md` § 3) — không mở bằng câu chung ("Trong thời đại số…") hay câu dạo đầu ("Hãy cùng tìm hiểu…").
2. Thân bài theo một mạch: vấn đề → cách làm / dữ liệu → kết quả → giới hạn.
3. Kết ở sự thật cụ thể cuối cùng hoặc việc tiếp theo; không đoạn "Tóm lại" nhắc lại, không câu chốt cảm thán.
4. Đề mục dạng câu hỏi được dùng khi đoạn dưới trả lời đúng câu hỏi đó (bài hỏi đáp, FAQ, bài hướng dẫn); không đặt câu hỏi chỉ để dẫn dắt.

Giữ quan điểm, trải nghiệm và chi tiết riêng của người viết; có mẫu hoặc hồ sơ giọng văn thì theo `voice-profile.md`. Soát kỹ nhóm A–C của `ai-tells-a-b.md`, `ai-tells-c-f.md` — bài viết là nơi các dấu hiệu đó dày nhất.

## L. Thông báo, thông cáo, tin nội bộ
Tin nội bộ kể một câu chuyện (dự án, con người) theo mục K. Thông báo theo khung dưới đây; lời văn theo `craft-general.md` § 6.

1. Điều gì thay đổi / xảy ra
2. Ảnh hưởng tới ai, từ khi nào
3. Người đọc cần làm gì (nếu có), hạn
4. Liên hệ khi cần hỗ trợ

Một cách xưng hô suốt thông báo (`vietnamese-register-address.md` § 1). Không thổi phồng ("bước tiến quan trọng", "hành trình mới"); tiếng Việt gửi người dùng bên ngoài: không câu so sánh nhất thiếu chứng cứ (`vietnamese-register-terms.md` § 6).

## M. Release note, changelog
Khung và thứ tự mục: skill `report` (`references/frames.md` § 7); thay đổi phá vỡ đứng đầu, trong đó việc người đọc phải làm đứng trước, lý do sau.
- Mỗi mục một thay đổi, một câu nếu được; tiếng Việt mở bằng "Đã thêm…", "Đã sửa…".
- Giữ số phiên bản, mã ticket, tên API như nguồn. Không viết "cải thiện hiệu năng" khi không có số đo.

## N. Thông báo lỗi, chữ trên giao diện
- Thông báo lỗi: điều gì xảy ra → nguyên nhân nếu biết → người dùng làm gì để tiếp tục. Không đổ lỗi người dùng, không "Oops", không mã lỗi trơ trọi khi người đọc là người dùng cuối.
- Nút và nhãn: động từ ngắn ("Lưu", "Thử lại"); theo glossary giao diện của sản phẩm; tiếng Việt theo `vietnamese-register-terms.md` § 3 và § 5 (chữ dài hơn tiếng Anh).

## O. Runbook, quy trình vận hành
1. Mục đích, khi nào dùng runbook này
2. Điều kiện trước (quyền, máy, công cụ)
3. Các bước — mỗi bước một lệnh, điều kiện trước lệnh, cảnh báo đứng trước bước của nó
4. Cách kiểm tra kết quả
5. Quay lui (rollback) khi thất bại
6. Báo cho ai

Theo `plain-language-general.md`, `plain-language-templates.md`. Lệnh trong khối code, chép chạy được.

## P. Commit message, mô tả PR
- Dòng tiêu đề commit: mệnh lệnh, tiếng Anh, ASCII, khoảng 50–72 ký tự, theo quy ước dự án (ví dụ Conventional Commits). Thân commit có thể bằng tiếng Việt nếu dự án cho phép.
- Mô tả PR: theo khuôn PR của repo nếu có; không có thì: thay đổi gì → vì sao → cách kiểm thử → rủi ro / việc còn lại. Không "PR này nhằm…".

## Q. Prompt, chỉ dẫn cho AI (AGENTS.md, CLAUDE.md, skill)
- Một chỉ dẫn một câu; điều kiện đặt trước; "phải" / "must" cho bắt buộc, không "nên" / "should".
- Một từ một nghĩa suốt prompt; định nghĩa từ riêng ở lần dùng đầu.
- Nói việc cần làm và tiêu chí đạt, không chỉ nói điều cần tránh; ví dụ đầu vào → đầu ra khi định dạng quan trọng.
- Theo `plain-language-templates.md` § 5.

## R. Trả lời trong luồng (chat, comment, review)
- Câu đầu là câu trả lời hoặc quyết định.
- Người đọc đã có ngữ cảnh: không kể lại vấn đề và quá trình chẩn đoán; chỉ giữ lý do có thể đổi quyết định của họ và liên kết họ cần để làm (`ai-tells-c-f.md` mục 26).
- Chi tiết dài để cho ticket hay tài liệu, đưa liên kết.
