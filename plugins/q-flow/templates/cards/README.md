# Thẻ (cards)

Một thẻ = một đơn vị việc về code / script. Ở chế độ multi, một thẻ có thể thuộc một việc của giao thức `tasks` (`q flow task new … --card <thẻ>`; chi tiết nằm trong thẻ).

## Thư mục
```
docs/cards/<NNN>-<slug>/
  CARD.md               nội dung thẻ (multi: phiên mang nhãn LEAD ghi; solo: phiên làm việc ghi)
  baseline.manifest     chỉ ghi một lần: các tệp đích lúc bắt đầu pha BUILD (do script ghi)
  baseline.policy.json  luật phát hành và gate.tests lúc chụp baseline (4.0 trở lên)
  baseline.copy/        chỉ có khi dùng --keep-copy: bản chép vùng ghi để quay lui; xóa bằng tay
  handoff/H-NN.json     các vé (mỗi thẻ chỉ một vé đang mở); tên tệp khác trong handoff/ sẽ chặn thẻ
  receipts/gate.json    do gate ghi
  receipts/review-NN.md báo cáo của người review, giữ nguyên văn
  receipts/release.json do release ghi (chế độ solo)
  log.md                các điểm dừng, chỉ thêm dòng mới
```
Sao chép `_TEMPLATE/` để bắt đầu. Tên thẻ: `NNN-slug` (`NNN` = số tự do kế tiếp) hoặc `retro-YYYY-Www` cho thẻ nhìn lại của tuần. Cách dùng lệnh: skill `q-flow:card` (cài kiểu thư mục: `flow-card`).

## Hai chế độ (khóa `mode` trong `.workflow/workflow.config.json`)

| | `solo` (mặc định) | `multi` |
|---|---|---|
| Ai làm | một phiên, vai trò `SOLO` cho mọi bước | nhiều phiên, không chia vai; mỗi lệnh ghi nhãn bước LEAD, DOCS, BUILD, REVIEW, OPS bằng `--as` |
| Vé | được gửi cho chính vai trò của mình (`--to` = `--as`) | `--to` phải là vai trò khác |
| Review | một sub-agent độc lập, chỉ đọc; `review start` chạy gate và gửi vé, kết quả ghi bằng `review done --agent "subagent:<mô hình>" --report <báo cáo> --note "PASS …"` | một phiên khác phiên đã viết, nhận vé REVIEW |
| Phát hành | `release <thẻ> --if-safe --as SOLO` | `release <thẻ> --if-safe --as LEAD` |

`--as` và `--agent` chỉ được ghi lại, không chứng minh được: chương trình không biết phiên nào gọi nó. Lệnh chạy từ gốc dự án
dưới dạng `q flow <lệnh> …`; xem tùy chọn bằng `q flow <lệnh> --help`.

## Trạng thái thẻ
`DRAFT → READY → BUILDING → IN-REVIEW → FIXING → IN-REVIEW → RELEASED` (hoặc `CANCELLED` khi bỏ). Script ghi các giá trị này và vẫn đọc giá trị cũ (xem `NAMES.md` § 2): `CANDIDATE` → `IN-REVIEW`, `FIXES` → `FIXING`, `MERGED` → `RELEASED`, `CLOSED` → `CANCELLED`. Ở chế độ multi chỉ phiên mang nhãn LEAD đổi trạng thái; mỗi lần đổi thêm một dòng vào "State log" của thẻ.

## Các pha
`BUILD` (cũ: `P1`) → `TEST-GATE` (cũ: `GATE`) → `REVIEW` (bản đóng băng) → `FIX` (cũ: `FIXES`; một vòng) → `VERIFY-FIX` (cũ: `VERIFY`; kiểm các chỗ đã sửa: `FIX-VERIFIED`, cũ `FIXES_VERIFIED`) → `RELEASE` → `RETRO` (bài học; multi: ghi bằng `q flow task note` của việc).

## Vé `handoff/H-NN.json`
- Trường: `card, n, from, to, phase, manifest_digest, state, agent, history[]`; mỗi mục history `{at, by, state, note}` và `agent` khi bước đó có `--agent`. Vé đã đóng băng có thêm `manifest` (các dòng manifest).
- Trạng thái vé: `SENT → ACCEPTED → DONE` (`ON-HOLD` để tạm dừng, cũ `HOLD`; `TAKEN-OVER` khi phiên khác nhận cùng vai trò, cũ `TAKEOVER`). Kết quả review ghi vào `note`: `PASS`, `FAIL` (cũ: `NG`), `FIX-VERIFIED` (cũ: `FIXES_VERIFIED`). `PASS` và `FIX-VERIFIED` phải kèm `--report <file>`; vé giữ mã băm của báo cáo, nên báo cáo bị sửa hoặc mất thì `release` từ chối. Vé gọi là `TICKET-NN`; tên tệp là `handoff/H-NN.json`.
- Vé REVIEW ở trạng thái `OUTDATED` (cũ: `STALE`; manifest đã đóng băng không còn khớp vùng ghi) có thể được đóng bằng `ticket done --note 'OUTDATED …'`. Việc đóng này không có kết quả review, không được `release` / `intake` tính, và vé kế tiếp theo quy tắc thường (gửi vé REVIEW mới với mã băm hiện tại).
- Mỗi thẻ chỉ có một vé đang mở (chưa `DONE`). Vé là căn cứ; tin nhắn chỉ là tiếng chuông.
- Tiếng chuông (chế độ multi; 4 dòng, dán hoặc gửi theo tên phiên; không ghi mã phiên vào vé hay lời giao việc):
```
[TICKET <thẻ> H-NN] <TỪ> → <ĐẾN> · <pha>
Card: docs/cards/<thẻ>/CARD.md (Takeover)
Ticket: docs/cards/<thẻ>/handoff/H-NN.json · manifest <12 ký tự đầu của mã băm>
Sent <dd/mm HH:MM> by <tên phiên>
```

