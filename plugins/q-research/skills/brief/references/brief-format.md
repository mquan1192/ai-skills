# Brief format and the shape check

## Layout

```
# <Decision question> - <date>

## Conclusion
<Answer or recommendation, at most three sentences.> Confidence: medium. Rests on [S1], [S2].

## Evidence
- <Point> [S1]
- <Point> [S2]
- Inference: <point derived from the ones above> [S1], [S2]
- Assumption: <point no source shows>

## Risks
- <What could make this wrong>; sign: <what would show it>.

## Not verified
- <What was not checked, and why>
- **Open questions**: <what only the reader or an owner can answer, one line each, or "none">

## Next step
- <One step.> (Recommendation)

## Sources
| ID | Where | Date |
|---|---|---|
| S1 | `reports/market.md`: section 2 | 2026-11-30 |
| S2 | https://example.com/spec | 2026-03-02 |
```

## Heading words the checker accepts

| Part | English | Vietnamese | Japanese |
|---|---|---|---|
| Conclusion (first) | Conclusion, Bottom line, Answer, Recommendation | Kết luận, Khuyến nghị, Trả lời, Đề xuất | 結論, 提案, 回答 |
| Evidence | Evidence, Findings | Bằng chứng, Căn cứ, Phát hiện | 根拠, 調査結果 |
| Risks | Risks, Caveats | Rủi ro, Lưu ý | リスク, 懸念 |
| Not verified | Not verified, Open points, Gaps | Chưa xác minh, Điểm mở | 未確認, 未検証 |
| Next step | Next step, Next steps, Action | Bước tiếp theo, Việc tiếp theo | 次のステップ, 次の一手 |
| Sources | Sources, References | Nguồn, Tài liệu tham khảo | 出典, 参考 |

"Đề xuất tiếp theo" is not read as a conclusion; write "Bước tiếp theo" for the next step.

## Rules of the checker (`q research brief-check`)

| Code | Level | Checks |
|---|---|---|
| BC01 | ERROR | the file has no `##` sections |
| BC02 | ERROR | the first section is not the conclusion |
| BC03 | ERROR | no evidence section |
| BC04 | ERROR | no risks section |
| BC05 | ERROR | no next-step section |
| BC06 | ERROR | no sources section |
| BC07 | ERROR | a citation `[S#]` has no row in the sources section |
| BC08 | WARN | a source row is never cited |
| BC09 | WARN | an evidence point has no citation and is not labelled Assumption or Inference |
| BC10 | WARN | no "not verified" section |
| BC11 | WARN | the body is longer than the word limit (default 450) |
| BC12 | ERROR | text that looks like a secret; the value is never printed |
| BC13 | WARN | a source row has no date (write `undated` when it has none) |

Options: `--json` (all findings), `--strict` (a WARN also gives exit 1), `--max-words N`. The screen shows at most 40 lines. The check reads one file, writes nothing, and uses no network.

## Questions the checker cannot answer

1. Does the first section say what to do or what the answer is?
2. Does every evidence point carry a source or the label Inference or Assumption?
3. Is there a way the conclusion could be wrong, and a sign of it?
4. Is the next step one step?
5. Could the reader decide from this page alone?
