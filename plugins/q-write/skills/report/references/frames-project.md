# Project document frames

Five documents that software projects between Japan and Vietnam exchange. The rules of `frames.md` § 1 apply here too. The headings follow common practice; no standard fixes them. A form of the customer or the company wins: map its parts onto the frame and keep its order.

Headings are given in VI / JA / EN; use the output language only. Leave out a part the sources cannot fill and say so. Machine check: `q write report-lint --type report`; judge the frame itself by eye.

## 1. Incident report (`incident`)

| # | VI | JA | EN |
|---|---|---|---|
| 0 | Tóm tắt: việc gì xảy ra, ai bị ảnh hưởng, trạng thái hiện tại | 概要：事象・影響・現在の状況 | Summary: what happened, who was affected, current status |
| 1 | Phạm vi ảnh hưởng (chức năng, người dùng, dữ liệu, thời gian) | 影響範囲（機能・利用者・データ・期間） | Impact (functions, users, data, period) |
| 2 | Diễn biến theo giờ (phát hiện, ứng phó, khôi phục) | 時系列（検知・対応・復旧） | Timeline (detection, response, recovery) |
| 3 | Nguyên nhân (trực tiếp, gốc) | 原因（直接原因・根本原因） | Causes (direct, root) |
| 4 | Xử lý tạm | 暫定対応 | Workaround |
| 5 | Xử lý triệt để | 恒久対応 | Permanent fix |
| 6 | Biện pháp ngăn tái diễn (việc, người làm, hạn) | 再発防止策（内容・担当・期限） | Prevention (action, owner, deadline) |
| 7 | Điểm chưa rõ | 未確認事項 | Open points |

- The title or the first line says which report this is: first (`báo cáo nhanh`, 速報), interim (`báo cáo tạm thời`, 中間報告) or final (`báo cáo cuối`, 最終報告). A first report is sent with what is known; it does not wait for the cause.
- A cause that is not confirmed is written as `đang điều tra` / 「調査中」 / "under investigation". A hypothesis never stands under "root cause".
- Every time carries its time zone when readers sit in both countries.
- Name the step or the check that failed, not the person who made the mistake.
- A prevention measure without an owner or a date says so ("not stated").

## 2. Question list (`qa`): one table, one row per question

| # | VI | JA | EN |
|---|---|---|---|
| 1 | Số | No. | No. |
| 2 | Tài liệu và mục được hỏi | 対象（資料・章） | Document and section |
| 3 | Câu hỏi | 質問 | Question |
| 4 | Bối cảnh | 背景 | Background |
| 5 | Cách hiểu của bên hỏi | 当社の理解（案） | Our understanding (proposed) |
| 6 | Hạn cần trả lời | 回答期限 | Answer needed by |
| 7 | Ảnh hưởng nếu chưa có trả lời | 未回答時の影響 | Impact while unanswered |
| 8 | Trả lời | 回答 | Answer |
| 9 | Trạng thái | 状態 | Status |

- One question per row. "And" between two questions means two rows.
- Give your own understanding, so the other side can answer "yes" or correct one point. No understanding in the notes: leave the cell for the user and say so.
- An answer already received is not edited; a follow-up question is a new row that names the old number.
- An issue list (`danh sách vấn đề`, 課題管理表) uses the same columns plus owner and priority (`người phụ trách`, `ưu tiên`; 担当, 優先度).

## 3. Change request (`change`)

| # | VI | JA | EN |
|---|---|---|---|
| 0 | Tóm tắt: đổi gì, cần ai quyết định gì | 概要：変更点と判断してほしいこと | Summary: the change and the decision asked |
| 1 | Nội dung thay đổi (hiện tại → sau khi đổi) | 変更内容（現行 → 変更後） | Change (now → after) |
| 2 | Lý do | 変更理由 | Reason |
| 3 | Phạm vi ảnh hưởng (chức năng, tài liệu thiết kế, kiểm thử) | 影響範囲（機能・設計書・試験） | Scope of impact (functions, design documents, tests) |
| 4 | Khối lượng công việc, chi phí | 工数・費用 | Effort, cost |
| 5 | Ảnh hưởng tới tiến độ | 納期への影響 | Effect on the schedule |
| 6 | Các phương án | 対応案 | Options |
| 7 | Phần duyệt | 承認欄 | Approval |

- The request (what the customer asks) and the estimate (what the team answers) stay apart, each with its date.
- Effort or cost not estimated yet: `đang ước lượng` / 「見積中」 / "being estimated"; never an empty cell.

## 4. Handover (`handover`)

| # | VI | JA | EN |
|---|---|---|---|
| 0 | Tóm tắt: trạng thái hiện tại, việc gấp nhất | 概要：現在の状態・最優先の作業 | Summary: current state, most urgent work |
| 1 | Phạm vi bàn giao | 引き継ぎの対象範囲 | Scope |
| 2 | Việc dở và bước tiếp theo | 未完了の作業と次の一手 | Unfinished work and next step |
| 3 | Môi trường và quyền truy cập | 環境とアクセス権限 | Environments and access |
| 4 | Việc định kỳ | 定例作業 | Routine work |
| 5 | Điểm cần chú ý | 注意点 | Pitfalls |
| 6 | Nơi để tài liệu | 資料の場所 | Where the documents are |
| 7 | Người liên hệ | 連絡先 | Contacts |

- No password, key or token in the text: name the place or the person to ask for access. One found in the notes stays out, and the hand-over tells the user.
- Each unfinished item has a next step the new person can start with, or says that the next step is not decided.

## 5. Assumptions of an estimate (`estimate`)

| # | VI | JA | EN |
|---|---|---|---|
| 0 | Tóm tắt: kết quả ước lượng, giả định nặng nhất | 概要：見積結果・最も影響の大きい前提 | Summary: the estimate, the assumption that weighs most |
| 1 | Trong phạm vi | 対象範囲 | In scope |
| 2 | Ngoài phạm vi | 対象外 | Out of scope |
| 3 | Giả định | 前提条件 | Assumptions |
| 4 | Cơ sở tính (đơn vị, số lượng) | 見積根拠（単位・数量） | Basis (unit, quantity) |
| 5 | Nhân sự và thời gian | 体制と期間 | Team and period |
| 6 | Rủi ro và dự phòng | リスクと予備 | Risks and contingency |
| 7 | Hạn hiệu lực | 見積有効期限 | Valid until |

- Each assumption says what changes in the estimate if it proves wrong.
- State whether the amount includes tax (税込 / 税抜). Every number comes from the sources; a total that is missing is asked for, not calculated.
