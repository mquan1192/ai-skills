# Viết đơn giản (Plain) — hướng dẫn, runbook, thông báo lỗi, prompt (theo ngôn ngữ)

Phần của plain-language.md (tách thành 3 file: plain-language-general.md, plain-language-languages.md, plain-language-templates.md).

Đọc khi chạy chế độ Plain, và khi viết hướng dẫn, runbook, thông báo lỗi, release note, commit / PR, prompt cho AI, hoặc văn bản sẽ đem dịch máy. Quy tắc tiếng Anh phỏng theo skill `SimpleEnglish` (MIT, thông báo bản quyền ở `NOTICES.md` của skill), skill đó lại dựa trên tinh thần của chuẩn ASD-STE100 (Simplified Technical English). Phần áp dụng cho tiếng Việt và tiếng Nhật viết mới cho skill này.

Mục tiêu: một người đọc thông minh nhưng ngoài ngành hiểu đúng sau một lần đọc. Không dùng cho văn quảng cáo hay văn thương hiệu (Plain bỏ phần thuyết phục): khi đó nói rõ và đề xuất dùng Plain cho phần tài liệu đi kèm.

## 2. Tiếng Anh

- Độ dài câu: thủ tục tối đa 20 từ, mô tả tối đa 25 từ. Code trong backtick, số kèm đơn vị, tên riêng tính là một từ.
- Thì đơn giản; không present perfect ("has completed" → "completed"); không cụm "-ing" sau dấu phẩy (", making it easy" → câu mới).
- Động từ khiếm khuyết: **can, will, must**. "should" bắt buộc → "must"; "should" khuyên → "We recommend …" hoặc nói lý do ("X is better because Y"), không xóa lời khuyên; "may / could" chỉ phép hoặc khả năng làm được → "can". **"may / might / could" chỉ sự không chắc chắn thì giữ ý không chắc chắn** ("It is possible that …", "not confirmed"); không đổi thành "can" hay câu khẳng định. "would" → viết lại thành điều kiện.
- Ngữ pháp đủ: không viết tắt kiểu "don't", giữ mạo từ, giữ "that".
- Không dấu chấm phẩy, không gạch ngang dài: viết hai câu hoặc gọi tên quan hệ ("because", "but", "for example").
- Từ quy ước: "make sure that" thay check / verify / confirm / validate / ensure **khi chúng cùng nghĩa** "bảo đảm điều X đúng"; giữ từ riêng khi là thao tác khác (validate input, verify a signature). Một tên cho tệp cấu hình ("configuration") suốt văn bản. "e.g." → "for example", "i.e." → "that is". "etc." chỉ được bỏ khi nguồn cho đủ danh sách; không thì giữ ý còn mở ("and other items").
- Động từ một chữ thay cụm động từ khi cùng nghĩa ("decrease", không "go down"; "start", không "kick off").
- Bảng đổi từ: `ng-vocab-en.md` § "Plain swaps".
- Strict (chỉ khi người dùng nêu STE, ASD-STE100 hay "compliance"): áp mọi quy tắc trên như giới hạn cứng (không ngoại lệ về độ dài câu, động từ khiếm khuyết, dấu chấm phẩy); mỗi từ dùng một nghĩa và một từ loại; nói một lần rằng không công cụ nào bảo đảm tuân thủ hoàn toàn và bộ từ điển chính thức tải miễn phí ở asd-ste100.org (skill này không chứa từ điển đó).

## 3. Tiếng Việt

- Câu ngắn: thủ tục khoảng 25 chữ, mô tả khoảng 35 chữ (tiếng Việt tính theo âm tiết, nên giới hạn dài hơn tiếng Anh; đây là mức gợi ý, không chấm điểm).
- Mệnh lệnh không chủ ngữ cho bước làm ("Mở màn hình Cài đặt"); không "bạn hãy", không "vui lòng" trong tài liệu nội bộ. Câu mô tả trong README / hướng dẫn người dùng cuối xưng hô theo `vietnamese-register-address.md` § 1.
- Mức bắt buộc: "phải" (bắt buộc), "có thể" (được phép), "không được" (cấm). Không dùng "nên" cho yêu cầu bắt buộc.
- Giữ thuật ngữ tiếng Anh theo `vietnamese-register-terms.md` § 3; một khái niệm một từ.
- "vv.", "...": nguồn cho đủ danh sách thì liệt kê đủ ("gồm A, B và C"); không thì giữ ý còn mở ("gồm A, B và các mục khác").

## 4. Tiếng Nhật

- Thủ tục: 「〜する。」 hoặc 「〜してください。」 theo quy ước của tài liệu; một bước một thao tác.
- Mức bắt buộc: 「必須」「〜する必要がある」(bắt buộc), 「〜できる」(được phép), 「〜しないこと」「禁止」(cấm). Không dùng 「〜したほうがよい」 cho yêu cầu bắt buộc.
- Tách câu dài nhiều 「〜が、〜し、〜ので」 thành nhiều câu; một câu khoảng 50–60 ký tự là mức gợi ý.
- Không dùng 「など」「等」 khi liệt kê được đủ.
