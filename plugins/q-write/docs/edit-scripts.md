Tiếng Việt · [English](edit-scripts.en.md)

# 🧪 q-write: ba script kiểm của skill `edit`

Trang chi tiết của [README skill `edit`](../skills/edit/README.md). Bản 3.1.0.

Ba script `lint_text.py`, `pptx_check.py` và `fact_check.py` kiểm bằng máy; kết quả chỉ là gợi ý cho người soát.

- **`lint_text.py`**, các quy tắc: `NFC001` (lỗi, văn bản không ở dạng Unicode NFC), `TONE001` (tiếng Việt, trộn kiểu
  bỏ dấu "hòa" / "hoà"), `PRON001` (trộn "Quý khách" với "bạn"), `DASH001` (gạch ngang dài làm dấu nối trong văn xuôi),
  `AIW001` (cụm hay gặp trong văn AI, danh sách riêng cho vi / en / ja), `BOLD001` (từ 3 mục liền nhau mở bằng nhãn in
  đậm có dấu hai chấm), `LEN001` (tiếng Anh với `--plain`: câu quá 25 từ, bước làm quá 20 từ, theo ASD-STE100). Với `--steps` (tài liệu hướng dẫn từng bước, mức cảnh báo): `STEP001` (một bước đánh số có hai
  hành động), `STEP002` (tiếng Việt, tiếng Anh: điều kiện đứng sau hành động), `STEP003` (chữ liên kết không nói nơi đến
  như "bấm vào đây", "xem ở trên"), `STEP004` (chỉ đường chỉ đúng trên màn hình như "nút bên phải"); mọi mục đánh số được
  coi là bước, nên danh sách quy tắc đánh số cũng có thể bị báo. Bỏ qua
  khối code, code nội dòng, chú thích HTML. Chỉ sửa file khi có `--fix-nfc` (giữ BOM và kiểu xuống dòng).
  Mã thoát: 0 không lỗi, 1 có lỗi (hoặc có cảnh báo khi `--strict`), 2 lỗi dùng lệnh.
- **`pptx_check.py`** so bản dịch `.pptx` với bản gốc. Mức ERROR: số slide khác, chữ ngôn ngữ nguồn còn sót
  (`LEFTOVER`, cả notes), run tiếng Nhật thiếu font Đông Á (`FONT`) hoặc sai `lang` (`LANG`), notes bị mất (`NOTES`).
  Mức CHECK (người phải xem): đoạn giống hệt nguồn (`SAME`), dấu cách giữa chữ Nhật và chữ Latin / số (`SPACE`), tập số
  của từng đoạn khác nguồn (`NUMBERS`), đoạn không ghép cặp được (`STRUCTURE`), metadata (`METADATA`), comment
  (`COMMENTS`). Luôn in `OVERFLOW: not checked`: chữ tràn khung không kiểm được qua XML. Mã thoát: 0 không có ERROR,
  1 có phát hiện, 2 lỗi dùng lệnh hoặc không đọc được file.
- **`fact_check.py`** so file nguồn với bản sửa / dịch / tóm tắt. Đọc số (theo dấu phân cách của từng ngôn ngữ:
  vi `1.234,5`, en / ja `1,234.5`; từ chỉ cỡ như triệu / million / 万), ngày, giờ và mã. Mức MISSING (có ở nguồn, thiếu ở
  bản ra): lỗi ở `--mode keep`, chỉ là gợi ý ở `--mode summary`. Mức ADDED (có ở bản ra, không có ở nguồn): luôn là lỗi.
  Số nguyên 0 đến 10 chỉ là gợi ý; `--strict` làm gợi ý cũng thất bại. Không đọc số viết bằng chữ, số La Mã, tổng kiểu
  `1億2000万`. Mã thoát: 0 đạt, 1 có phát hiện, 2 lỗi dùng lệnh. Chỉ nhận file văn bản; `.docx`, `.pptx`, `.pdf` bị từ
  chối kèm gợi ý cách xử lý.
