# Report frames

The section order of each type. The page layout of the same types is in the design report skill; the parts here map onto its parts. Headings below are given in VI / JA / EN; use the output language only.

## 1. Rules for every frame

1. **Summary first**: finding → what it means → the ask (decision, approval, action). At most one screen.
2. **Each section opens with one sentence that says its point**; detail follows.
3. **Results sections**: a lead-in sentence before each table or figure, then the observation (VI `Nhận xét:`, JA `考察：`, EN `Observation:`) and, at the end of the section, its conclusion (VI `Kết luận:`, JA `結論：`, EN `Conclusion:`) when the section has one.
4. **Conditions and limits** get their own section: what was not tested, what the numbers do not cover.
5. **The last section** gives the conclusion and the next step (VI `Định hướng:`, JA `今後の対応：`, EN `Next steps:`), with owner and date only when the sources give them.

## 2. Technical, investigation or test report (`report`)

| # | VI | JA | EN |
|---|---|---|---|
| 0 | Tóm tắt | 要旨 | Summary |
| 1 | Mục đích và phạm vi | 目的と範囲 | Purpose and scope |
| 2 | Cách làm (phương pháp, dữ liệu, môi trường) | 方法（手順・データ・環境） | Method (steps, data, environment) |
| 3 | Kết quả | 結果 | Results |
| 4 | Điều kiện và giới hạn | 前提条件と制約 | Conditions and limits |
| 5 | Kết luận và định hướng | 結論と今後の対応 | Conclusion and next steps |
| A | Phụ lục | 付録 | Appendix |

## 3. Status report (`status`)

| # | VI | JA | EN |
|---|---|---|---|
| 0 | Tình trạng chung (một câu) | 全体状況（一文で） | Overall status (one sentence) |
| 1 | Tiến độ so với kế hoạch (bảng) | 計画に対する進捗（表） | Progress against plan (table) |
| 2 | Rủi ro và vấn đề | リスクと課題 | Risks and issues |
| 3 | Việc cần quyết định | 判断が必要な事項 | Decisions needed |
| 4 | Kế hoạch kỳ tới | 次期の予定 | Next period |

Status words always carry a word with a symbol ("▲ Có rủi ro", "▲ 要注意", "▲ At risk").

## 4. Minutes written from the author's notes (`minutes`)

| # | VI | JA | EN |
|---|---|---|---|
| 0 | Thông tin cuộc họp: tên, ngày giờ, nơi, thành phần, người ghi | 会議情報：件名・日時・場所・出席者・記録者 | Meeting: title, date and time, place, attendees, recorder |
| 1 | Kết luận và quyết định | 決定事項 | Decisions |
| 2 | Việc cần làm (bảng: việc, người làm, hạn) | 宿題事項（表：内容・担当・期限） | Action items (table: action, owner, deadline) |
| 3 | Nội dung trao đổi theo từng mục | 議事内容（議題ごと） | Discussion by agenda item |
| 4 | Điểm còn mở | 未決事項 | Open points |

Never invent an owner or a deadline; a missing one is written as "not stated". Minutes made only from a transcript or files: use the digest skill.

## 5. Approval request: tờ trình, 稟議書 (`approval`)

| # | VI (tờ trình nội bộ) | JA (稟議書) | EN (approval request) |
|---|---|---|---|
| 0 | Kính gửi / người duyệt; trích yếu "Về việc …" | 件名（〇〇について（稟議）） | To / approver; subject |
| 1 | Nội dung đề nghị duyệt | 稟議事項（何を承認してほしいか） | What is to be approved |
| 2 | Lý do, bối cảnh | 目的・理由 | Reason and background |
| 3 | Phương án đã xem xét (ưu, nhược) | 検討した案（比較） | Options considered (pros, cons) |
| 4 | Chi phí, nguồn lực, thời gian | 費用・体制・期間 | Cost, resources, time |
| 5 | Rủi ro và cách xử lý | リスクと対策 | Risks and handling |
| 6 | Đề nghị (phương án chọn) | 結論（推奨案） | Recommendation |
| 7 | Tài liệu kèm theo | 添付資料 | Attachments |

The recommended option comes first among the options and is marked. Amounts and dates exactly as in the sources.

## 6. Audit (`audit`)

Change nothing; list each finding as `#<n> <section> line <n>: "<quote>" → <fix>` against these checks:

- the summary gives the finding, its meaning and the ask;
- every section opens with its point; headings say what the section shows;
- every number has a source; facts, assumptions and recommendations are separate;
- tables and figures are announced, numbered and sourced;
- one register, one date and number format, one name per thing;
- the frame of the type is complete, or a missing part is said to be missing;
- `report_lint.py` result lines (see SKILL.md).
