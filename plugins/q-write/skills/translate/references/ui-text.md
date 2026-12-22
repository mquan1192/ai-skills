# Chữ giao diện và dấu câu tiếng Nhật

Đọc khi bản dịch có chữ giao diện (nút, nhãn, tiêu đề màn hình, thông báo lỗi, chú thích) hoặc khi đích là tiếng Nhật. File này bổ sung `translation-tone.md` và `translation-check.md`; quy ước của dự án hoặc bản dịch có sẵn của sản phẩm đứng trên file này.

Nguồn ý: § 1 và § 3 phỏng theo phần "Copy" của unslop và `references/cjk.md` (Damir Sokolovsky, CC BY 4.0, https://creativecommons.org/licenses/by/4.0/; đã viết lại cho việc dịch, thêm tiếng Việt); § 2 lấy ý từ `translation-expertise` của kyoten-skills (MIT). Chi tiết: `NOTICES.md` của skill này.

## 1. Chữ giao diện

- Nhãn, nút, tiêu đề ngắn: dịch theo việc nút làm, không dịch câu dài. "Search anything…" → "Tìm kiếm" / 「検索」 / "Search".
- Nhãn, nút, tiêu đề, chú thích ngắn không có dấu chấm cuối. Đoạn nhiều câu giữ dấu chấm. Tiếng Nhật: câu đầy đủ trong chú thích vẫn kết thúc bằng 「。」; nhãn và nút thì không.
- Không thêm dấu chấm than, lời chào hay từ quảng cáo (seamless, magic, 革新的, "tuyệt vời") mà nguồn không có. Nguồn có thì dịch đúng mức, không làm mạnh hơn.
- Một số liệu thay đổi giữ mốc so sánh của nguồn ("+12% so với tháng trước", 「前月比 +12%」). Nguồn không có mốc thì không tự thêm; ghi vào phần cần xác nhận.
- Nhãn đã có bản địa hóa trong sản phẩm: dùng đúng bản đó. Chưa có: giữ nhãn gốc, nghĩa trong ngoặc lần đầu (`translation-tone.md` § 1 mục 4).
- Độ dài: tiếng Việt thường dài hơn tiếng Nhật và tiếng Anh. Nhãn dịch dài hơn nhiều so với nguồn thì ghi chú để người làm giao diện xem có tràn không.

## 2. Dấu câu và khoảng trắng khi đích là tiếng Nhật

- Văn xuôi dùng dấu toàn khổ 「、」「。」; ngoặc trích 「」, trích lồng 『』. Trong code, lệnh, tên tiếng Anh giữ dấu nửa khổ.
- Số và chữ Latin viết nửa khổ (`1,234`, `API`); không trộn toàn khổ và nửa khổ cho cùng loại ký tự trong một file.
- Khoảng trắng giữa chữ Nhật và chữ Latin / số: theo quy ước của file hoặc dự án. Không có quy ước mà bản dịch giao cho khách Nhật: hỏi, hoặc không đặt khoảng trắng và nói rõ điều đó (`style-guide-ja-en.md` § 2 của skill `edit` nêu hai chuẩn). Một kiểu cho cả file (`q write pptx-check --jp-space` của skill `edit` kiểm kiểu này trong .pptx).
- Chữ kana, chữ Hán và ký hiệu Nhật (！ ？ ： （ ）) viết toàn khổ; không dùng katakana nửa khổ (`ｻｰﾊﾞｰ`).
- 長音 cuối từ katakana: theo glossary; không có thì giữ (サーバー, ユーザー).
- Tiêu đề song ngữ dạng `日本語 (English)` chỉ khi dự án đã dùng dạng này.
- Không dùng chữ nghiêng cho tiếng Nhật; nhấn mạnh bằng chữ đậm hoặc 「」.

## 3. Ngôn ngữ của trang

- Văn bản HTML hoặc chuỗi giao diện tiếng Nhật: ghi ngôn ngữ của trang (`lang="ja"`) khi file có chỗ khai báo, để trình duyệt chọn đúng dạng chữ Hán và cách ngắt dòng. Không sửa phần code khác.
- Phông: không đổi phông khi chỉ được nhờ dịch. Bản dịch tiếng Nhật đặt trong phông chỉ có chữ Latin thì ghi chú để người làm giao diện chọn phông có chữ Nhật.
