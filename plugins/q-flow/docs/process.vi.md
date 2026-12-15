# Sơ đồ quy trình

Mặc định (chế độ `solo`) chỉ có mục 1. Mục 2, 3 và 4 dành cho chế độ nhóm (`mode: team`).

## 1. Card ở chế độ solo (một phiên)

```mermaid
flowchart TD
    A["Tạo card<br/>(vùng làm, đường dẫn bảo vệ, tiêu chí)"] --> B["Baseline<br/>manifest --baseline --as SOLO"]
    B --> C["Làm tại chỗ<br/>trong vùng của card"]
    C --> D["Gate<br/>quét bí mật + test"]
    D -->|"FAIL"| C
    D -->|"PASS"| E["Đóng băng<br/>manifest + digest"]
    E --> F["Review độc lập<br/>sub-agent chỉ đọc"]
    F -->|"FAIL"| G["Một vòng sửa"]
    G --> D
    F -->|"PASS"| H{"Đổi đường dẫn<br/>bảo vệ?"}
    H -->|"Có"| I["Người duyệt gõ một dòng<br/>vào Decisions"]
    H -->|"Không"| J["release --if-safe --as SOLO"]
    I --> J
```

Điều kiện release: biên nhận gate PASS ở digest hiện tại; review PASS hoặc FIX-VERIFIED ở digest hiện tại; mọi đường
dẫn bảo vệ bị đổi đều có dòng duyệt. Thiếu một điều kiện thì `release` từ chối và không ghi gì. Nếu file đổi sau khi đóng
băng, review thành `OUTDATED` và phải đóng băng lại.

## 2. Card ở chế độ nhóm

```mermaid
sequenceDiagram
    participant L as LEAD
    participant B as BUILD
    participant R as REVIEW
    L->>B: vé SENT (pha BUILD)
    Note over B: accept, baseline,<br/>làm trong vùng
    Note over B: gate PASS
    B->>R: vé đóng băng (manifest + digest)
    R->>L: done PASS / FAIL (đúng digest)
    opt FAIL
        L->>B: một vòng sửa (pha FIX)
        B->>R: gate + đóng băng lại, FIX-VERIFIED
    end
    Note over L: release --if-safe --as LEAD
```

## 3. Sprint một tuần (chế độ nhóm)

| Ngày | Việc |
|---|---|
| Thứ Hai | Lập kế hoạch: tối đa 3 mục tiêu, danh sách việc |
| Thứ Hai đến thứ Sáu | Làm việc; báo cáo gom theo giờ (chỉ khi có điều mới); INBOX |
| Thứ Sáu | Báo cáo tuần (`SPRINT-YYYY-Www.md`) và retro (`RETRO-YYYY-Www.md`) |
| Sau retro | Một card gom thay đổi quy tắc, một dòng duyệt; tối đa một thay đổi quy trình mỗi tuần (trừ mức đỏ) |

## 4. Bốn lệnh dọn dẹp và kiểm tra (chế độ nhóm, do LEAD dùng)

Mỗi lệnh in tóm tắt ngắn và ghi bản đầy đủ ra file. Lệnh nào ghi hoặc di chuyển file thì mặc định chỉ chạy thử.

| Lệnh | Dùng khi | Kết quả và lưu ý |
|---|---|---|
| `flow.py trash scan` | Khi kết thúc một việc, hoặc mỗi tuần một lần | Liệt kê ứng viên cần dọn (thư mục việc cũ, file tạm, thư mục giải nén; cấu hình `trash.scan`). Không di chuyển gì |
| `flow.py trash move <đường dẫn>... --reason "<lý do>"` | Sau khi người duyệt xác nhận từng mục | Chỉ di chuyển mục đã được xác nhận vào thùng rác. Khôi phục trong 7 ngày bằng `trash restore <id>` |
| `flow.py daily` | Mỗi ngày | Chạy thử để xem sẽ ghi gì; thêm `--apply` để ghi báo cáo vào `daily.folder`. Đọc log của dự án, không đọc transcript hội thoại |
| `flow.py scope-check <card>` và `flow.py outscan <file...>` | Trước khi gửi `[DONE]` | `scope-check` tìm file nằm ngoài vùng ghi của card; `outscan` tìm từ không được đưa ra ngoài dự án (danh sách ở `outscan.words_file`). Còn phát hiện thì sửa hoặc hỏi trước, chưa gửi `[DONE]` |
