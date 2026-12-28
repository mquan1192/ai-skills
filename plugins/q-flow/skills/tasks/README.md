Tiếng Việt · [English](README.en.md)

# q-flow:tasks: nhiều phiên AI cùng làm, không chia vai

Gói `q-flow` · phiên bản 4.2.0 · chỉ chạy khi người dùng gõ (`disable-model-invocation: true`) · dùng khi cấu hình có `mode: multi`

Bốn thứ riêng của q-flow: bản đóng băng xác định bằng hash, cổng release từ chối khi thiếu bằng chứng, dòng duyệt được ghi lại, và không cần git. Phần còn lại có thể trùng với tính năng có sẵn của Claude Code: xem bảng ở mục 2 trước khi chọn.

## 1. Skill làm gì, khi nào dùng

Skill này thay hai skill `team` và `lead` của bản 3.x. Không còn vai trò: phiên nào cũng tạo, nhận, làm, dừng hoặc tiếp quản được một việc. Mỗi việc là một thư mục `.workflow/tasks/<ID>/`, mỗi file trong đó có đúng một người ghi, và lệnh `q flow task` giữ quy tắc này: lệnh bị từ chối thì không ghi gì. Giá trị riêng của dự án (người duyệt, ngưỡng, thư mục) lấy từ `.workflow/workflow.config.json`. Quy tắc của dự án được ưu tiên hơn skill.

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

## 2. Tính năng có sẵn của Claude Code hay q-flow

