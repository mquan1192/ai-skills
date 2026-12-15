# Dịch Nhật – Việt – Anh (chủ ngữ, số, đầu ra, tự soát)

Phần của translation.md (tách thành 2 file: translation-tone.md, translation-check.md); từ 3.0.0 thuộc skill `translate`, trước đó nằm trong skill `edit`.

Đọc khi người dùng nhờ dịch một câu, một thư, một file (skill `translate`). Dịch ý định, sắc thái và mức lịch sự của nguồn, không dịch từng chữ. Sau khi dịch, soát theo ngôn ngữ đích như một văn bản viết mới.

File `style-guide-*.md`, `ng-vocab-*.md`, `ai-tells-*.md`, `vietnamese-register-*.md`, `plain-language-*.md` nhắc dưới đây nằm trong `references/` của skill `edit` (cùng gói); script `fact_check.py`, `pptx_check.py` nằm trong `scripts/` của skill `edit`.

## 4. Chủ ngữ bị lược và câu mơ hồ

- Tiếng Nhật hay lược chủ ngữ. Dịch sang VI / EN: thêm chủ ngữ khi ngữ cảnh cho thấy rõ ai làm; không rõ thì dùng câu không chủ ngữ (VI) hoặc bị động / "we" theo quy ước (EN), và ghi chú cần xác nhận nếu chủ thể ảnh hưởng tới trách nhiệm.
- Từ nhiều nghĩa (「検討します」 có thể là cân nhắc thật hoặc từ chối khéo; 「難しいです」 hay được dùng để từ chối khéo): dịch theo ngữ cảnh; ngữ cảnh không đủ thì dịch sát nghĩa đen ("khó") và ghi chú ngắn cách hiểu thứ hai. Không tự đổi thành "không làm được".
- Không tự "làm rõ" bằng cách thêm thông tin nguồn không có.

## 5. Số, ngày, tên, đơn vị

| Mục | JA | VI | EN |
|---|---|---|---|
| Số thập phân, hàng nghìn | 1,234.5 | 1.234,5 | 1,234.5 |
| Ngày | 2026/11/26, 2026年11月26日 | 26/11/2026 | theo quy ước của dự án (ISO 2026-11-26 an toàn nhất) |
| Đơn vị lớn | 1万 = 10.000; 1億 = 100 triệu; 10億 = 1 tỷ; 1兆 = 1.000 tỷ | triệu, tỷ | million, billion, trillion |
| Tiền | 円 | yên (JPY) | JPY |

- Dấu phân cách chỉ đổi ở số trong câu văn; phiên bản, mã, ID, code, dữ liệu máy đọc, bảng số liệu xuất từ hệ thống giữ nguyên ("v1.2.0", "1,234" trong CSV).
- Đổi 万 / 億 sang hàng nghìn / triệu là chỗ hay sai nhất: tính lại từng con số và đối chiếu với nguồn ("3.5億円" = 350 triệu yên = 350 million yen).
- Tên người Nhật: giữ thứ tự họ – tên và hậu tố theo văn cảnh (Tanaka-san → "anh / chị Tanaka" trong thư VI; "Mr./Ms. Tanaka" trong thư EN khi biết giới tính, không thì "Tanaka-san" hoặc họ tên đầy đủ). Tên người Việt trong văn bản JA / EN: giữ chữ Latin có dấu như nguồn trừ khi hệ thống không nhận dấu.
- Ngày tương đối ("thứ Sáu tới", 来週) giữ như nguồn; không đổi sang ngày lịch trừ khi được yêu cầu.
- Mốc và ngưỡng: 以上 = từ … trở lên (≥), 以下 = từ … trở xuống (≤), 未満 = dưới (<), 超 = trên (>); まで = đến (hết) mốc, までに = hạn chót trước hoặc đúng mốc. Không gộp ≥ với >.
- 年度 là năm tài chính (thường 4 – 3 năm sau ở Nhật): "2026年度" → "năm tài chính 2026" / "FY2026", không phải "năm 2026".
- Tên người viết bằng kanji chưa rõ cách đọc: giữ kanji, không đoán romaji; ghi chú cần xác nhận cách đọc.

