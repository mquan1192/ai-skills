# Ví dụ trước / sau (ví dụ 24–27)

Phần của before-after-examples.md (tách thành 6 file: examples-1-9.md, examples-10-14.md, examples-15-17.md, examples-18-23.md, examples-24-27.md, examples-28-31.md).

Các cặp sửa tốt và sửa sai, mỗi cặp có lý do trong một dòng. Mọi ví dụ đều là nội dung bịa, trung tính (Công ty A, máy quét M1, phần mềm Lịch kho, chị Lan …); tên trong ví dụ chỉ là dữ liệu minh họa, không phải quy tắc. Mỗi ví dụ nêu điều nó dạy và chế độ áp dụng. Quy tắc gốc: W-1 … W-5 ở `style-guide-general.md` và `style-guide-vi.md`; W-6, W-7 ở cổng tự soát của `SKILL.md`.

## 24. Báo cáo kỹ thuật: nêu kết quả và chỗ còn thiếu, việc còn mở vẫn để mở (VI · Polish)

Trước: "Thuật toán xếp ca hiện tại tìm được ca có tải thấp nhất. Tuy nhiên qua đánh giá thì ca này không phải là ca do bộ phận Điều phối lựa chọn nên cần xem xét thêm."

Sau: "Thuật toán xếp ca đã tìm được ca có tải thấp nhất, nhưng kết quả chưa trùng với ca do bộ phận Điều phối chọn. Cần tiếp tục xác định tiêu chí chọn ca."

Vì sao: nêu thẳng kết quả và chỗ chưa đạt; giữ thuật ngữ; việc còn mở vẫn để mở, không thành kết luận.

## 25. Nối câu theo quan hệ có thật (VI · Polish)

Trước: "Máy chủ cũ hết bảo hành tháng 3. Máy mới chưa về. Lịch chuyển dữ liệu giữ nguyên."

Sau: "Máy chủ cũ hết bảo hành vào tháng 3, nhưng máy mới chưa về. Dù vậy, lịch chuyển dữ liệu vẫn giữ nguyên."

Sai (nối thừa): "Trước hết, cần lưu ý rằng máy chủ cũ hết bảo hành vào tháng 3. Bên cạnh đó, máy mới chưa về. Tuy nhiên, điều đáng nói là lịch chuyển dữ liệu vẫn giữ nguyên."

Sai (nối bịa): "Máy chủ cũ hết bảo hành vào tháng 3 nên máy mới chưa về." (nguồn không nói nhân quả)

Vì sao: hai chỗ đổi hướng (máy cũ hết hạn nhưng máy mới chưa có; vẫn giữ lịch dù thiếu máy) là thông tin mà người đọc không tự suy ra được, nên từ nối chỉ đặt ở đúng hai chỗ đó (`flow-connectives.md` § 3).

## 26. Cũ trước, mới sau (VI · Polish)

Trước: "Kho nhập hàng bằng máy quét mã vạch. Pin yếu khiến một số lần quét không được ghi nhận. Nhập tay là cách nhân viên xử lý các lần quét lỗi. Sai số lượng chủ yếu phát sinh ở bước nhập tay."

Sau: "Kho nhập hàng bằng máy quét mã vạch. Khi pin yếu, máy quét bỏ sót một số lần quét. Những lần bị bỏ sót, nhân viên phải nhập tay, và phần lớn sai số lượng phát sinh ở chính bước nhập tay này."

Sai (cắt tới rời rạc): "Kho dùng máy quét. Pin yếu gây sót. Nhân viên nhập tay. Sai số ở bước nhập tay."

Vì sao: mỗi câu mở bằng điều câu trước vừa nói (máy quét → lần bỏ sót → nhập tay), nên mạch liền mà không cần thêm từ nối nào (`flow-connectives.md` § 4).

## 27. Mở mục bằng luận điểm và móc vào phần trước (VI · Restructure)

Trước (đoạn trước kết bằng "…nên phần lớn thời gian chờ dồn vào khung 8:00–9:30."): "## 3. Phương án nhân sự / Phương án bố trí nhân sự gồm hai lựa chọn."

Sau: "## 3. Phương án nhân sự / Để giảm thời gian chờ ở khung 8:00–9:30, có hai cách bố trí nhân sự."

Sai (nối thừa): "Như đã trình bày ở phần trên, thời gian chờ là một vấn đề quan trọng. Vì vậy, phần này sẽ đi sâu phân tích các phương án nhân sự."

Vì sao: câu mở nhặt lại cụm "khung 8:00–9:30" của phần trước và nói ngay mục này có gì; bản Sai nói về chính văn bản thay cho nội dung (`flow-paragraphs.md` § 5).