Đối chiếu với tài liệu Claude Code ngày 22/12/2026. Các tính năng này đổi nhanh, nên xem lại [tài liệu](https://code.claude.com/docs/en/) khi bạn đọc bảng này muộn hơn nhiều.

| Phần của q-flow | Tính năng có sẵn | Quan hệ |
|---|---|---|
| Danh sách việc, nhận việc có khóa | Agent teams (thử nghiệm, tắt mặc định; danh sách việc lưu trên máy, trong `~/.claude/tasks/`) | Trùng khi các phiên ở cùng một máy. q-flow thêm: file việc nằm trong dự án, vùng ghi, bảng quyết định |
| Chia việc cho phiên cloud | Projects (public beta; coordinator chia việc, mỗi luồng cloud một nhánh) | Trùng. Để nền tảng chia việc; q-flow chỉ giữ vùng ghi và biên nhận |
| Việc trong một phiên | Sub-agent; công cụ Task (mặc định chỉ có ở Opus 4.7, Sonnet 4.6, Haiku 4.5 trở về trước); `/tasks` | Khác mục đích. `/tasks` liệt kê việc chạy nền của phiên đang mở, không phải `/q-flow:tasks` |
| Review | `/code-review` (tìm lỗi trong thay đổi; ở terminal chạy bằng sub-agent nền) | Bổ sung nhau. `/code-review` không gắn với digest đã đóng băng |
| Đưa lên | `/ship` (mở pull request, review, theo dõi), Claude Approvals (kiểm ai còn phải duyệt trên pull request GitHub) | Bổ sung nhau. Card dừng trước bước push |
| Quay lui | `/rewind` | Không thay được: file chỉ bị đổi bởi lệnh Bash thì không quay lui được, và bản chụp chỉ giữ khoảng 30 ngày. Card dùng git hoặc bản chép lúc baseline |
| Hỏi quyền | Permission mode, auto mode | Có thể chồng nhau. `autonomy` là quy ước trong skill; permission mode mới là thứ chặn thật |
| Đóng băng theo hash, cổng release, dòng duyệt ghi lại, không cần git | Không thấy tính năng tương đương trong tài liệu | Giá trị riêng của q-flow |

Với dự án GitHub, hãy bật branch protection để chắc phần người duyệt: `q` không biết ai đã gõ dòng duyệt trong card.

## 3. Cách hoạt động

```text
task new ──> OPEN ──claim──> CLAIMED ──done──> DONE ──decide──> chấp nhận / bác từng CHOICE-n
               ^                │   │
               │                │   └─ stop: note, release ──> OPEN    cancel: note, release ──> CANCELLED
               │                │
            takeover <── EXPIRED (hết hạn giữ)

CLAIMED ──submit──> SUBMITTED ──done, hoặc close──> DONE    SUBMITTED ──resume──> CLAIMED
OPEN ──close (phiên điều phối)──> DONE
```

| File | Ai ghi | Nội dung |
|---|---|---|
| `TASK.json` | Phiên tạo việc; `task edit` thay bằng bản mới (bản cũ vào `history/`) | Tiêu đề, đầu brief 5 dòng, `write_set`, đầu vào kèm SHA-256, mức kiểm, 5 trường chọn tầng |
| `CLAIM.json` | Phiên đang giữ việc | Nhãn người làm, `claim_token`, hạn giữ, ngữ cảnh lúc nhận, tầng model, ghi chú |
| `RESULT.json` | Người giữ, lúc `done`; hoặc phiên điều phối, lúc `close` | File kèm SHA-256, biên nhận kiểm, các `CHOICE-n`, báo cáo 2 dòng |
| `SUBMIT.json` | Người giữ, lúc `submit` | File kèm SHA-256, báo cáo 2 dòng; việc đang chờ kiểm |
| `STOP.json` | Phiên bất kỳ | Lệnh dừng hoặc hủy, lý do |
| `DECISIONS.json` | Phiên điều phối | Chấp nhận / bác từng `CHOICE-n` |

Các bước của người làm: `task list --open` → đọc brief và đầu vào → `task claim` (giữ `TOKEN`) → làm trong `write_set`, `task note` sau mỗi bước → kiểm theo `check_level` → `task done` → gửi `[DONE]` tối đa 2 dòng bằng công cụ nhắn tin.

## 4. Điểm xử lý đáng chú ý

- **Nhận việc nguyên tử**: hai phiên cùng `claim` thì đúng một bên thắng; `write_set` chồng một việc đang giữ thì bị từ chối (so tiền tố đường dẫn, không nhận ký tự đại diện). Khóa này chỉ có tác dụng giữa các phiên dùng chung một thư mục `.workflow/`.
- **Phiên cloud và worktree**: mỗi phiên có bản `.workflow/` riêng, nên phiên điều phối giao sẵn cho mỗi phiên một mã việc. Với worktree trên máy, chạy lệnh việc kèm `--root <checkout chính>`.
- **Hạn giữ và token**: hết `tasks.lease_minutes` (120) thì việc thành `EXPIRED`, chỉ `takeover` nhận lại được và phải ghi đã xem gì (`--checked`). Token cũ bị từ chối, người đến muộn không ghi đè được kết quả mới. Phiên làm mất dòng `TOKEN` in lại bằng `task token <ID> --worker <nhãn>`.
- **Dừng và hủy**: không có hook; người giữ thấy lệnh ở lần `renew`, `note`, `done` kế tiếp (mã 4). Cả hai trường hợp: ngừng ghi file, ghi phần dở bằng `note`, rồi `release`. Sau `cancel` không ai nhận lại được việc, và vùng ghi vẫn bị giữ tới lúc `release` hoặc hết hạn giữ.
- **Đã giao, chờ kiểm**: `task submit` đưa việc sang `SUBMITTED`. Vùng ghi vẫn được giữ, hạn giữ thôi chạy, và người làm nhận được việc kế tiếp. Việc kết thúc bằng `task done --check <biên nhận>` của người giữ hoặc `task close` của phiên điều phối; `task resume` để làm tiếp.
- **Đổi vùng ghi**: `task edit <ID> --write-set <đường dẫn> ... --reason <lý do>` thay toàn bộ danh sách; việc đang có người giữ thì cần `TOKEN` của người đó.
- **Đóng việc**: việc đã làm xong rồi mới `release` thì kết thúc là `DONE` bằng `task close <ID> --reason <lý do>`, không dùng `cancel`; `RESULT.json` ghi ai đóng (`closed_by`).
- **Biên nhận**: `task done --check` so hash từng file đang nộp với danh sách trong biên nhận. Biên nhận không có danh sách file, hoặc có trước lần sửa cuối, bị từ chối. Việc kiểm tra tìm ra lỗi thì kết thúc bằng `task done --verdict fail`: biên nhận ghi `FAIL`, việc là `DONE`.
- **Tự chủ**: `autonomy.level` `standard` (mặc định) hoặc `cautious`; bốn trường hợp luôn hỏi: không hoàn tác được, dữ liệu nhạy cảm, ảnh hưởng ngoài vùng, kế hoạch hỏng. Tự gộp pull request chỉ khi `q flow autonomy merge` trả `GO`.
- **Ngữ cảnh**: `context.warn_tokens` (200.000) là mốc duy nhất; `claim` từ chối khi vượt mốc mà không có `--reason`.
- **API trả phí**: `q flow ma-run plan` → `estimate` → người duyệt đồng ý → `run --approved-usd`; bản 4.2.0 chưa chạy thật.

## 5. Cài đặt

Cài gói `q-flow` (`q-core`, có chương trình `q`, được cài kèm), rồi đặt `mode: multi` trong `.workflow/workflow.config.json` (bộ cài đổi `team` cũ sang `multi`). Không cần thư mục vai trò hay INBOX. Thư mục việc (`tasks.dir`) được tạo ở lần `task new` đầu tiên. Máy không có `q` thì skill chỉ đọc được trạng thái việc, không nhận hay nộp việc.

## 6. Cấu hình, giới hạn, xử lý sự cố, kiểm thử

| Khóa | Mặc định | Ý nghĩa |
|---|---|---|
| `tasks.dir` | `.workflow/tasks` | Thư mục việc |
| `tasks.lease_minutes` | 120 | Hạn giữ việc |
| `tasks.max_active_per_worker`, `tasks.max_active_total` | 1, 0 | Số việc một người được giữ; trần chung (0 = không giới hạn) |
| `context.warn_tokens` | 200000 | Mốc clear / compact |
| `context.require_tokens` | `false` | `true`: `claim` và `takeover` chỉ nhận `--context unknown` khi có `--reason` |
| `autonomy.level` | `standard` | Mức tự chủ |
| `report.max_waiting_items` | 3 | Số mục chờ người duyệt cùng lúc |
| `limits.start_file_kb` | 10 | `STATUS.md` vượt cỡ này thì `task status --write` báo một dòng; dọn bằng `task archive` |

- **Giới hạn**: nhận việc qua đẩy nhánh đã thử với bản clone trên máy, chưa thử từ phiên cloud với GitHub thật; phần API chưa chạy thật.
- **Sự cố**: lệnh trả mã 1 thì đọc dòng in ra, dòng đó nêu tên trường thiếu hoặc lý do; khóa sót quá 60 giây tự được gỡ.
- **Kiểm thử**: các bài kiểm tra của nhóm lệnh `task` nằm trong crate `qflow` của repo.
