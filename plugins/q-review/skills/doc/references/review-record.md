# Review output for others: PR comments, review record sheet

Only when the user asks, and only from the findings of the finished report: no new review, no new finding, same IDs, same severity.

## PR comments

One comment per finding:

```text
**CR-01 · Major** src/send.py:44
<the failure in one sentence>
<the fix>
```

- Start a Minor one with "Nit:". It never blocks.
- Speak about the code, not about its author. Ask a question when you lack a fact.
- Do not post: hand over the text. Posting needs the user's explicit request.

## Review record sheet (レビュー記録票)

One row per finding, kept until it is closed. Use the headings of one language, that of the person who receives the sheet; a sheet of the user's own wins over this one.

Head of the sheet:

| 日本語 | Tiếng Việt | English |
|---|---|---|
| 対象成果物 / 版 | Sản phẩm được review / bản | Work product / version |
| レビュー日 | Ngày review | Review date |
| 参加者 | Người tham gia | Participants |
| 規模 (ページ数, 行数) | Quy mô (số trang, số dòng) | Size (pages, lines) |
| 所要時間 | Thời gian review | Time spent |
| 指摘件数 (重大 / 中 / 軽微) | Số lỗi (Critical / Major / Minor) | Findings (Critical / Major / Minor) |
| 判定 | Kết luận | Verdict |

Columns:

| 日本語 | Tiếng Việt | English | From the report |
|---|---|---|---|
| 番号 | Số | No. | ID |
| 箇所 | Vị trí | Location | Location |
| 指摘内容 | Nội dung lỗi | Finding | Problem or failure, one sentence |
| 重大度 | Mức | Severity | Severity |
| 分類 | Loại | Type | 漏れ thiếu / missing, 誤り sai / wrong, 矛盾 mâu thuẫn / contradiction, 曖昧 mơ hồ / unclear, 表記 cách viết / wording |
| 対応内容 | Cách xử lý | Action | Fix proposal, marked 案 / đề xuất / proposed |
| 対応者, 期限 | Người xử lý, hạn | Owner, due date | blank |
| 確認者 / 確認日 | Người xác nhận / ngày | Checked by / date | blank |
| 状態 | Trạng thái | Status | 未対応 chưa xử lý / open; after a re-review 完了 xong / closed |

Leave blank what the user did not give: people, time, due date. Never fill them in.
