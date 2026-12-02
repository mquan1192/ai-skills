# Viết đơn giản (Plain) — hướng dẫn, runbook, thông báo lỗi, prompt (mẫu và tự soát)

Phần của plain-language.md (tách thành 3 file: plain-language-general.md, plain-language-languages.md, plain-language-templates.md).

Đọc khi chạy chế độ Plain, và khi viết hướng dẫn, runbook, thông báo lỗi, release note, commit / PR, prompt cho AI, hoặc văn bản sẽ đem dịch máy. Quy tắc tiếng Anh phỏng theo skill `SimpleEnglish` (MIT, thông báo bản quyền ở `NOTICES.md` của skill), skill đó lại dựa trên tinh thần của chuẩn ASD-STE100 (Simplified Technical English). Phần áp dụng cho tiếng Việt và tiếng Nhật viết mới cho skill này.

Mục tiêu: một người đọc thông minh nhưng ngoài ngành hiểu đúng sau một lần đọc. Không dùng cho văn quảng cáo hay văn thương hiệu (Plain bỏ phần thuyết phục): khi đó nói rõ và đề xuất dùng Plain cho phần tài liệu đi kèm.

## 5. Mẫu theo loại văn bản

| Loại | Kiểu | Mẫu |
|---|---|---|
| Thông báo lỗi, đầu ra CLI | Thủ tục | Điều gì xảy ra (quá khứ) → nguyên nhân nếu biết → lệnh hay điều kiện để sửa. "Kết nối database thất bại. Mật khẩu của user `app` không đúng. Đặt lại `DB_PASSWORD` rồi kết nối lại." Không đổ lỗi người dùng, không "Oops" |
| Runbook, SOP | Thủ tục | Mỗi bước một lệnh, điều kiện trước; cảnh báo đứng trước bước của nó |
| Báo cáo sự cố, postmortem | Mô tả, quá khứ | Mốc giờ và con số: "14:02–14:31 UTC, 12% request lỗi. Lần deploy lúc 14:00 bỏ bước làm nóng cache." Nói điều đã biết; điều chưa biết ghi "chưa rõ", điều nghi ngờ ghi "chưa xác nhận" — không thay bằng rào đón mơ hồ, cũng không khẳng định |
| Commit, mô tả PR | Dòng tiêu đề mệnh lệnh, thân mô tả | Không "PR này nhằm…"; thân theo giới hạn câu mô tả |
| Release note, changelog API | Mô tả | Một mục một thay đổi, một câu nếu được. Thay đổi phá vỡ: lệnh trước ("Cập nhật lời gọi `v2/users`. Trường `name` tách thành `first_name` và `last_name`.") |
| Prompt, AGENTS.md, skill cho AI | Thủ tục | Một chỉ dẫn một câu; một từ một nghĩa (mô hình coi "check", "verify", "validate" là ba việc); điều kiện đặt trước ("Nếu build lỗi, dừng lại"); không "nên" — mô hình hiểu "nên" là tùy chọn: viết "phải" / "must" hoặc bỏ |
| Thông báo trạng thái, macro hỗ trợ | Mô tả | Việc gì, bao lâu, dữ liệu ra sao. Không "Chúng tôi chân thành xin lỗi vì mọi bất tiện có thể đã gây ra" thay cho sự thật |
| Chuẩn bị văn bản để dịch máy | Plain | Một nghĩa một từ, ngữ pháp đủ (mạo từ, "that", chủ ngữ) bỏ bớt chỗ người dịch phải đoán |
| Chữ trên giao diện, trạng thái rỗng | Thủ tục, giới hạn độ dài | Nút, nhãn là tên kỹ thuật, không áp giới hạn câu. "Chưa có dự án. Tạo dự án để bắt đầu." |

## 6. Trả lời trong chat

1. Câu đầu là câu trả lời hoặc kết quả; không nhắc lại câu hỏi.
2. Mặc định viết văn xuôi; danh sách / bảng chỉ khi nội dung có hình dạng đó (các khối riêng, từ ba mục song song, các bước, so sánh theo thuộc tính). Khối code khi người đọc phải chép.
3. Không lời mở ("Chắc chắn rồi") và lời kết ("Hy vọng giúp được").
4. Không rút gọn thông báo lỗi trích nguyên văn, cảnh báo an toàn, hay câu xác nhận trước thao tác không hoàn tác được.

## 7. Tự soát (Plain)

1. Ba câu dài nhất: đếm từ; quá giới hạn thì tách.
2. Tìm và xử lý từng chỗ (EN): `'` (viết tắt), `has been`, `should`, `may`, `;`, `—`, `, making`, `**`, các từ đồng nghĩa của "check" và "config". VI: "nên" trong yêu cầu, "vv.", "bạn hãy", tiêu đề cho đoạn dưới ba câu.
3. Đọc từng bước: bước có nêu máy, cờ hay bước trước mà người đọc cần không? Không có mà nguồn cho biết thì thêm; nguồn không cho biết thì ghi "Cần xác nhận" ở cuối.
4. So với nguồn: mức không chắc chắn, lời khuyên, phần còn mở của danh sách còn nguyên.

Chế độ Check theo bộ quy tắc này: báo từng lỗi gồm số mục (file này), đoạn lỗi, câu sửa; không trích số quy tắc của chuẩn ASD-STE100 theo trí nhớ.

---

ASD-STE100 là chuẩn của ASD (Aerospace, Security and Defence Industries Association of Europe); skill này không chép nội dung hay từ điển của chuẩn.

Thông báo bản quyền và toàn văn giấy phép MIT của `SimpleEnglish`: `NOTICES.md` (thư mục gốc của skill).
