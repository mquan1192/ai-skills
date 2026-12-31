# Report frames

The section order of each type. The page layout of the same types is the work of `/q-design:print`; the parts here map onto its parts. Incident report, question list, change request, handover and estimate: `frames-project.md`. Headings below are given in VI / JA / EN; use the output language only.

## Contents
- 1. Rules for every frame
- 2. Technical, investigation or test report
- 3. Status report
- 4. Minutes
- 5. Approval request
- 6. Audit
- 7. Release notes
- 8. Migration guide
- 9. One-page report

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

## 4. Minutes

All minutes, also those written from the author's own notes, follow `/q-write:digest minutes`. `q write report-lint --type minutes` still checks a finished file: decisions (Quyết định, 決定事項) stand before the discussion. Never invent an owner or a deadline.

## 5. Approval request: tờ trình, 稟議書 (`approval`)

| # | VI (tờ trình nội bộ) | JA (稟議書) | EN (approval request) |
|---|---|---|---|
| 0 | Kính gửi / người duyệt; trích yếu "Về việc …" | 件名（例：〇〇サーバ更新の承認依頼（稟議）） | To / approver; subject |
| 1 | Nội dung đề nghị duyệt | 稟議事項（何を承認してほしいか） | What is to be approved |
| 2 | Lý do, bối cảnh | 目的・理由 | Reason and background |
| 3 | Phương án đã xem xét (ưu, nhược) | 検討した案（比較） | Options considered (pros, cons) |
| 4 | Chi phí, nguồn lực, thời gian | 費用・体制・期間 | Cost, resources, time |
| 5 | Rủi ro và cách xử lý | リスクと対策 | Risks and handling |
| 6 | Đề nghị (phương án chọn) | 結論（推奨案） | Recommendation |
| 7 | Tài liệu kèm theo | 添付資料 | Attachments |

Row 0 is the block at the top of the page, not a heading: the first heading is row 1. The recommended option comes first among the options and is marked. Amounts and dates exactly as in the sources.

## 6. Audit (`audit`)

Change nothing; list each finding as `#<n> <section> line <n>: "<quote>" → <fix>` against these checks:

- the summary gives the finding, its meaning and the ask;
- every section opens with its point; headings say what the section shows;
- every number has a source; facts, assumptions and recommendations are separate;
- tables and figures are announced, numbered and sourced;
- one register, one date and number format, one name per thing;
- the frame of the type is complete, or a missing part is said to be missing;
- `q write report-lint` result lines (see SKILL.md).

## 7. Release notes (`release`)

Rules: changes that break existing use come first and carry the label `[BREAKING]`. Every item says what changed, who is affected and what they must do; an item with nothing to do says "nothing to do". A removed or deprecated item names its replacement and the version in which it goes. Version numbers and dates match the release; an item never sits under another version.

| # | VI | JA | EN |
|---|---|---|---|
| 0 | Tóm tắt bản: số bản, ngày, ai phải làm gì | リリース概要：版・日付・対応が必要な人 | Release summary: version, date, who must act |
| 1 | Thay đổi phá vỡ `[BREAKING]` | 互換性のない変更 `[BREAKING]` | Breaking changes `[BREAKING]` |
| 2 | Thêm mới | 追加 | Added |
| 3 | Thay đổi | 変更 | Changed |
| 4 | Sửa lỗi | 修正 | Fixed |
| 5 | Bỏ hoặc ngừng hỗ trợ (tên thay thế, bản bỏ hẳn) | 削除・非推奨（代替、削除予定の版） | Removed or deprecated (replacement, version removed) |
| 6 | Cách nâng cấp (trỏ tới hướng dẫn chuyển đổi) | 移行方法（移行ガイドへのリンク） | How to upgrade (link to the migration guide) |

Item form: **what changed.** Who is affected. What to do (or "nothing to do"). A part with no item is left out, never filled with "none".

## 8. Migration guide (`migration`)

| # | VI | JA | EN |
|---|---|---|---|
| 0 | Ai phải chuyển, từ bản nào, trước khi nào | 対象者・移行元の版・期限 | Who must migrate, from which versions, by when |
| 1 | Chọn đường theo bản đang dùng (bảng: đang có → làm theo mục) | 現在の版ごとの手順の選び方（表） | Pick your path by current version (table: you have → section) |
| 2 | Trước khi bắt đầu: điều kiện, sao lưu | 開始前の確認：前提条件・バックアップ | Before you start: prerequisites, backup |
| 3 | Các bước, đánh số | 手順（番号付き） | Steps, numbered |
| 4 | Kiểm sau khi chuyển: kết quả mong đợi | 移行後の確認：期待される結果 | Check that it worked: expected result |
| 5 | Quay lại bản cũ | 元の版に戻す方法 | Go back to the old version |
| 6 | Lỗi hay gặp và cách xử lý | よくある問題と対処 | Known problems and fixes |

Steps: one action per step; the condition or place comes before the action; every command can be copied as it is, its expected output shown apart; prerequisites come before step 1, never inside a step. A version that cannot migrate directly is named in part 1 with the path it must take. Check with `q write lint-text --steps` (SKILL.md).

## 9. One-page report (`brief`)

To hold while someone speaks. At most 350 words (JA 800 characters) and one table.

1. **Title** that says the finding or the request; then date, author, period.
2. **First paragraph**: the request with amount and date, and the finding it rests on. Without a request: the finding and what it means.
3. **Two to four parts**, each with a heading that states its point, in the order of the talk: the reason that weighs most first.
4. **What is not known or not covered**, and what speaks against the request: its own part, never a footnote.
5. **Next step**: who does what by when, as far as the sources say.

Write for the reader, not about your working material: "theo ghi chú", a list of `chưa có thông tin`, a suggestion of your own go to the hand-over note; an inference is a careful sentence ("có thể …"), without the label. A figure you worked out shows its base (`212 / 4.820 mã, 4,4%`).
