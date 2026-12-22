# Nhãn bước của thẻ (ROLES)

Bảng này dùng cho chế độ multi (`mode: multi`). LEAD, DOCS, BUILD, REVIEW, OPS là **nhãn bước của thẻ**, không phải vai cố định của phiên: phiên nào làm bước nào thì ghi nhãn đó bằng `--as`. Một phiên có thể làm nhiều bước, trừ một điều: phiên đã viết thay đổi không tự review nó. Phiên nhận việc qua `q flow task` (skill `/q-flow:tasks`), không qua bảng này. Sửa cột "Chỉ được ghi" cho đúng dự án.

Chế độ solo (`mode: solo`) chỉ có nhãn `SOLO`: một phiên làm mọi bước của thẻ; phần review do một sub-agent độc lập, chỉ đọc, thực hiện và được ghi bằng `--agent "subagent:<mô hình>"`. Bảng dưới đây không áp dụng cho chế độ solo.

| Nhãn (`--as`) | Việc của bước | Chỉ được ghi | Gợi ý mô hình |
|---|---|---|---|
| LEAD | Viết thẻ (card), gửi vé (ticket), là cổng phát hành duy nhất; câu duyệt phát hành / đường dẫn được bảo vệ chỉ gõ trong phiên này; chạy sprint hằng tuần nếu dự án dùng | `lead/`, `docs/process/STATUS.md`, `docs/process/PROGRESS.md` (do lệnh tạo), `docs/cards/<thẻ>/` (CARD.md và các vé của thẻ) | mô hình mạnh |
| DOCS | Viết tài liệu quy trình, đặc tả, mẫu; cài các tệp đã phát hành vào đường dẫn dùng chung / được bảo vệ | `AGENTS.md`, `CLAUDE.md`, `.claude/`, `docs/process/` (trừ `STATUS.md`, `PROGRESS.md`, `roles/`), `docs/cards/README.md`, `docs/cards/_TEMPLATE/` | mô hình mạnh; thiết kế khó → mô hình mạnh nhất |
| BUILD | Làm đúng một thẻ; có thể giao từng phần (`PART-NN`) cho phiên phụ | vùng ghi của thẻ; phiên phụ chỉ ghi vùng con riêng, ví dụ `out/_m/<phần>/` | việc quan trọng → mô hình mạnh; việc rõ ràng, lặp lại → mô hình nhỏ hơn |
| REVIEW | Đọc đúng một bản đóng băng (manifest), không sửa gì. Mức `LIGHT`: chạy lệnh kiểm có sẵn trên bản cuối, soát tài liệu nội bộ | `<task>/qa/`, báo cáo review của thẻ | việc quan trọng → mô hình mạnh nhất; mức `LIGHT` → mô hình vừa |
| OPS | Chỉ chạy các bước vận hành đã có (kiểm tra cài đặt, dọn rác, chạy gate) | ghi chú chạy trong `<task>/qa/ops/` | mô hình nhỏ |

## Quy tắc chung

- Phiên điều khiển chung (nếu có) nằm ngoài luồng thẻ.
- Việc liên lạc với người duyệt (nhận câu trả lời, `OK / NG CONFIRM-…`, ghi `lead/INBOX.md`) do phiên LEAD làm, hoặc một phiên thư ký (SECRETARY) do LEAD nhờ. Phiên thư ký chuyển nguyên văn cho LEAD và không chạy lệnh card.
- Phiên làm các bước khác không hỏi người duyệt. Báo cáo gửi LEAD kết thúc bằng dòng `Đã báo LEAD lúc <HH:MM>`. Phiên phụ báo cáo từng phần cho phiên đã giao phần đó.
- Dự án có dùng `roles/`: mỗi phiên nhận việc giữ danh sách riêng `roles/QUEUE_<NHÃN>.md` (chỉ phiên đó ghi) và ghi bài học vào `roles/NOTES_<NHÃN>.md`. Bộ nhớ của công cụ chỉ giữ con trỏ tới tệp này.
- **Phiên khác nhận thay một bước**: phiên cũ dừng hẳn; phiên mới giữ nguyên thư mục, thẻ và vé, rồi ghi thêm vào `log.md`: `<phiên> as <NHÃN> took over <thẻ> at <mã băm bản đóng băng>`.
- **Làm song song**: người làm thứ hai dùng vùng con riêng; chủ thẻ chép kết quả về. Hai người không bao giờ ghi cùng một tệp. Vùng con không chạm vào đường dẫn được bảo vệ.
- Ở chế độ multi, lệnh card (`q flow …`) nhận `--as` LEAD, DOCS, BUILD, REVIEW, OPS; `--as SOLO` bị từ chối. Nhãn chỉ được ghi lại, không chứng minh được phiên nào gọi lệnh.
- Tên mô hình chỉ là gợi ý, không phải quyền hạn.
- Công cụ AI ngoài danh sách được phép: không dùng (xem tệp chính sách `POLICY.md`).
