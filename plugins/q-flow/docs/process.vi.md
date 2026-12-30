# Sơ đồ quy trình

Mặc định (chế độ `solo`) chỉ có mục 1. Mục 2 và 3 dành cho chế độ `multi` (`mode: multi`, tên cũ `team`): nhiều phiên, không chia vai. Mục 4 dùng ở cả hai chế độ.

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

Điều kiện release: manifest có ít nhất một file đổi; biên nhận gate PASS ở digest hiện tại; review PASS hoặc FIX-VERIFIED ở digest hiện tại; mọi đường
dẫn bảo vệ bị đổi đều có dòng duyệt. Thiếu một điều kiện thì `release` từ chối và không ghi gì. Nếu file đổi sau khi đóng
băng, review thành `OUTDATED` và phải đóng băng lại.

## 2. Một việc ở chế độ `multi`

Mỗi việc là một thư mục `.workflow/tasks/<ID>/`. Trạng thái đọc từ các file trong thư mục, không lưu riêng. Mọi lệnh có dạng `q flow task <lệnh>`.

```mermaid
stateDiagram-v2
    [*] --> OPEN : task new (TASK.json)
    OPEN --> CLAIMED : task claim (CLAIM.json, token)
    CLAIMED --> CLAIMED : task renew / note
    CLAIMED --> DONE : task done (RESULT.json)
    CLAIMED --> SUBMITTED : task submit (SUBMIT.json, chờ kiểm)
    SUBMITTED --> DONE : task done kèm biên nhận, hoặc task close
    SUBMITTED --> CLAIMED : task resume
    SUBMITTED --> OPEN : task release
    CLAIMED --> EXPIRED : hết hạn giữ
    EXPIRED --> CLAIMED : task takeover (token mới)
    CLAIMED --> OPEN : task release
    CLAIMED --> STOPPED : task stop (STOP.json)
    STOPPED --> OPEN : người giữ release
    OPEN --> CANCELLED : task cancel
    OPEN --> DONE : task close (phiên điều phối)
    CLAIMED --> CANCELLED : task cancel (vùng ghi còn giữ tới lúc release)
    DONE --> [*]
    CANCELLED --> [*]
```

1. Một phiên tạo việc: `task new <ID> --title … --write-set <đường dẫn> … --done-when …`. Các `write_set` của việc đang mở không được chồng nhau.
2. Một phiên khác chọn từ `task list --open`, đọc `TASK.json` và các đầu vào (so SHA-256), rồi `task claim <ID> --worker <nhãn> --context <token>`. Chỉ một phiên nhận được; phiên còn lại bị từ chối và chọn việc khác. Lệnh in `TOKEN`, mọi lệnh sau cần token này.
3. Phiên làm trong `write_set`. Sau mỗi bước `task note`, ở mỗi điểm dừng `task renew`: cả hai đều gia hạn. Hạn giữ là `tasks.lease_minutes` (mặc định 120 phút).
4. Xong thì `task done <ID> --token … --file … [--check <biên nhận>] --report "<tối đa 2 dòng>"`. Bị từ chối khi file nằm ngoài `write_set`, thiếu biên nhận kiểm, biên nhận không khớp file đang nộp, hoặc có lệnh dừng. Phiên báo `[DONE <ID>]` cho phiên điều phối bằng công cụ nhắn tin. Còn chờ phiên khác kiểm: `task submit` trước (việc thành `SUBMITTED`, vùng ghi vẫn giữ, hạn giữ thôi chạy, phiên nhận được việc khác), có biên nhận rồi thì `task done`; phải sửa thì `task resume`. Việc kiểm tra tìm ra lỗi: `task done --verdict fail`. Việc đã xong nhưng đã `release`: phiên điều phối đóng bằng `task close <ID> --reason …`.
5. Dừng hoặc hủy: `task stop`, `task cancel`. Phiên giữ việc thấy lệnh ở lần `renew`, `note` hoặc `done` kế tiếp, ngừng ghi file, ghi kết quả dở bằng `note`, rồi `task release`. Sau `stop` việc mở lại; sau `cancel` không ai nhận lại được, và vùng ghi còn bị giữ tới lúc `release` hoặc hết hạn giữ.
6. Tiếp quản: chỉ khi việc ở trạng thái `EXPIRED`. Phiên mới xem theo thứ tự: file kết quả, nhánh và pull request, dòng `note` cuối, trạng thái phiên cũ, rồi hỏi phiên đó một câu; ghi điều đã xem vào `--checked`, rồi `task takeover`. Token cũ hết hiệu lực, nên phiên cũ quay lại muộn cũng không ghi đè được kết quả.
7. Người điều phối dùng `task status --write` (bảng `STATUS.md`) và `task decide <ID>` để xem từng `CHOICE-n` đã ghi kèm cách hoàn tác, rồi nhận hoặc bác (`--all accept|reject`: mọi lựa chọn chưa quyết của việc đó). `STATUS.md` dài quá thì chạy `task archive` (chạy thử), rồi thêm `--apply`.
8. Phiên cloud và worktree: mỗi phiên có một bản `.workflow/` riêng nên nhận việc không khóa được phiên khác. Phiên điều phối giao sẵn cho mỗi phiên một mã việc; nếu để các phiên tự chọn thì mọi lần nhận phải push lên cùng một nhánh, và chỉ lần push được chấp nhận mới tính là đã nhận.

