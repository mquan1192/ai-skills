# Hướng dẫn văn phong — ngôn ngữ, số liệu và lỗi hay gặp (tiếng Việt)

Phần của style-guide.md (tách thành 4 file: style-guide-principles.md, style-guide-vi.md, style-guide-ja-en.md, style-guide-general.md).

Chi tiết cho các nguyên tắc chính của `SKILL.md`. Glossary và quy tắc riêng của dự án (khóa `project_rules`, `glossary` trong `.writing-style/style.config.json`) được ưu tiên hơn file này.

## 1. Tiếng Việt

- Chuyên nghiệp và ngắn; dễ đọc, không hành chính; đúng thuật ngữ kỹ thuật; ưu tiên động từ và câu chủ động.
- Để ý các cụm sau khi chúng lặp hoặc không thêm nghĩa: "Hiện tại thì…", "Về phần…", "Nhằm mục đích…", "Tiến hành việc…", "Thực hiện công việc…", "Có thể thấy rằng…", "Điều quan trọng cần nhấn mạnh là…". Không xóa máy móc khi chúng mang nghĩa (ví dụ "hiện tại" là mốc thời gian thật).
- Dạng câu cần tránh (W-3): "không chỉ … mà còn …" khi không có hai ý thật · "đóng vai trò là" · "có thể nói rằng" · danh sách độn cho đủ ba mục · câu kết chỉ nhắc lại đoạn văn.
- Văn thể theo loại tài liệu (`style-guide-principles.md` § 0 mục 7): thiết kế, đặc tả, slide → câu ngắn, dòng liệt kê có thể ở dạng danh từ hoặc động từ không chủ ngữ ("Kiểm tra định dạng đầu vào trước khi lưu"); báo cáo, mail → câu đầy đủ, nêu chủ thể (§ 1.1); chat → câu ngắn, đủ ý. Từ và cụm rỗng tiếng Việt: `ng-vocab-vi.md`.
- Xưng hô theo loại văn bản và kênh, từ tiếng Anh giữ hay dịch, từ dịch máy cần bỏ, Unicode NFC và kiểu đặt dấu thanh: `vietnamese-register-address.md`, `vietnamese-register-terms.md`.

### 1.1 Báo cáo và tài liệu tiếng Việt — văn phong và khung

Áp dụng cho mọi báo cáo / tài liệu tiếng Việt; chỉ là văn phong và cách trình bày, không có danh sách từ cố định. Khung mục của từng loại báo cáo lấy ở skill `report` (`references/frames.md`); mục này nói về lời văn và trình tự chung.

- **Văn phong**: trung tính, khách quan, dựa trên số liệu ("ghi nhận", "cho thấy"); kết luận có chừng mực ("cần tiếp tục kiểm chứng …"); câu đầy đủ, nêu rõ chủ thể (tên tổ chức, tên sản phẩm đầy đủ); không dùng câu văn nói, không đánh giá cảm tính.
- **Cách báo cáo**: tiêu đề + thông tin đơn vị thực hiện → tóm tắt (kết quả chính, ý nghĩa, việc cần quyết; viết sau cùng, đặt đầu tiên) → mục đích / phạm vi (viết theo trình tự bối cảnh → vấn đề → câu hỏi báo cáo trả lời; không mở bằng "Báo cáo này trình bày…") → phương pháp ghi nhận và đánh giá → kết quả (mỗi bảng có 1 câu dẫn nói mục đích; sau bảng số có "Nhận xét:" / "Kết luận:" nêu đúng con số chính) → điều kiện / bảo mật khi triển khai (nếu có) → kết luận chung, "Định hướng:". Mục đánh số 1. / 1.1. Phần tổng quan hay tóm tắt: mỗi dòng là một câu có kết quả ("Hai bên thống nhất…", "Còn mở…"), không phải danh sách chủ đề.
- **Báo cáo ngắn** (đọc hết trong một màn hình) dùng khung rút gọn: tiêu đề, câu đầu là kết quả chung (ví dụ bao nhiêu phần đã xong), rồi chi tiết không nhắc lại câu đầu; mục đích và phương pháp chỉ viết riêng khi nguồn có. Không có đoạn mở hay câu "Nhận xét:" chỉ đếm lại các dòng vừa liệt kê. Ở báo cáo đủ khung, "Nhận xét:" nêu điều số liệu cho thấy mà bảng chưa nói (con số chính, tỉ lệ, chênh lệch).
- **Trình bày**: nhãn và tiêu đề ngắn, dạng danh từ, không dấu chấm cuối; nhãn khối kết cố định có dấu hai chấm; số kiểu Việt Nam (dấu phẩy thập phân, dấu chấm hàng nghìn: 1.234,5) cho số trong câu văn, còn phiên bản, mã, ID, code, dữ liệu máy đọc giữ nguyên, đơn vị viết bằng chữ; ngày dd/mm/yyyy. Định dạng chỉ quy định thứ tự và dấu phân cách, không thêm thành phần: nguồn không có năm, thứ hay giờ thì không thêm năm, thứ hay giờ.
- Quy tắc riêng của dự án (khóa `project_rules`) bổ sung cho mục này; tin chat ngắn hay ghi chú nội bộ không cần đủ khung báo cáo.
