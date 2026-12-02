# Hướng dẫn văn phong — ngôn ngữ, số liệu và lỗi hay gặp (tiếng Nhật, tiếng Anh)

Phần của style-guide.md (tách thành 4 file: style-guide-principles.md, style-guide-vi.md, style-guide-ja-en.md, style-guide-general.md).

Chi tiết cho các nguyên tắc chính của `SKILL.md`. Glossary và quy tắc riêng của dự án (khóa `project_rules`, `glossary` trong `.writing-style/style.config.json`) được ưu tiên hơn file này.

## 2. Tiếng Nhật

- Tiếng Nhật công việc tự nhiên: です・ます và 敬語 phù hợp; lịch sự nhưng không khiêm quá mức; câu ngắn, dễ đọc.
- Không dịch từng chữ từ tiếng Việt; giữ đúng chủ ngữ và thứ bậc; không nâng mức cam kết.
- Khi rút gọn tin gửi cấp trên hay đối tác, giữ dạng khiêm nhường của động từ (ご報告します, 対応いたします), không đổi sang dạng thường.
- Không lặp ご確認 / ご対応 / いただけますでしょうか khi không cần.
- Các từ trạng thái không thay cho nhau được — giữ đúng từ nguồn muốn nói:

| Từ | Nghĩa |
|---|---|
| 予定 | dự kiến / theo kế hoạch |
| 検討中 | đang cân nhắc |
| 確認中 | đang xác nhận |
| 可能性があります | có thể, chưa xác nhận |
| 対応済み | đã xử lý xong |
| 対応中 | đang xử lý |

**Văn thể theo loại tài liệu** (`style-guide-principles.md` § 0 mục 7): thiết kế, đặc tả, slide → である調, dòng liệt kê có thể kết thúc bằng 体言止め; báo cáo, mail, chat gửi người → です・ます và các quy tắc ở trên. Sửa file tiếng Nhật có sẵn: giữ văn thể của file đó (`style-guide-principles.md` § 0 mục 8).

**Viết kỹ thuật tiếng Nhật** (phỏng theo skill `japanese-tech-writing`, giấy phép MIT; thông báo bản quyền ở `THIRD-PARTY-NOTICES.md` của gói và cuối `ng-vocab-ja.md`). Các mục 1–6 của `style-guide-principles.md` § 0 áp dụng nguyên; phần riêng cho tiếng Nhật:

- Lập luận: không 断定 khi chưa có căn cứ; điều chưa chắc thì ghi rõ chưa chắc ở chỗ nào và vì sao.
- Chủ thể: thay động từ kiểu dịch che chủ thể bằng câu nêu ai / cái gì làm gì (「この結果は X を示唆している」→「測定値が X であることから、Y と判断できる」). Không あなた — dùng 利用者, 担当者, 開発者. Không 「AI」「ツール」「システム」 mơ hồ khi đã có tên sản phẩm, mô-đun hay lớp.
- Thuật ngữ: glossary dự án (khóa `glossary`) trước, sau đó là từ dịch quen dùng trong ngành; katakana đã cố định trong glossary giữ nguyên.
- Không câu chỉ để nối như 「以上をまとめると」「ここまで見てきたように」 khi sau đó không có gì mới.
- **Khoảng trắng — chỉ ở file tài liệu mới** (thiết kế, đặc tả, slide, báo cáo): khoảng trắng nửa cỡ giữa chữ Nhật và chữ / số La-tinh (「Python で書く」「約 3 倍」), không đặt cạnh 約物 (「（API）」「API、」). Văn bản chat, mail, ticket theo glossary và ví dụ giao tiếp của dự án; dạng cố định trong glossary dự án giữ nguyên; dịch hoặc sửa file có sẵn giữ quy ước của file đó (`style-guide-principles.md` § 0 mục 8).
- Từ và cụm cần bỏ hoặc thay, bảng tự soát tiếng Nhật: `ng-vocab-ja.md`.

## 3. English (EN)

- Văn bản EN dùng ngôn ngữ công việc đơn giản: ngắn, rõ, chủ động; từ thông dụng; chỉ thuật ngữ ngành cần thiết; không biệt ngữ kinh doanh hay giọng quảng cáo. Hướng dẫn, runbook, thông báo lỗi, prompt cho AI và văn bản cho người đọc không phải bản ngữ: thêm `plain-language-general.md`, `plain-language-languages.md` (câu ngắn, can / will / must, điều kiện trước lệnh).
- Văn thể theo loại tài liệu (`style-guide-principles.md` § 0 mục 7): thiết kế, đặc tả, slide → câu ngắn, dòng liệt kê dạng cụm danh từ hoặc câu mệnh lệnh; yêu cầu bắt buộc viết "must" / "shall" theo quy ước sẵn có của tài liệu; báo cáo, mail → câu đầy đủ, chủ động, có chủ ngữ; hướng dẫn thao tác dùng câu mệnh lệnh thay cho "you". Từ và cụm rỗng EN: `ng-vocab-en.md`.
