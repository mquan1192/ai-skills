# Dịch Nhật – Việt – Anh (chuẩn bị, mức chắc chắn, lịch sự)

Phần của translation.md (tách thành 2 file: translation-tone.md, translation-check.md); từ 3.0.0 thuộc skill `translate`, trước đó nằm trong skill `edit`.

Đọc khi người dùng nhờ dịch một câu, một thư, một file (skill `translate`). Dịch ý định, sắc thái và mức lịch sự của nguồn, không dịch từng chữ. Sau khi dịch, soát theo ngôn ngữ đích như một văn bản viết mới.

File `style-guide-*.md`, `ng-vocab-*.md`, `ai-tells-*.md`, `vietnamese-register-*.md`, `plain-language-*.md` nhắc dưới đây nằm trong `references/` của skill `edit` (cùng gói); script `fact_check.py`, `pptx_check.py` nằm trong `scripts/` của skill `edit`.

## 1. Trước khi dịch

1. **Đọc hết nguồn một lần** trước khi dịch câu đầu: loại văn bản, người viết, người đọc, quan hệ giữa hai bên, mục đích (báo cáo, nhờ việc, từ chối, xin lỗi, thông báo).
2. **Chốt văn thể đích** theo loại văn bản (`style-guide-principles.md` § 0 mục 7 và mục của ngôn ngữ đích: `style-guide-vi.md`, `style-guide-ja-en.md`) và cách xưng hô (`vietnamese-register-address.md` § 1 khi đích là tiếng Việt).
3. **Thuật ngữ**: glossary dự án trước; sau đó từ quen dùng trong ngành ở ngôn ngữ đích; tiếng Việt theo `vietnamese-register-terms.md` § 3 (giữ deploy, commit, production…). Một thuật ngữ nguồn, một từ đích suốt bản dịch.
4. **Không dịch**: code, lệnh, định danh, đường dẫn, URL, tên biến, khóa cấu hình, mã lỗi, tên sản phẩm. Nhãn giao diện chưa được bản địa hóa: giữ nhãn gốc, thêm nghĩa trong ngoặc lần đầu ("「保存」(Lưu)").
5. **Dịch cả file**: giữ nguyên cấu trúc (tiêu đề, bảng, danh sách, khối code, liên kết); dịch văn bản thay thế của hình và chú thích bảng; không thêm, bớt mục.

## 2. Giữ đúng mức chắc chắn và trạng thái

Từ trạng thái không thay cho nhau được (bảng tiếng Nhật cùng ý ở `style-guide-ja-en.md` § 2):

| JA | VI | EN |
|---|---|---|
| 予定です | dự kiến | is scheduled / planned |
| 検討中です | đang cân nhắc | under consideration |
| 確認中です | đang xác nhận | being confirmed |
| 〜の可能性があります | có thể (chưa xác nhận) | may / possibly (not confirmed) |
| 〜見込みです | dự kiến / ước tính | expected to |
| 対応済みです | đã xử lý xong | done / handled |
| 対応中です | đang xử lý | in progress |
| 〜と思われます | có vẻ / dường như | appears to / seems |

Không nâng "có thể" thành "đã"; không hạ yêu cầu bắt buộc (必須, must, "phải") thành lời khuyên; không biến lời nhờ thành mệnh lệnh hay ngược lại.

## 3. Lịch sự và xưng hô giữa ba ngôn ngữ

| Tình huống | JA | VI | EN |
|---|---|---|---|
| Cấp dưới gửi cấp trên / đối tác | です・ます + 謙譲語 (ご報告します, 対応いたします), 尊敬語 cho hành động của người nhận (ご確認ください) | Biết người gửi ít tuổi hơn: em – anh/chị ("Em xin báo cáo…"); chưa biết: tôi / chúng tôi – anh/chị, ghi chú cần xác nhận xưng hô | Lịch sự, trực tiếp: "Could you please confirm…", không khúm núm |
| Công ty với công ty | 弊社; 貴社 (văn viết) / 御社 (lời nói) | chúng tôi / Quý công ty | we / your company |
| Ngang hàng, nội bộ | です・ます nhẹ, ít 敬語 | anh/chị/em theo tuổi, hoặc tên | Thân thiện, ngắn |
| Tài liệu (thiết kế, đặc tả) | である調, không kính ngữ | không xưng hô, câu không chủ ngữ | Không "you", câu mệnh lệnh cho bước làm |

- **Câu đệm lịch sự (クッション言葉)** như 恐れ入りますが, お手数ですが, 差し支えなければ: dịch theo chức năng — VI "Phiền anh/chị…", "Nếu được, …"; EN "If possible, …", "Sorry to trouble you, but…" — hoặc bỏ khi tiếng đích đã đủ lịch sự nhờ cách xưng hô. Ngược lại, dịch sang JA thì thêm khi văn cảnh cần, dù nguồn VI / EN không có.
- **よろしくお願いします và các câu kết**: dịch theo việc câu đó làm trong thư — nhờ việc: "Nhờ anh/chị hỗ trợ ạ" / "Thank you for your help"; kết thư thông thường: "Trân trọng." / "Best regards,"; mở đầu quan hệ: "Rất mong được hợp tác". Không dịch thành "Xin hãy đối xử tốt với tôi".
- **お世話になっております** đầu thư: VI thường bỏ hoặc "Cảm ơn anh/chị đã hỗ trợ"; EN bỏ hoặc "Thank you for your continued support" (thư trang trọng).
- **Không hạ dạng khiêm nhường** khi rút gọn thư tiếng Nhật gửi cấp trên hoặc đối tác.
