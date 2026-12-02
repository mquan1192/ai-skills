# Dấu hiệu văn AI — nhận ra và sửa (nhóm A–B)

Phần của ai-tells.md (tách thành 3 file: ai-tells-a-b.md, ai-tells-c-f.md, ai-tells-exceptions.md).

Đọc khi chạy chế độ Humanize hoặc Check, và ở bước soát bản nháp của mọi chế độ. Danh mục nhóm, thứ tự độ mạnh và phần "Khi nào không sửa" phỏng theo skill `humanizer` (MIT, thông báo bản quyền ở `NOTICES.md` của skill); ví dụ tiếng Việt, tiếng Nhật viết mới cho skill này.

## Vì sao văn AI có những dấu hiệu này

Mô hình ngôn ngữ chọn cách viết hợp với nhiều người đọc nhất, nên câu chữ đều đều và chung chung. Người viết thật chọn cho một người đọc, một chủ đề, nên câu chữ không đều và cụ thể. Mọi dấu hiệu dưới đây là một dạng của lựa chọn "mặc định" đó:

- **Dàn dựng** — câu báo hiệu tầm quan trọng thay vì thêm sự thật.
- **Nhịp theo luật** — bộ ba, gạch ngang dài, câu mở giống nhau dùng khắp nơi, dù nghĩa không cần.
- **Thổi phồng** — chuyện bình thường được gọi là bước ngoặt, di sản, có chuyên gia đứng sau.
- **Trình bày theo luật** — in đậm, viết hoa, emoji gắn vào mọi mục.
- **Đồ thừa** — lời chào, lời mời của chatbot; ghi chú về cách soạn còn sót lại.
- **Sai người đọc** — trả lời trong luồng mà giảng lại bối cảnh người đọc đã biết.

Mỗi câu giữ lại phải đưa cho người đọc điều họ chưa có. Từ ngữ "kiểu AI" đổi theo từng thế hệ mô hình; thói quen cấu trúc thì ở lại, nên nhóm A–B đứng đầu.

## Độ mạnh: khi nào được sửa

- **Mạnh** (nhóm A, mục 1–5): thấy một lần là đủ lý do sửa.
- **Thường**: sửa khi rõ ràng câu không thêm thông tin.
- **Yếu** (ghi *yếu*): một mình chưa đủ; chỉ sửa khi cùng đoạn có thêm dấu hiệu khác.

Ở chế độ Humanize, chỉ đụng tới câu có dấu hiệu, và chỉ đổi phần gây ra dấu hiệu đó; câu không dính gì để y nguyên, khung bài (tiêu đề, thứ tự mục, danh sách, bảng) giữ nguyên. Chưa chắc là dấu hiệu thì coi như không phải. Các chế độ Rewrite / Voice được viết lại rộng hơn, nhưng vẫn theo quy tắc giữ nghĩa của `SKILL.md`.

## A. Dàn dựng thay vì nói thẳng (mạnh)

| # | Dấu hiệu | Dạng hay gặp | Sửa |
|---|---|---|---|
| 1 | Phủ định để nâng (không phải X mà là Y) | EN: "not X but Y", "it's not just X, it's Y", "X rather than Y", tách hai câu "This does not mean X. It means Y." · VI: "không phải… mà là…", "không chỉ… mà còn…" khi chỉ có một ý thật, "vấn đề không nằm ở… mà ở…", "tưởng là… hóa ra…" · JA: 「〜ではなく〜だ」「〜というより〜」「一見〜だが実は〜」 | Nói thẳng vế khẳng định. Giữ phép đối chỉ khi vế phủ định sửa một hiểu lầm người đọc thật sự có, hoặc cả hai vế đều mang thông tin |
| 2 | Câu chốt một dòng, mảnh câu kịch tính | Đoạn một câu nhắc lại đoạn trước; "Đó mới là điều quan trọng.", "Hãy đọc lại câu đó."; câu đặt tên cho điều ví dụ vừa cho thấy ("Điều này cho thấy tầm quan trọng của…"); chuỗi mảnh câu ("Không tiếng ồn. Không chờ đợi."); "Tóm lại" nhắc lại phán đoán đã nói | Bỏ câu chốt lặp ý. Giữ câu ngắn khi nó mang sự thật hay hệ quả mới. Gộp chuỗi mảnh câu thành một câu có ý cụ thể |
| 3 | Câu nghe sâu sắc | "Câu hỏi thực sự là…", "Suy cho cùng…", "Cốt lõi của vấn đề…", "X là ngôn ngữ của Y", "X không phải công cụ mà là tấm gương" · JA: 「本質的には」「結局のところ」 | Thay bằng nhận định cụ thể |
| 4 | Dạo đầu trước khi vào ý | "Hãy cùng tìm hiểu…", "Dưới đây là những gì bạn cần biết", "Nói thật nhé?", "Vấn đề là thế này:", "Phần khó nhất là…" (khi không gọi tên thứ đó) · EN: "Let's dive in", "Here's the thing" · JA: 「では見ていきましょう」 | Bỏ phần dạo đầu, nói luôn ý; "phần khó là X" → nói X |
| 5 | Cãi với người không có mặt | "Tôi không nói rằng…", "Nói cho rõ…", "Có thể bạn nghĩ… nhưng…", "Một cách làm hấp dẫn là… nhưng…" khi không ai nêu cách đó | Bỏ phần biện hộ; nếu có ý thật thì nói ý đó. Giữ phản biện có ghi nguồn hoặc phương án người đọc thật sự cân nhắc |

## B. Nhịp theo luật

| # | Dấu hiệu | Sửa |
|---|---|---|
| 6 | Bộ ba gượng: ba danh từ, ba ví dụ song song, ba câu ngắn rồi một bài học ("đổi mới, cảm hứng và tầm nhìn") | Mỗi mục phải là một ý khác nhau; không thì gộp hoặc phát triển mục mạnh nhất. Nghĩa cần ba thì giữ ba |
| 7 | Nhiều câu liền nhau mở bằng cùng chủ ngữ ("Hệ thống… Hệ thống… Hệ thống…") | Gộp câu, đổi chủ ngữ, hoặc mở bằng hành động; không cấm hẳn từ đó |
| 8 | Gạch ngang dài (—, –, ` -- `) dùng làm dấu nối giữa hai mệnh đề, lặp lại nhiều lần | Từ hai gạch nối mệnh đề trong một đoạn: thay bằng dấu chấm, phẩy, hai chấm, ngoặc, hoặc viết lại câu. Một gạch là *yếu*. Không tính: gạch trong code, lệnh, đường dẫn, URL; khoảng số ("5–10"); cặp tên ("Nhật – Việt – Anh", "Hà Nội – Tokyo"); dòng nhãn kiểu "1. Đúng — …" và tiêu đề đã có quy ước; mẫu giọng văn / quy ước file có dùng gạch (khi đó giữ tần suất tương đương) |
| 9 | Rào đón chồng lớp: "có lẽ có thể phần nào", "could potentially", 「〜かもしれない可能性がある」 | Giữ một mức không chắc chắn đúng như nguồn; bỏ phần chồng. "có lẽ", "thường" đứng một mình là thói quen người, không phải dấu hiệu. *Yếu* |
| 10 | (EN) Gạch nối ghép sau danh từ: "the report is high-quality" | Giữ gạch nối trước danh từ, bỏ sau danh từ. *Yếu* |
| 11 | Bị động, mất chủ thể: "Kết quả được lưu tự động" | Thể chủ động khi làm rõ ai làm gì (`style-guide-principles.md` § 0 mục 2). *Yếu* |