## 6. Đầu ra

- Mặc định chỉ đưa bản dịch. Có điểm mơ hồ quan trọng: một ghi chú ngắn ở cuối ("Cần xác nhận: 「検討します」 ở câu 3 là cân nhắc thật hay từ chối khéo").
- Khi người dùng muốn đối chiếu: bảng hai cột nguồn – bản dịch, mỗi dòng một câu hoặc một đoạn.
- Văn bản sẽ đem dịch máy hoặc gửi người đọc không phải bản ngữ: viết lại nguồn theo `plain-language-general.md`, `plain-language-languages.md` (Strict) trước khi dịch, nếu người dùng đồng ý sửa nguồn.

## 7. Tự soát bản dịch

1. **Nghĩa** — đọc lại từng câu quan trọng theo chiều ngược (dịch nhẩm về ngôn ngữ nguồn): ý, chủ thể, mức chắc chắn có giữ không?
2. **Số và tên** — mọi số, đơn vị, ngày, tên, mã khớp nguồn; 万 / 億 đã tính lại.
3. **Lịch sự** — văn thể và xưng hô đúng quan hệ; một văn thể suốt bản dịch.
4. **Thuật ngữ** — theo glossary, một từ một khái niệm; không từ dịch máy (`vietnamese-register-terms.md` § 3).
5. **Tự nhiên** — đọc như văn viết thẳng bằng ngôn ngữ đích: soát theo `ng-vocab-<lang>.md` và `ai-tells-a-b.md`, `ai-tells-c-f.md` của ngôn ngữ đích; đích tiếng Nhật thêm phần "Mạch văn tiếng Nhật" của `style-guide-ja-en.md` § 2; chỉ sửa câu chữ, không đổi nghĩa.
6. **Định dạng** — cấu trúc, code, liên kết, bảng giữ nguyên; tiếng Việt ở dạng NFC.
7. **Máy** — với file có file nguồn, chạy `fact_check.py` của skill `edit` (mã thoát 0) và `scripts/translate_check.py` của skill `translate` (mã thoát 0; xem từng dòng CHECK).

## 8. Soát file PowerPoint đã dịch

Sau khi dịch một file `.pptx`, chạy script của skill `edit` so bản dịch với file nguồn (chỉ đọc, không sửa file):

```
python3 "${CLAUDE_PLUGIN_ROOT}/skills/edit/scripts/pptx_check.py" <nguồn.pptx> <bản dịch.pptx> --from vi --to ja
```

Windows: `py -3` thay cho `python3`. Tùy chọn: `--ea-font "<font>"` (font Đông Á bắt buộc), `--jp-space none|space` (quy ước dấu cách giữa chữ Nhật và chữ Latin / số; mặc định chỉ báo khi dùng lẫn hai kiểu), `--strict` (mục CHECK cũng tính là lỗi), `--json`.

| Mã | Mức | Kiểm |
|---|---|---|
| LEFTOVER | ERROR | chữ ngôn ngữ nguồn còn sót (cả notes) |
| FONT, LANG | ERROR khi đích là tiếng Nhật | run có kana / kanji thiếu font Đông Á (`a:ea`) hoặc `lang` |
| NOTES | ERROR | nguồn có notes, bản dịch không có |
| NUMBERS | CHECK | tập số của từng đoạn khác nguồn (số viết bằng chữ cũng hiện ở đây) |
| SPACE, SAME, STRUCTURE, METADATA, COMMENTS | CHECK | dấu cách Nhật – Latin, đoạn giống hệt nguồn, đoạn không ghép được, tiêu đề / tác giả trong metadata, comment |

Script chỉ đọc font và `lang` ghi trên từng run, không tính phần kế thừa từ layout / master. Chữ tràn khung hay chồng nhau thì không kiểm được qua XML: script luôn in dòng `OVERFLOW: not checked`, nên vẫn phải mở file hoặc xuất ảnh từng slide để xem. Mỗi mục CHECK cần người xem lại; báo kết quả theo § 6.
