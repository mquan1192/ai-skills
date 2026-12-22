# Dịch Nhật – Việt – Anh (chủ ngữ, số, đầu ra, tự soát)

Đọc cùng `translation-tone.md` (§ 1–3) khi dịch một câu, một thư, một file. File `style-guide-*.md`, `ng-vocab-*.md`, `ai-tells-*.md`, `vietnamese-register-*.md`, `plain-language-*.md` nhắc dưới đây nằm trong `references/`, script `fact_check.py`, `pptx_check.py` trong `scripts/` của skill `edit`.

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
- 以前, 以後 đi với một ngày thì gồm cả ngày đó (5月1日以前 = đến hết 1/5); 前, 後 đứng riêng thì không (5月1日前 = trước 1/5).
- 100名弱 = gần 100 (dưới 100 một chút), 100名強 = hơn 100 một chút; không bỏ 弱, 強. 上旬, 中旬, 下旬 = đầu (1–10), giữa (11–20), cuối tháng (21–hết), không tự đặt ngày.
- 5年ぶり, 5周年 = tròn 5 năm; 5年目 = năm thứ 5.
- 営業日 = ngày làm việc; 当日, 翌日, 翌営業日 là ba nghĩa khác nhau. Ngày nghỉ lễ ở Nhật và Việt Nam khác nhau: hạn tính theo 営業日 mà nguồn không nói theo lịch nước nào thì ghi vào phần cần xác nhận.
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
7. **Máy**: với file có file nguồn, chạy `scripts/translate_check.py` (mã thoát 0; xem từng dòng CHECK) và `fact_check.py` của skill `edit` (mã thoát 0, hoặc mỗi dòng MISSING / ADDED còn lại đã được giải thích).
   - Script so số chưa đọc được: số ghép (1億2000万), 兆, `10 giờ`, a.m. / p.m., niên hiệu Nhật (令和N年 = 2018 + N; 平成N年 = 1988 + N). Tính giá trị hai bên rồi ghi vào báo cáo `bằng nhau: 1億2000万 = 120 million`. Không sửa bản dịch đúng để chiều script.
   - Mã 0 chưa chứng minh số đúng chỗ, vì script chỉ so hai tập số. Xem bằng mắt: mỗi số vẫn đi với đúng đối tượng của nó, đúng đơn vị, đúng loại tiền, đúng mốc (以上 khác 超).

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