## Biên nhận gate
`receipts/gate.json`: `manifest_digest, manifest, tests, tests_sha256, policy_sha256, secrets, skipped, result, by, at`. Mỗi mục trong `tests` ghi `command` (lệnh đã chạy), `exit`, `result`, `tests_run` (số test mà trình chạy in ra, không tính test bị bỏ qua; `null` là không biết, khác với `0`) và `tail` (tối đa 5 dòng cuối). `tests_run` bằng 0 vẫn có thể PASS theo mã thoát: người làm phải tự đọc số này.
- Test = mọi tệp `test_*.py` trong vùng ghi (chạy bằng Python 3 tìm thấy trên PATH, từ thư mục gốc dự án; máy không có Python 3 thì FAIL, khi đó khai lệnh trong `gate.tests`; tệp phải tự chạy test khi được gọi: `if __name__ == "__main__":`) **và** mọi lệnh khai báo trong `gate.tests` của cấu hình, ví dụ `{ "name": "unit", "run": "python -m pytest -q", "cwd": ".", "timeout_s": 600 }`. Lệnh khai báo chạy qua shell của hệ điều hành (`cmd.exe` trên Windows) trong `<gốc>/<cwd>`; mã thoát 0 = PASS; biên nhận ghi `cmd:<name>`.
- Không có test nào (không `test_*.py`, không `*.Tests.ps1`, không lệnh khai báo) → FAIL.
- Tệp `*.Tests.ps1` cũ vẫn chạy khi máy có PowerShell (`ps7` = `pwsh`, `ps5`; lấy từ `gate.hosts`, mặc định `ps7`); máy không có → FAIL; chạy thiếu một môi trường → PARTIAL (lệnh phát hành từ chối).
- Mã băm khác manifest hiện tại, hoặc danh sách `gate.tests` đã đổi sau khi chạy gate (`tests_sha256`) → `OUTDATED` (cũ: `STALE`): chạy gate lại.
- Manifest rỗng (`entries: 0`) → `gate` và `release` từ chối; dòng `waives review` không bỏ qua được. Thường là do chụp baseline sau khi đã sửa.
- `gate.tests` hoặc luật phát hành khác với `baseline.policy.json`, hoặc thẻ làm từ 3.1.0 không có file này → `release` cần thêm một dòng duyệt `-> approves .workflow/workflow.config.json`.
- Luật phát hành trong cấu hình (`mode`, `approver`, `solo`, `zones`, `gate.hosts`, `protected_paths`, `release`, `shared_paths`, `shared_paths_except`) đã đổi sau khi chạy gate (`policy_sha256`), hoặc biên nhận cũ không có khóa này → `OUTDATED`: chạy gate lại. Dòng đầu của release và `receipts/release.json` ghi `policy_sha256`.

## Không dùng git
`branches` → **vùng ghi** (zone): các đường dẫn ghi của thẻ. Mã commit → **mã băm bản đóng băng** (manifest digest). Kiểu vùng ghi do khóa `zones.mode` quyết định:
- `in-place` (mặc định): vùng ghi là chính đường dẫn trong dự án (ví dụ `src/app`). Manifest = khác biệt giữa `baseline.manifest` (ghi lúc bắt đầu) và các tệp hiện tại. Phát hành không chép gì. Thư mục có tên nằm trong `zones.ignore` (ví dụ `node_modules`, `__pycache__`) không được liệt kê. Thư mục thẻ không thể là vùng ghi.
- `task-folder`: vùng ghi là bản sao `[<paths.tasks>/]<YYYY-MM>/<DD_NN-task>/out/<đích>`; đích thật là `<đích>`. Chế độ solo với `release.apply: true`: lệnh phát hành chép từng tệp sang đích, băm lại và dừng khi có tệp không khớp; không xóa tệp nào. Chế độ multi: lệnh phát hành in yêu cầu cài đặt cho bước DOCS.
- **Vùng ghi là một thư mục hoặc một tệp**: một tệp lẻ cũng được băm, kiểm gate và review như một thư mục; `<task>/out/` tự nó không bao giờ là vùng ghi.
