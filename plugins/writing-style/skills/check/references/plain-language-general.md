# Viết đơn giản (Plain) — hướng dẫn, runbook, thông báo lỗi, prompt (quy tắc chung)

Phần của plain-language.md (tách thành 3 file: plain-language-general.md, plain-language-languages.md, plain-language-templates.md).

Đọc khi chạy chế độ Plain, và khi viết hướng dẫn, runbook, thông báo lỗi, release note, commit / PR, prompt cho AI, hoặc văn bản sẽ đem dịch máy. Quy tắc tiếng Anh phỏng theo skill `SimpleEnglish` (MIT, thông báo bản quyền ở `NOTICES.md` của skill), skill đó lại dựa trên tinh thần của chuẩn ASD-STE100 (Simplified Technical English). Phần áp dụng cho tiếng Việt và tiếng Nhật viết mới cho skill này.

Mục tiêu: một người đọc thông minh nhưng ngoài ngành hiểu đúng sau một lần đọc. Không dùng cho văn quảng cáo hay văn thương hiệu (Plain bỏ phần thuyết phục): khi đó nói rõ và đề xuất dùng Plain cho phần tài liệu đi kèm.

## 1. Quy tắc chung (mọi ngôn ngữ)

1. **Phân loại từng đoạn.** *Thủ tục* (bảo người đọc làm gì): câu mệnh lệnh, một lệnh một câu. *Mô tả* (giải thích): thì đơn giản, một chủ đề một đoạn, tối đa khoảng sáu câu một đoạn.
2. **Không đụng** code, định danh, lệnh, cờ, đường dẫn, thông báo lỗi trích nguyên văn, tên sản phẩm và sự thật. Nguồn không cho số hay nguyên nhân thì giữ câu chung. Viết đơn giản không được xóa mức không chắc chắn có thật, lời khuyên, hay phần còn mở của một danh sách.
3. **Điều kiện đặt trước lệnh**, có dấu phẩy: "Nếu build lỗi, đọc log." / "If the build fails, read the log." / 「ビルドが失敗した場合は、ログを確認する。」
4. **Nêu chủ thể, thể chủ động.** Bước làm viết mệnh lệnh không chủ ngữ ("Chạy migration"); mô tả nêu chủ thể khi nguồn cho biết. Không biết ai làm thì giữ bị động; không đoán chủ thể. Xưng hô với người đọc theo `vietnamese-register-address.md` § 1.
5. **Một từ, một nghĩa** suốt văn bản. Khi nhiều từ chỉ cùng một việc (ví dụ "kiểm tra" và "xác nhận" cho cùng một thao tác), chọn một từ và giữ nguyên; khi chúng là các việc khác nhau (kiểm tra định dạng khác xác minh chữ ký) thì giữ các từ khác nhau. Chuỗi danh từ dài hơn ba từ thì tách bằng giới từ ("giá trị timeout của connection pool").
6. **Đưa thuật ngữ và điều kiện trước bước cần nó.** Định nghĩa khái niệm ở lần dùng đầu, dưới mười từ ("idempotent (chạy hai lần vẫn an toàn)"). Không định nghĩa tên sản phẩm, tên chuẩn (Postgres, S3, HTTP) hay chính công cụ tài liệu nói về. Nêu máy, cờ hoặc bước trước mà lệnh phụ thuộc **khi nguồn hoặc ngữ cảnh cho biết**: "Khởi động lại service" → "Khởi động lại service `sync` trên máy chạy job". Nguồn không cho biết thì không đoán: ghi "Cần xác nhận: máy chạy lệnh này" ở cuối. Định nghĩa thuật ngữ cũng chỉ dùng nghĩa nguồn hoặc nghĩa chuẩn của ngành.
7. **Nói sự thật, không nói tầm quan trọng.** Bỏ từ không mang sự thật ("đơn giản", "dễ dàng", "mạnh mẽ", "toàn diện", "nhằm mục đích"); không "không chỉ X mà còn Y"; không bộ ba trang trí; không đoạn "Tóm lại" nhắc lại ý trong văn bản ngắn. Tài liệu dài có tóm tắt ở đầu (phép thử 30 giây, cổng tự soát điểm 9 của `SKILL.md`).
8. **Trình bày chỉ khi có cấu trúc thật.** Không nhãn đậm mở đầu, không in đậm để nhấn, không emoji, không tiêu đề cho đoạn hai câu. Danh sách dọc cho từ ba mục song song hoặc các bước; câu dẫn kết bằng dấu hai chấm; mỗi mục một lệnh.
9. **Cảnh báo: lệnh hoặc điều kiện trước, rủi ro sau.** "Không chạy lệnh này trên production. Lệnh xóa các dòng không khớp nguồn."
10. **Câu đầy đủ, không kiểu điện tín.** Ngắn nhưng đủ ngữ pháp: "Bảo đảm file tồn tại trước khi chạy lệnh", không "Check file trước run".
