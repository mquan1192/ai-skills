# Dấu hiệu văn AI — nhận ra và sửa (khi nào không sửa)

Phần của ai-tells.md (tách thành 3 file: ai-tells-a-b.md, ai-tells-c-f.md, ai-tells-exceptions.md).

Đọc khi chạy chế độ Humanize hoặc Audit, và ở bước soát bản nháp của mọi chế độ. Danh mục nhóm, thứ tự độ mạnh và phần "Khi nào không sửa" phỏng theo skill `humanizer` (MIT, thông báo bản quyền ở `NOTICES.md` của skill); ví dụ tiếng Việt, tiếng Nhật viết mới cho skill này.

## Hay sót sau khi sửa

Soát lại bản nháp tìm đúng các dấu hiệu này: 1 (phủ định để nâng), 2 (câu chốt), 6 (bộ ba), 8 (gạch ngang), 19 (nhãn đậm). Các mục 6, 9 và 19 là nơi bản sửa hay làm rơi sự thật, tên, số, ngày, trích dẫn: đối chiếu lại với nguồn.

## Khi nào không sửa

- Cụm từ nằm trong trích dẫn, tên riêng, tiêu đề tác phẩm, hoặc đoạn đang bàn về chính cụm đó.
- Lời chào, lời cảm ơn và ký tên của thư; "nhờ anh/chị xem giúp" trong tin nhắn thật. Những thứ này có từ trước chatbot.
- Văn bản viết trước cuối năm 2022 không phải văn AI.
- Câu chữ bắt buộc của khung báo cáo tiếng Việt (`style-guide-vi.md` § 1.1): câu dẫn bảng, "Nhận xét:", "Kết luận:", "Định hướng:".
- Lặp lại tên đầy đủ của mô-đun, sản phẩm thay vì đại từ: văn kỹ thuật cần một tên cho một thứ (`style-guide-principles.md` § 0 mục 3).
- Liệt kê, phép đối, câu hỏi khi nghĩa thật sự cần; tiêu đề dạng câu hỏi chỉ hợp ở bài viết (báo cáo, tài liệu theo `document-patterns-a-i.md`: tiêu đề là câu khẳng định).
- Dấu hiệu *yếu* đứng một mình. Người đọc đoán "văn AI" theo cảm giác thường sai, và văn người cũng nhiễm thói quen AI: cần nhiều dấu hiệu cùng lúc.
- **Văn bản thân mật** (tin chat, comment, bài than phiền): viết thường, viết tắt ("ko", "nhé", "lmk"), câu cụt, nhấn mạnh kiểu "Tệ. Thật. Sự." là giọng của thể loại. Một dấu hiệu chưa đủ (trừ lời chatbot, mục 22); cần hai dấu hiệu không liên quan mới viết lại. Giữ nguyên độ gắt của người viết: "tệ hại" vẫn là "tệ hại".

Nếu có hồ sơ giọng văn hoặc mẫu của người viết (`voice-profile.md`) cho thấy họ vốn viết như vậy (dùng gạch ngang, câu ngắn cụt, nhiều câu hỏi), thì đó là giọng của họ, không phải dấu vết AI.

## Giữ những chi tiết mang giọng người viết

Trừ khi làm hỏng nghĩa, giữ: chi tiết cụ thể và lạ (một địa chỉ thật, một câu nói thật); cảm xúc lẫn lộn, điều chưa giải quyết; từ lóng, liên tưởng gắn với một thời, một nhóm; lựa chọn ngôi thứ nhất người viết giải thích được; câu chen ngang, tự sửa lời thật. Bài viết cá nhân giữ quan điểm, sự không chắc chắn, sự hài hước của người viết; văn bản kỹ thuật, pháp lý, tham khảo thì trung tính.

---

Danh mục gốc của `humanizer` dựa trên trang Wikipedia "Signs of AI writing" (WikiProject AI Cleanup); mục "Khi nào không sửa" phỏng theo phần "When not to act" và "Voice" của `humanizer`, cộng các ngoại lệ riêng của skill này. Ý chung "chỉ sửa câu có dấu hiệu" cũng có trong `lieflat-less-ai-tone` (repo `writing-dna-skill`, PolyForm Noncommercial); file này không dùng văn bản, danh sách hay cấu trúc của skill đó.

Thông báo bản quyền và toàn văn giấy phép MIT của `humanizer`: `NOTICES.md` (thư mục gốc của skill).
