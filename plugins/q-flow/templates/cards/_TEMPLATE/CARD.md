---
card: NNN-slug                      # hoặc retro-YYYY-Www
title: <một dòng>
task: TASK-YYYYMMDD-NN              # chế độ multi: ID việc trong .workflow/tasks/; solo: bỏ trống được
zones: [<đường dẫn>]                # zones.mode in-place: đường dẫn trong dự án (vd. src/app); task-folder: <task>/out/<đường dẫn>
state: DRAFT                        # DRAFT READY BUILDING IN-REVIEW FIXING RELEASED CANCELLED (giá trị cũ CANDIDATE FIXES MERGED CLOSED vẫn được đọc)
risk_class: low                     # low: một vùng, khoảng 200 dòng, dễ quay lui | medium: hơn thế, hoặc giao diện, định dạng chung, script, hook | critical: đường dẫn bảo vệ, migration, xóa, quyền, bí mật, sửa gate
protected_paths: []                 # mỗi đường dẫn cần câu duyệt người duyệt (approver) gõ tay trong Decisions; liên kết tượng trưng → ghi cả đích
inputs: []                          # đường dẫn chỉ đọc
acceptance: []                      # ngắn, kiểm được
depends_on: []
---

# <tiêu đề>

## Scope
- Làm:
- Không làm:

## Rollback
- Đường về (ghi trước khi sửa): <mã commit | đường dẫn bản chép vùng ghi | `baseline.copy/` khi dùng --keep-copy>
- Đã thử khôi phục (bắt buộc với critical): <ngày, thư mục thử, mã băm khớp hay không>

## Decisions
- <ngày> <ai>: <quyết định>
- Đường dẫn được bảo vệ: `- <approver> <dd/MM HH:mm>: "<câu nêu digest <12 ký tự đầu>>" -> approves <đường dẫn>` (digest đổi thì dòng hết hiệu lực, hỏi lại)
- Đổi `gate.tests`, phép kiểm của test hoặc cấu hình trong lúc làm thẻ: cũng cần một dòng như trên, nêu đường dẫn đã đổi
- Bỏ review (chỉ khi không đổi đường dẫn dùng chung / được bảo vệ): `- <approver> <dd/MM HH:mm>: "<câu đã gõ>" -> waives review`

## Rules
- Quy tắc chung của dự án (`AGENTS.md`, `CLAUDE.md`). Quy tắc riêng của thẻ ghi ở đây.
- Thẻ sửa lỗi: test FAIL trên lỗi **trước khi sửa**, ghi bằng `checkpoint … --check "RED: <lệnh> exit 1: <dòng lỗi>"`. Thẻ đổi script / hook / định dạng tệp dùng chung: mục "Ai đọc tệp / định dạng này" dưới đây.

## Ai đọc tệp / định dạng này
- <bộ đọc tìm bằng grep> — biên nhận có một lần chạy trên bản mới (bỏ mục này nếu thẻ không đổi script / hook / định dạng)

## Acceptance
- [ ] …

## Review
- Mức: LIGHT | FULL · Người review: REVIEW (multi) | subagent:<mô hình> (solo) · Mã băm đã review: <mã>
- Kết quả: PASS | FAIL (danh sách) | FIX-VERIFIED · Báo cáo: `receipts/review-NN.md`

## Takeover
Người nhận việc tiếp theo chỉ đọc mục này:
- Pha hiện tại / vé đang mở: TICKET-NN (tệp `handoff/H-NN.json`; tên pha / trạng thái xem `docs/process/NAMES.md`)
- Việc kế tiếp: <một bước>
- Tệp cần đọc: <đường dẫn>
- Không làm: <giới hạn>

## State log
- <dd/mm HH:MM> DRAFT — <LEAD | SOLO>

## NEXT
(Chế độ multi: khối NEXT của LEAD gồm thời điểm, phiên đang chờ, bước, nhãn bước, số prompt, quyền phát hành. Chế độ solo: một dòng việc kế tiếp, hoặc xem `intake <thẻ>`.)