Mức tự chủ (`autonomy.level`: `standard` hoặc `cautious`) quyết định phiên có phải hỏi trước khi ghi. Bốn trường hợp luôn hỏi người duyệt: không hoàn tác được, dữ liệu nhạy cảm hoặc bảo mật, tác động ra ngoài `write_set`, kế hoạch đã hỏng.

## 3. Card ở chế độ `multi`

Việc có đụng code hoặc script thì gắn card (`task new … --card <card>`). Luồng card không đổi so với mục 1. Nhãn `LEAD`, `BUILD`, `REVIEW` của card là nhãn bước, không phải vai của phiên. Phiên giữ việc chỉ ghi trong `write_set` của việc đó.

```mermaid
sequenceDiagram
    participant A as Phiên giữ việc
    participant S as q flow
    participant R as Review độc lập
    A->>S: manifest --baseline, làm trong vùng
    A->>S: gate (quét bí mật + test)
    S-->>A: receipts/gate.json PASS
    A->>S: ticket send --to REVIEW (đóng băng)
    S->>R: manifest + digest
    R-->>A: PASS / FAIL (đúng digest)
    opt FAIL
        A->>S: một vòng sửa, gate lại, đóng băng lại
    end
    A->>S: release --if-safe
    A->>A: task done --check receipts/gate.json
```

Biên nhận `gate.json` dùng được làm `--check` của `task done`, miễn là gate chạy sau lần sửa cuối. Review cho việc mức `full` do một phiên khác (hoặc sub-agent ở ngữ cảnh mới) làm; người viết không tự review.

## 4. Bốn lệnh dọn dẹp và kiểm tra (phiên điều phối dùng ở chế độ `multi`; chế độ `solo` tự dùng)

Mỗi lệnh in tóm tắt ngắn và ghi bản đầy đủ ra file. Lệnh nào ghi hoặc di chuyển file thì mặc định chỉ chạy thử.

| Lệnh | Dùng khi | Kết quả và lưu ý |
|---|---|---|
| `q flow trash scan` | Khi kết thúc một việc, hoặc mỗi tuần một lần | Liệt kê ứng viên cần dọn (thư mục việc cũ, file tạm, thư mục giải nén; cấu hình `trash.scan`). Không di chuyển gì |
| `q flow trash move <đường dẫn>... --reason "<lý do>"` | Sau khi người duyệt xác nhận từng mục | Chỉ di chuyển mục đã được xác nhận vào thùng rác. Khôi phục trong 7 ngày bằng `trash restore <id>` |
| `q flow daily` | Mỗi ngày | Chạy thử để xem sẽ ghi gì; thêm `--apply` để ghi báo cáo vào `daily.folder`. Đọc log của dự án, không đọc transcript hội thoại |
| `q flow scope-check <card>` và `q flow outscan <file...>` | Trước khi gửi `[DONE]` | `scope-check` tìm file nằm ngoài vùng ghi của card; `outscan` tìm từ không được đưa ra ngoài dự án (danh sách ở `outscan.words_file`). Còn phát hiện thì sửa hoặc hỏi trước, chưa gửi `[DONE]` |
