# Dự án mẫu (dữ liệu giả)

Dự án nhỏ để thử Q Kit 4.0.0 mà không cần dữ liệu thật: bộ chạy API Managed Agents (`q flow ma-run`) và lệnh `q flow ci-check`. Mọi nội dung là dữ liệu giả, viết mới; không có tên người, tài khoản, khóa hay mật khẩu.

## Có gì trong thư mục

| Thư mục / file | Nội dung |
|---|---|
| `notes/` | Hai ghi chú giả: biên bản họp và danh sách việc |
| `kb/` | Một trang KB giả và file `VERSION` |
| `.workflow/workflow.config.json` | Cấu hình lược đồ 3, chế độ `solo`; `api.enabled` là `false` |
| `checks/inputs_check.py` | Test duy nhất của dự án (`gate.tests` tên `inputs`): đầu vào của mọi việc còn đúng SHA-256 đã ghi, `kb/VERSION` có dạng X.Y.Z. `q flow ci-check` chạy test này (cần `python`, vì test viết bằng Python) |
| `.workflow/tasks/SAMPLE-1/TASK.json` | Một việc mẫu: viết lại phần mở đầu báo cáo mẫu, đầu vào `notes/todo-sample.md` kèm SHA-256 |

## Cách thử (không gọi mạng)

Chép thư mục này ra chỗ khác, rồi chạy (cần lệnh `q` của gói `q-core`):

```
q flow ma-run plan SAMPLE-1 --root <bản chép>
q flow ma-run estimate SAMPLE-1 --root <bản chép>
q flow ci-check --root <bản chép>
```

`plan` và `estimate` không gọi mạng. `ci-check` in `ci-check: PASS · secrets 0 · tests 1/1 PASS`. Lệnh `run` bị từ chối (`REFUSED`, mã 1) vì `api.enabled` là `false`. Một lần chạy thật là việc của chủ dự án, theo `plugins/q-flow/skills/tasks/references/api-managed-agents.md`, và có tính phí.

Muốn thử thì luôn dùng bản chép; không ghi vào thư mục này.
