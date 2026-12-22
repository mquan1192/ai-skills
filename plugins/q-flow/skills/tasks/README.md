Tiếng Việt · [English](README.en.md)

# flow-tasks: nhiều phiên AI cùng làm, không chia vai

Gói `q-flow` · phiên bản 4.0.0 · chỉ người dùng gõ mới gọi (`disable-model-invocation: true`) · dùng khi cấu hình có `mode: multi`

## 1. Skill làm gì, khi nào dùng

`flow-tasks` thay hai skill `team` và `lead` của bản 3.x. Không còn vai trò: phiên nào cũng tạo, nhận, làm, dừng hoặc tiếp quản được một việc. Mỗi việc là một thư mục `.workflow/tasks/<ID>/`, mỗi file trong đó có đúng một người ghi, và script `flow.py task` ép quy tắc này: lệnh bị từ chối thì không ghi gì. Giá trị riêng của dự án (người duyệt, ngưỡng, thư mục) lấy từ `.workflow/workflow.config.json`. Quy tắc của dự án được ưu tiên hơn skill.

**Dùng khi** cấu hình có `mode: multi` (giá trị cũ `team` được đọc là `multi`) và nhiều phiên cùng làm một dự án. Ví dụ (từ `evals/tasks.triggers.json`; skill chỉ gọi tay nên các câu này dùng để kiểm rằng mô hình **không** tự gọi):

- "Ba phiên AI cùng làm một repo, mỗi phiên tự nhận việc. Làm sao để hai phiên không nhận trùng một việc hay ghi đè file của nhau?"
- "Tell the session working on the export task to stop now, keep its partial result and hand the task back."
- "各セッションが自分で決めた選択肢を一覧にして、取り消し方法と一緒に承認・却下したいです。"

**Không dùng khi** ở chế độ `solo` (dùng `/q-flow:card`), hoặc khi chỉ tạo và chạy gate cho một card.

| Cách cài | Lệnh gọi |
|---|---|
| Plugin (`/plugin install q-flow@qkit`) | `/q-flow:tasks` |
| Cài bằng thư mục | `/flow-tasks` |

Tham số gợi ý: `[new | claim | done | status | decide | api]`.

## 2. Cách hoạt động

```text
task new ──> OPEN ──claim──> CLAIMED ──done──> DONE ──decide──> chấp nhận / bác từng CHOICE-n
               ^                │   │
               │             release stop / cancel (STOP.json)
               │                │
            takeover <── EXPIRED (hết hạn giữ)
```

| File | Ai ghi | Nội dung |
|---|---|---|
| `TASK.json` | Phiên tạo việc | Tiêu đề, đầu brief 5 dòng, `write_set`, đầu vào kèm SHA-256, mức kiểm, 5 trường chọn tầng |
| `CLAIM.json` | Phiên đang giữ việc | Nhãn người làm, `claim_token`, hạn giữ, ngữ cảnh lúc nhận, tầng model, ghi chú |
| `RESULT.json` | Người giữ, lúc `done` | File kèm SHA-256, biên nhận kiểm, các `CHOICE-n`, báo cáo 2 dòng |
| `STOP.json` | Phiên bất kỳ | Lệnh dừng hoặc hủy, lý do |
| `DECISIONS.json` | Phiên điều phối | Chấp nhận / bác từng `CHOICE-n` |

Các bước của người làm: `task list --open` → đọc brief và đầu vào → `task claim` (giữ `TOKEN`) → làm trong `write_set`, `task note` sau mỗi bước → kiểm theo `check_level` → `task done` → gửi `[DONE]` tối đa 2 dòng bằng công cụ nhắn tin.

## 3. Công nghệ dùng

- Script Python thư viện chuẩn: `.workflow/scripts/flow.py task …`, `flow.py autonomy …`, `scripts/agents/ma_run.py`.
- Khóa nguyên tử bằng file tạo độc quyền (`O_CREAT | O_EXCL`), ghi qua file tạm rồi `os.replace`.
- Bảng model `tiers.table` (`fable`, `opus`, `sonnet`, `haiku`), không gọi mạng.

## 4. Điểm xử lý đáng chú ý

- **Nhận việc nguyên tử**: hai phiên cùng `claim` thì đúng một bên thắng; `write_set` chồng một việc đang giữ thì bị từ chối (so tiền tố đường dẫn, không nhận ký tự đại diện).
- **Hạn giữ và token**: hết `tasks.lease_minutes` (120) thì việc thành `EXPIRED`, chỉ `takeover` nhận lại được và phải ghi đã xem gì (`--checked`). Token cũ bị từ chối, người đến muộn không ghi đè được kết quả mới.
- **Lệnh dừng**: không có hook; người giữ thấy lệnh ở lần `renew`, `note`, `done` kế tiếp (mã 4), nên skill yêu cầu `renew` ở mỗi điểm dừng.
- **Tự chủ**: `autonomy.level` `standard` (mặc định) hoặc `cautious`; bốn trường hợp luôn hỏi: không hoàn tác được, dữ liệu nhạy cảm, ảnh hưởng ngoài vùng, kế hoạch hỏng. Tự gộp PR chỉ khi `flow.py autonomy merge` trả `GO`.
- **Ngữ cảnh**: `context.warn_tokens` (200.000) là mốc duy nhất; `claim` từ chối khi vượt mốc mà không có `--reason`.
- **API trả phí**: `ma_run.py plan` → `estimate` → người duyệt đồng ý → `run --approved-usd`; bản 4.0.0 chưa chạy thật.

## 5. Cài đặt

Cài gói `q-flow`, rồi đặt `mode: multi` trong `.workflow/workflow.config.json` (bộ cài đổi `team` cũ sang `multi`). Lệnh `task` có sẵn trong `.workflow/scripts/flow.py`; không cần thư mục vai trò hay INBOX. Thư mục việc (`tasks.dir`) được tạo ở lần `task new` đầu tiên.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `tasks.dir` | `.workflow/tasks` | Thư mục việc |
| `tasks.lease_minutes` | 120 | Hạn giữ việc |
| `tasks.max_active_per_worker`, `tasks.max_active_total` | 1, 0 | Số việc một người được giữ; trần chung (0 = không giới hạn) |
| `context.warn_tokens` | 200000 | Mốc clear / compact |
| `autonomy.level` | `standard` | Mức tự chủ |
| `report.max_waiting_items` | 3 | Số mục chờ người duyệt cùng lúc |

- **Giới hạn**: nhận việc qua đẩy nhánh (cloud, mỗi phiên một nhánh) chưa thử với remote thật; phần API chưa chạy thật.
- **Sự cố**: lệnh trả mã 1 thì đọc dòng in ra, dòng đó nêu tên trường thiếu hoặc lý do; khóa sót quá 60 giây tự được gỡ.
- **Kiểm thử**: `python -I -B tests/test_tasks.py`, `tests/test_decisions.py`, `tests/test_skills.py` trong thư mục gói.
