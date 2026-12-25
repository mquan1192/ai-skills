Tiếng Việt · [English](edit-scripts.en.md)

# 🧪 q-write: ba lệnh kiểm của skill `edit`

Trang chi tiết của [README skill `edit`](../skills/edit/README.md). Bản 4.1.0.

Ba lệnh `q write lint-text`, `q write pptx-check` và `q write fact-check` kiểm bằng máy; kết quả chỉ là gợi ý cho người soát.

- **`q write lint-text`**, các quy tắc: `NFC001` (lỗi, văn bản không ở dạng Unicode NFC), `TONE001` (tiếng Việt, trộn kiểu
  bỏ dấu "hòa" / "hoà"), `PRON001` (trộn "Quý khách" với "bạn"), `DASH001` (gạch ngang dài làm dấu nối trong văn xuôi),
  `AIW001` (cụm hay gặp trong văn AI, danh sách riêng cho vi / en / ja), `BOLD001` (từ 3 mục liền nhau mở bằng nhãn in
  đậm có dấu hai chấm), `LEN001` (tiếng Anh với `--plain`: câu quá 25 từ, bước làm quá 20 từ, theo ASD-STE100). Với `--steps` (tài liệu hướng dẫn từng bước, mức cảnh báo): `STEP001` (một bước đánh số có hai
  hành động), `STEP002` (tiếng Việt, tiếng Anh: điều kiện đứng sau hành động), `STEP003` (chữ liên kết không nói nơi đến
  như "bấm vào đây", "xem ở trên"), `STEP004` (chỉ đường chỉ đúng trên màn hình như "nút bên phải"); mọi mục đánh số được
  coi là bước, nên danh sách quy tắc đánh số cũng có thể bị báo. Với `--lang ja` có thêm bốn cảnh báo: `JAW001` (trộn chữ toàn khổ
  và nửa khổ), `JAW002` (trộn 、。 với ，．, ngoặc lệch, ký tự không hiện), `JAK001` (kính ngữ dùng sai hay gặp: 二重敬語, さ入れ, ら抜き),
  `JAS001` (trộn です・ます với である). Bỏ qua
  khối code, code nội dòng, chú thích HTML. Chỉ sửa file khi có `--fix-nfc` (giữ BOM và kiểu xuống dòng).
  Mã thoát: 0 không lỗi, 1 có lỗi (hoặc có cảnh báo khi `--strict`), 2 lỗi dùng lệnh.
- **`q write pptx-check`** so bản dịch `.pptx` với bản gốc. Mức ERROR: số slide khác, chữ ngôn ngữ nguồn còn sót
  (`LEFTOVER`, cả notes), run tiếng Nhật thiếu font Đông Á (`FONT`) hoặc sai `lang` (`LANG`), notes bị mất (`NOTES`).
  Mức CHECK (người phải xem): đoạn giống hệt nguồn (`SAME`), dấu cách giữa chữ Nhật và chữ Latin / số (`SPACE`), tập số
  của từng đoạn khác nguồn (`NUMBERS`), đoạn không ghép cặp được (`STRUCTURE`), metadata (`METADATA`), comment
  (`COMMENTS`). Luôn in `OVERFLOW: not checked`: chữ tràn khung không kiểm được qua XML. Mã thoát: 0 không có ERROR,
  1 có phát hiện, 2 lỗi dùng lệnh hoặc không đọc được file.
- **`q write fact-check`** so file nguồn với bản sửa / dịch / tóm tắt. Đọc số (theo dấu phân cách của từng ngôn ngữ:
  vi `1.234,5`, en / ja `1,234.5`; từ chỉ cỡ như triệu / million / 万, cả số ghép `1億2000万`, `1 tỷ 200 triệu`), ngày (cả 令和8年), giờ (cả `10 giờ 30`, `2 p.m.`) và mã. Mức MISSING (có ở nguồn, thiếu ở
  bản ra): lỗi ở `--mode keep`, chỉ là gợi ý ở `--mode summary`. Mức ADDED (có ở bản ra, không có ở nguồn): luôn là lỗi.
  Số nguyên 0 đến 10 chỉ là gợi ý; `--strict` làm gợi ý cũng thất bại. Dòng `CHECK unit`: số giữ nguyên mà đơn vị
  đổi (tiền tệ, GB / MB, ngày làm việc / ngày lịch); mã thoát vẫn 0. Không đọc số viết bằng chữ (三百), số La Mã, `5tr`, 正午,
  令和8/12/20, `100〜200万円`; năm tài chính `FY2026` không khớp `2026年度`. Lệnh so tập số, không so vị trí: hai số đổi chỗ
  cho nhau vẫn đạt. Mã thoát: 0 đạt, 1 có phát hiện, 2 lỗi dùng lệnh. Chỉ nhận file văn bản; `.docx`, `.pptx`, `.pdf` bị từ
  chối kèm gợi ý cách xử lý.
