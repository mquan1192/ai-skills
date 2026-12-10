# Hai giọng: nội bộ và gửi người đọc

Bước 0 chốt giọng trước khi viết. Người dùng nêu giọng thì theo đó; không nêu thì theo khóa `voice_default` trong `.writing-style/style.config.json` (`reader` hoặc `internal`, mặc định `reader`). Khi không chắc, dùng giọng gửi người đọc.

Giọng nội bộ dành cho văn bản mà người đọc là chính nhóm làm việc, hoặc một tác tử (agent) khác, đang nắm cùng ngữ cảnh. Giọng gửi người đọc dành cho người không ở trong luồng làm việc đó. Hai giọng khác nhau ở độ dài, cách dùng mã và ký hiệu; mọi quy tắc giữ nghĩa của `SKILL.md` áp cho cả hai.

| | Giọng nội bộ | Giọng gửi người đọc |
|---|---|---|
| Dùng cho | Tin giữa các phiên làm việc hoặc giữa các tác tử (báo xong, báo bị chặn, giao việc, bàn giao), ghi chú làm việc, hàng đợi việc, biên nhận, log, ticket gửi người trong nhóm | File và văn bản người ngoài luồng làm việc đọc: báo cáo, đề xuất, tài liệu, biên bản, bản dịch, ticket gửi bên khác, mail, chat gửi người |
| Độ dài | Ngắn nhất mà vẫn đủ ý; theo giới hạn độ dài của dự án nếu có | Đủ để người đọc không cần hỏi lại |
| Mã quy trình | Được dùng (mã lựa chọn, mã yêu cầu, số thứ tự như `#1, 3–7`) | Không có trong thân bài. Nhãn quy trình và nhãn thứ tự mà bỏ đi không mất sự kiện nào (mã phần việc, mã lựa chọn, `#1`, OK / NG) thì bỏ hoặc thay bằng lời, không cần ghi chú. Mã mà nguồn hoặc glossary giải nghĩa thay bằng nghĩa đó. Mã nguồn không giải nghĩa thì không đoán và cũng không giữ trong thân bài: thân bài dùng danh từ chung mà ngữ cảnh nguồn cho, không thêm thứ tự, tên hay nội dung; mã đó đưa xuống ghi chú cuối để người gửi xác nhận. Mã đứng ở vị trí chủ thể ("X báo …", "chờ X duyệt") thì viết câu không cần chủ thể đó ("được báo …", "đang chờ duyệt"). Hình dạng của mã, hay việc mã giống một tên khác, không phải căn cứ. Mã người đọc cần để trả lời (ví dụ mã xác nhận) đứng trong khối chép riêng |
| Thông tin quy trình (đường dẫn, mã băm, phiên bản nguồn, mức kiểm tra) | Tự do | Một dòng siêu dữ liệu ngay dưới tiêu đề, hoặc mục "Nguồn". Bản gửi người ngoài tổ chức: chỉ những gì dự án cho phép (thường là ngày và phiên bản nguồn). Thân bài không có thông tin quy trình |
| Câu | Câu cụt được, miễn đủ ý | Câu đủ chủ ngữ và vị ngữ; không kiểu điện tín (`plain-language-general.md` § 1 mục 10) |
| Điểm chưa rõ | Ký hiệu được (❓) | Viết thành câu ở đúng mức của ký hiệu ("chưa xác nhận", "chưa chắc"), gắn vào phần mà ký hiệu đứng cạnh. Ký hiệu là trạng thái, không phải hành động: không viết thành việc đang làm, sẽ làm hay cần làm. Không rõ ký hiệu phủ phần nào thì giữ mức chưa chắc cho cả ý và hỏi ở ghi chú cuối; nguyên văn dài đưa ra phụ lục |

Khi thay mã hay ký hiệu bằng lời, Đúng đứng trước: giữ sự kiện, ngày (không thêm năm, thứ, giờ), trạng thái và mức chắc chắn trước, rồi mới bỏ mã.

Dự án có thể yêu cầu một dòng siêu dữ liệu (phiên bản bộ tri thức, ngày và phiên bản nguồn, mã tài liệu). Giọng gửi người đọc vẫn giữ dòng đó, nhưng đặt ở dòng siêu dữ liệu dưới tiêu đề hoặc mục "Nguồn", không rải trong thân bài. Quy tắc của dự án (khóa `project_rules`) quyết dòng nào bắt buộc và bản nào được mang ra ngoài.

Ví dụ áp dụng: `examples-28-31.md`, ví dụ 31.