- **Đầu ra của `lint_text.py`, `pptx_check.py`, `fact_check.py`.** Dòng tóm tắt in trước, rồi tối đa `--limit` dòng
  (mặc định 40; `fact_check.py` 30; 0 là tất cả), rồi một dòng ghi đúng lệnh để lấy phần còn lại (`--full FILE`: ghi báo
  cáo JSON đầy đủ vào file mới; file đã có thì bị từ chối). Không bao giờ in quá 30.000 ký tự, `--json` cũng bị cắt
  (`pptx_check.py` thêm khóa `truncated` và `next`; `lint_text.py` giữ dạng `{file: [...]}` và ghi một dòng chú thích
  ra stderr).
- **Cách chạy ba script.** Script nằm trong `scripts/` của skill: bản plugin `${CLAUDE_PLUGIN_ROOT}/skills/edit/scripts/`,
  cài bằng chép thư mục `.claude/skills/writing-style-check/scripts/`. Windows: `py -3` thay cho `python`.

  ```
  python -I -B lint_text.py <file> [<file> ...] --lang vi|ja|en [--plain] [--max-words 25] [--max-words-proc 20] [--steps] [--json] [--strict] [--fix-nfc]
  python -I -B fact_check.py <nguồn> <bản ra> [--from auto|vi|ja|en] [--to auto|vi|ja|en] [--mode keep|summary] [--strict] [--ignore REGEX] [--limit 30] [--json] [--full FILE] [--ui en|vi]
  python -I -B pptx_check.py <bản gốc.pptx> <bản dịch.pptx> --from vi|ja|en --to vi|ja|en [--ea-font <font>] [--lang-tag <thẻ>] [--jp-space consistent|none|space] [--strict] [--json]
  ```

  | Tùy chọn | Script | Tác dụng |
  |---|---|---|
  | `--lang` (bắt buộc) | `lint_text.py` | Ngôn ngữ của văn bản |
  | `--plain` | `lint_text.py` | Thêm kiểm độ dài câu `LEN001` (tiếng Anh) |
  | `--max-words`, `--max-words-proc` | `lint_text.py` | Số từ tối đa mỗi câu mô tả / mỗi bước đánh số khi có `--plain` (mặc định 25 / 20) |
  | `--steps` | `lint_text.py` | Thêm luật `STEP001`–`STEP004` cho tài liệu hướng dẫn từng bước (mức cảnh báo) |
  | `--fix-nfc` | `lint_text.py` | Ghi lại file ở dạng NFC (chỉ sửa `NFC001`) |
  | `--from`, `--to` (bắt buộc) | `pptx_check.py` | Ngôn ngữ của bản gốc / bản dịch |
  | `--from`, `--to` (mặc định `auto`) | `fact_check.py` | Ngôn ngữ của nguồn / bản ra; `auto` tự nhận, quyết định cách đọc dấu phân cách số |
  | `--mode` | `fact_check.py` | `keep` (mặc định): mọi số phải còn nguyên; `summary`: được bỏ bớt, không được thêm |
  | `--ignore` | `fact_check.py` | Bỏ qua mục có chữ khớp biểu thức chính quy; dùng được nhiều lần |
  | `--ui` | `fact_check.py` | Ngôn ngữ thông báo: `en` (mặc định) hoặc `vi` |
  | `--limit` | cả ba | Số dòng mục tối đa được in (`lint_text.py`, `pptx_check.py` mặc định 40; `fact_check.py` 30; 0 là tất cả, vẫn bị chặn ở 30.000 ký tự) |
  | `--full` | cả ba | Ghi báo cáo JSON đầy đủ vào file mới (file đã có thì bị từ chối) |
  | `--ea-font` | `pptx_check.py` | Font Đông Á bắt buộc cho run tiếng Nhật; khác font này thì báo `FONT` |
  | `--lang-tag` | `pptx_check.py` | Tiền tố thẻ ngôn ngữ bắt buộc của run (mặc định `ja-JP` / `vi-VN` / `en-`) |
  | `--jp-space` | `pptx_check.py` | Dấu cách giữa chữ Nhật và chữ Latin / số: `consistent` (mặc định, báo kiểu ít dùng hơn), `none`, `space` |
  | `--strict` | cả ba | Cảnh báo (`lint_text.py`), mục CHECK (`pptx_check.py`) hoặc gợi ý (`fact_check.py`) cũng làm mã thoát 1 |
  | `--json` | cả ba | Xuất kết quả dạng JSON |