- **Đầu ra của `q write lint-text`, `q write pptx-check`, `q write fact-check`.** Dòng tóm tắt in trước, rồi tối đa `--limit` dòng
  (mặc định 40; `q write fact-check` 30; 0 là tất cả), rồi một dòng ghi đúng lệnh để lấy phần còn lại (`--full FILE`: ghi báo
  cáo JSON đầy đủ vào file mới; file đã có thì bị từ chối). Không bao giờ in quá 30.000 ký tự, `--json` cũng bị cắt
  (`q write pptx-check` thêm khóa `truncated` và `next`; `q write lint-text` giữ dạng `{file: [...]}` và ghi một dòng chú thích
  ra stderr).
- **Cách chạy.** Lệnh `q` đi cùng gói `q-core`, trên Windows và Linux gõ như nhau. File văn bản đọc được: UTF-8, UTF-16 có BOM,
  Shift_JIS, EUC-JP, ISO-2022-JP; `q write lint-text --fix-nfc` chỉ ghi file UTF-8.

  ```
  q write lint-text <file> [<file> ...] --lang vi|ja|en [--plain] [--max-words 25] [--max-words-proc 20] [--steps] [--json] [--strict] [--fix-nfc]
  q write fact-check <nguồn> <bản ra> [--from auto|vi|ja|en] [--to auto|vi|ja|en] [--mode keep|summary] [--strict] [--ignore REGEX] [--limit 30] [--json] [--full FILE] [--ui en|vi]
  q write pptx-check <bản gốc.pptx> <bản dịch.pptx> --from vi|ja|en --to vi|ja|en [--ea-font <font>] [--lang-tag <thẻ>] [--jp-space consistent|none|space] [--strict] [--json]
  ```

  | Tùy chọn | Lệnh | Tác dụng |
  |---|---|---|
  | `--lang` (bắt buộc) | `q write lint-text` | Ngôn ngữ của văn bản |
  | `--plain` | `q write lint-text` | Thêm kiểm độ dài câu `LEN001` (tiếng Anh) |
  | `--max-words`, `--max-words-proc` | `q write lint-text` | Số từ tối đa mỗi câu mô tả / mỗi bước đánh số khi có `--plain` (mặc định 25 / 20) |
  | `--steps` | `q write lint-text` | Thêm luật `STEP001`–`STEP004` cho tài liệu hướng dẫn từng bước (mức cảnh báo) |
  | `--fix-nfc` | `q write lint-text` | Ghi lại file ở dạng NFC (chỉ sửa `NFC001`) |
  | `--from`, `--to` (bắt buộc) | `q write pptx-check` | Ngôn ngữ của bản gốc / bản dịch |
  | `--from`, `--to` (mặc định `auto`) | `q write fact-check` | Ngôn ngữ của nguồn / bản ra; `auto` tự nhận, quyết định cách đọc dấu phân cách số |
  | `--mode` | `q write fact-check` | `keep` (mặc định): mọi số phải còn nguyên; `summary`: được bỏ bớt, không được thêm |
  | `--ignore` | `q write fact-check` | Bỏ qua mục có chữ khớp biểu thức chính quy; dùng được nhiều lần |
  | `--ui` | `q write fact-check` | Ngôn ngữ thông báo: `en` (mặc định) hoặc `vi` |
  | `--limit` | cả ba | Số dòng mục tối đa được in (`q write lint-text`, `q write pptx-check` mặc định 40; `q write fact-check` 30; 0 là tất cả, vẫn bị chặn ở 30.000 ký tự) |
  | `--full` | cả ba | Ghi báo cáo JSON đầy đủ vào file mới (file đã có thì bị từ chối) |
  | `--ea-font` | `q write pptx-check` | Font Đông Á bắt buộc cho run tiếng Nhật; khác font này thì báo `FONT` |
  | `--lang-tag` | `q write pptx-check` | Tiền tố thẻ ngôn ngữ bắt buộc của run (mặc định `ja-JP` / `vi-VN` / `en-`) |
  | `--jp-space` | `q write pptx-check` | Dấu cách giữa chữ Nhật và chữ Latin / số: `consistent` (mặc định, báo kiểu ít dùng hơn), `none`, `space` |
  | `--strict` | cả ba | Cảnh báo (`q write lint-text`), mục CHECK (`q write pptx-check`) hoặc gợi ý (`q write fact-check`) cũng làm mã thoát 1 |
  | `--json` | cả ba | Xuất kết quả dạng JSON |
