# Hướng dẫn văn phong — ngôn ngữ, số liệu và lỗi hay gặp (nguyên tắc chung)

Phần của style-guide.md (tách thành 4 file: style-guide-principles.md, style-guide-vi.md, style-guide-ja-en.md, style-guide-general.md).

Chi tiết cho các nguyên tắc chính của `SKILL.md`. Glossary và quy tắc riêng của dự án (khóa `project_rules`, `glossary` trong `.writing-style/style.config.json`) được ưu tiên hơn file này.

## 0. Nguyên tắc chung (mọi ngôn ngữ)

Áp dụng cho văn bản VI / JA / EN và mọi ngôn ngữ khác, khi viết, sửa và sau khi dịch. Mục của từng ngôn ngữ (`style-guide-vi.md` § 1, `style-guide-ja-en.md` § 2–3) ghi cách áp dụng riêng. Mọi chỗ "thay bằng con số / điều kiện / chủ thể / cơ chế" trong file này và các file `ng-vocab-*` chỉ dùng điều nguồn có; nguồn không có thì giữ cách nói chung và ghi chú "cần xác nhận", không bịa.

1. **Lập luận chặt — đứng đầu khi các quy tắc xung đột.** Giữ mức không chắc chắn có thật: không đoán, không khẳng định khi chưa có căn cứ. Không đánh đồng hai thứ khác nhau. Không quy nhiều nguyên nhân về một. Khi nói A dẫn tới B, nói cơ chế: vì sao A dẫn tới B.
2. **Chủ thể rõ.** Viết thể chủ động khi nguồn cho biết ai làm; người hoặc thành phần thực hiện làm chủ ngữ ("mô-đun nhập liệu ghi log lỗi", không viết "log lỗi được ghi"). Nguồn không nói ai làm thì giữ bị động, không đoán. Trong tài liệu (thiết kế, đặc tả, báo cáo) không gọi người đọc là "bạn", "you", "あなた"; dùng tên vai trò (người dùng, người vận hành, lập trình viên). Hướng dẫn người dùng cuối, README, chữ trên giao diện theo quy ước của sản phẩm (tiếng Việt: `vietnamese-register-address.md` § 1). Không dùng từ mơ hồ "AI", "công cụ", "hệ thống" khi đã có tên cụ thể (tên sản phẩm, mô-đun, lớp, màn hình).
3. **Một thuật ngữ, một từ** suốt tài liệu (`style-guide-general.md` § 4, W-2). Glossary dự án quyết trước, sau đó là từ quen dùng trong ngành.
4. **Một đoạn, một chủ đề.** Câu đầu đoạn nói đoạn đó bàn về gì; mạch lập luận đi một chiều; kết luận nói một lần.
5. **Không cường điệu.** Không câu hỏi tu từ, không dẫn dắt vòng vo, không câu "chốt" kịch tính, không từ gây hoảng khi nói về rủi ro. In đậm chỉ cho kết luận và chỗ dễ hiểu sai.
6. **Không lặp.** Không nói lại cùng một ý bằng chữ khác; không tóm tắt ngay sau đoạn vừa mô tả; không viết câu chỉ để nối khi câu đó không thêm thông tin.
7. **Văn thể theo loại tài liệu.** Thiết kế, đặc tả (spec), slide viết khác báo cáo, mail, chat. Cách áp dụng cho từng ngôn ngữ ghi ở `style-guide-vi.md` § 1 (VI), `style-guide-ja-en.md` § 2 (JA), § 3 (EN).
8. **Sửa hoặc dịch file có sẵn: giữ quy ước của file đó** — văn thể, khoảng trắng, cách viết số, tên và ký hiệu. Quy tắc dành cho tài liệu mới (văn thể theo loại tài liệu ở mục 7, khoảng trắng tiếng Nhật ở `style-guide-ja-en.md` § 2) không áp ngược vào file có sẵn; chỉ đổi khi người dùng yêu cầu.
9. **Từ và cụm rỗng.** Soát theo `references/ng-vocab-<lang>.md` của ngôn ngữ đang viết (`ng-vocab-vi.md`, `ng-vocab-ja.md`, `ng-vocab-en.md`). Chỉ bỏ hoặc thay khi từ không mang thông tin; glossary dự án thắng danh sách này; từ nêu yêu cầu bắt buộc ("phải", "必ず", "must") giữ nguyên. Ngôn ngữ chưa có file riêng: áp các mục 1–8.
10. **Dấu vết AI.** Không dàn dựng, không nhịp theo luật, không thổi phồng, không trình bày trang trí, không lời chatbot: `references/ai-tells-a-b.md`, `ai-tells-c-f.md`, `ai-tells-exceptions.md` (áp cho mọi ngôn ngữ; ví dụ có VI / JA / EN).
