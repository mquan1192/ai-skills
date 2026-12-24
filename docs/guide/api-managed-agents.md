Tiếng Việt · [English](api-managed-agents.en.md)

# Chạy một việc qua API Managed Agents (trả phí)

Một trang của [README](../../README.md) Q Kit. Mới ở 4.0.0. Bản model đọc (tiếng Anh): `plugins/q-flow/skills/tasks/references/api-managed-agents.md`.

> ⚠️ **Mỗi lần chạy tốn tiền.** API tính phí theo token và theo giờ phiên, ngoài gói Claude bạn đang dùng. Bản 4.1.0 chưa chạy thật lần nào: coi lần chạy đầu là lần thử, và thử trước trên dự án mẫu `tools/sample-project/`. Việc làm trong Claude Code không cần trang này.

## Dùng khi nào

Lệnh `q flow ma-run` gửi **một** việc của giao thức `tasks` (`.workflow/tasks/<ID>/`) tới **một** phiên Claude Managed Agents (API beta). Mỗi việc một phiên; 4.1.0 không dùng điều phối nhiều agent. Dùng khi người duyệt đồng ý trả phí cho việc đó.

Lệnh: `q flow ma-run <lệnh> <ID>`. File kết quả nằm trong `<paths.process_log>/agents/`.

## Các bước

| Bước | Lệnh | Gọi mạng | Kết quả |
|---|---|---|---|
| 1. Lập kế hoạch | `q flow ma-run plan <ID>` | Không | Đọc `TASK.json`, chọn tầng model, kiểm SHA-256 của đầu vào, in model, effort và lý do chọn tầng; ghi `<ID>.plan.json`. Cùng file vào cho cùng kế hoạch |
| 2. Ước lượng chi phí | `q flow ma-run estimate <ID> [--hours H] [--turns N] [--output-per-turn T]` | Không | Bảng chi phí: số phiên, giờ phiên, token theo model, USD; ghi `<ID>.estimate.json` kèm SHA-256 của kế hoạch |
| 3. Xin duyệt | Gửi bảng chi phí cho người duyệt | Không | Chưa duyệt thì dừng ở đây |
| 4. Đặt khóa | Người duyệt tự làm (dưới bảng) | Không | |
| 5. Chạy | `q flow ma-run run <ID> --approved-usd <số tiền đã duyệt>` | Có | Phiên chạy tới khi xong, chạm hạn mức chi hoặc hết giờ |

Ước lượng là mức trần: mỗi lượt được tính như đọc lại toàn bộ ngữ cảnh, không trừ giảm giá cache. Mặc định 20 lượt, 2.000 token ra mỗi lượt. Ví dụ: việc mẫu `SAMPLE-1` (Opus 5.6, 1 giờ) ước lượng 3,07 USD. Bảng giá nằm ở `.workflow/prices.json` (phí phiên 0,08 USD mỗi giờ; giảm giá batch không áp dụng).

**Đặt khóa (bước 4), chỉ người duyệt làm:**

- Đặt khóa API vào biến môi trường có tên ghi ở `api.key_env` (mặc định `ANTHROPIC_API_KEY`; tên phải bắt đầu bằng `ANTHROPIC_` hoặc `CLAUDE_`), trong terminal của chính mình.
- Đặt `api.enabled` thành `true` trong `.workflow/workflow.config.json`.
- Không dán khóa vào chat, vào file hay vào cấu hình. `q` chỉ kiểm biến có hay không; không in, không ghi giá trị.

## Khi `run` từ chối

`run` thoát mã 1 và nêu mọi điểm thiếu trong một dòng, không gọi mạng:

- `api.enabled` không phải `true`;
- chưa đặt biến khóa;
- thiếu `--approved-usd`, số duyệt thấp hơn ước lượng, hoặc file đã đổi sau lần ước lượng (SHA-256 của kế hoạch khác);
- lần chạy vượt `api.max_sessions` hoặc `api.max_session_hours` (mặc định 1 phiên, 1 giờ).

## Chốt chặn chi phí

- Phiên được tạo với hạn mức chi bằng số tiền đã duyệt (giá niêm yết). Chạm hạn mức thì nền tảng dừng việc mới.
- Hết `api.max_session_hours` thì `ma-run` gửi lệnh ngắt.
- Lệnh gọi công cụ chạy nền bị tắt trong mẫu agent.
- Mọi dòng in ra và mọi file ghi ra đều qua bộ che: giá trị khóa và chuỗi có dạng khóa thành `[MASKED]`.

## Kết quả

- `<ID>.run.json`: mã environment, agent và phiên; trạng thái, lý do dừng, lượng dùng, các tin nhắn của agent.
- File của dự án không được gắn vào phiên. Agent trả nội dung file trong tin nhắn cuối, mỗi file dưới một dòng `=== FILE <đường dẫn>`. Người giữ việc kiểm, ghi file trong `write_set`, rồi chạy `task done`.
- Mã thoát 3: phiên cần người xử lý (lệnh gọi công cụ chờ duyệt, chạm hạn mức chi, hoặc hết giờ). Mở phiên trong Console để xử lý.
- `ma-run` không xóa gì. Khi không cần nữa, người duyệt lưu trữ hoặc xóa tài nguyên trong Console.

## Mẫu của dự án và điều chưa kiểm

Bộ cài chép mẫu agent vào `.workflow/agents/agent.json` và bảng giá vào `.workflow/prices.json`. Sửa bản của dự án (`tier`, `effort`, `system`, công cụ; giá), không sửa bản trong plugin. `--agent` và `--prices` trỏ tới file khác.

Chưa kiểm:

- Chưa chạy thật lần nào; mọi test dùng đường truyền giả, không gọi mạng.
- Trước lần chạy đầu, đối chiếu các endpoint và phiên bản beta có sẵn trong `q` (kiểm lần cuối ngày 2026-12-18) cùng bảng giá với tài liệu hiện hành: API đang là bản beta.
