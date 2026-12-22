# Dự án mẫu (dữ liệu giả)

Dự án nhỏ để thử Q Kit 4.0.0 mà không cần dữ liệu thật: bộ chạy API Managed Agents (`plugins/q-flow/scripts/agents/ma_run.py`) và lệnh `flow.py ci-check`. Mọi nội dung là dữ liệu giả, viết mới; không có tên người, tài khoản, khóa hay mật khẩu.

## Có gì trong thư mục

| Thư mục / file | Nội dung |
|---|---|
| `notes/` | Hai ghi chú giả: biên bản họp và danh sách việc |
| `kb/` | Một trang KB giả và file `VERSION` |
| `.workflow/workflow.config.json` | Cấu hình lược đồ 3, chế độ `solo`; `api.enabled` là `false` |
| `checks/inputs_check.py` | Test duy nhất của dự án (`gate.tests` tên `inputs`): đầu vào của mọi việc còn đúng SHA-256 đã ghi, `kb/VERSION` có dạng X.Y.Z. `flow.py ci-check` chạy test này |
| `.workflow/tasks/SAMPLE-1/TASK.json` | Một việc mẫu: viết lại phần mở đầu báo cáo mẫu, đầu vào `notes/todo-sample.md` kèm SHA-256 |

## Cách thử bộ chạy API (không gọi mạng)

Chép thư mục này ra chỗ khác, rồi chạy từ gốc repo:

```
python plugins/q-flow/scripts/agents/ma_run.py plan SAMPLE-1 --root <bản chép>
python plugins/q-flow/scripts/agents/ma_run.py estimate SAMPLE-1 --root <bản chép>
```

`plan` và `estimate` không gọi mạng. Lệnh `run` bị từ chối vì `api.enabled` là `false`. Một lần chạy thật là việc của chủ dự án, theo `plugins/q-flow/skills/tasks/references/api-managed-agents.md`, và có tính phí.

Test của repo dùng thư mục này qua bản chép tạm (`plugins/q-flow/tests/test_agents.py`); không test nào ghi vào đây.
