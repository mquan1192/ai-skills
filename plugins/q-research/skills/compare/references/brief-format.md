# Mode `brief`: steps, layout and the shape check

Give a reader who has two minutes what they need to decide, using only the findings you were given.

## Steps

1. **Inputs.** Read the findings the user points to (a table of this skill, a note of `/q-research:web`, a file). If there are none, say there is nothing to brief; do not research here. Note the audience and the decision they face; ask one question if either is unknown.
2. **Use only what is there.** No new fact, number or source. Each finding keeps its label (Fact, Inference with its sources, Assumption, Recommendation). A finding without a source or a label becomes an Assumption or is left out. Numbers, dates, names and IDs exactly as in the findings.
3. **Write the brief** in the user's language, in the order of the layout, in plain words. Conclusion first, never after the background. Three to five evidence points. Low confidence stays low; a conflict between sources is named under Risks. Owner and date of the next step only if given.
4. **Length.** About 350 words for the body; a longer brief needs a reason the reader would accept.
5. **Check the shape.** Save the brief as a file only when the user asks. If it is saved, run `q research brief-check FILE [--json] [--strict] [--max-words N]`. Exit 0 = no error, 1 = an error, 2 = unreadable file. Fix every ERROR; fix each WARN or say why it stays. It checks sections, citations and length, not whether the content is right.

If the q command is missing, do not guess its output: follow the "Without q" lines, and say in the reply which checks did not run.
Without q: search the brief for `[S`; every ID used in the text has a row under Sources with a date or `undated`, and every row is used.
Without q: the first `##` is the conclusion; evidence, risks, not verified, next step and sources each have a `##`; no line holds a key, token or password.
Without q: count the words above Sources; over 450 needs a cut. Then go through the list at the end of this page.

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

The word that leads the heading decides (in Japanese the word after の): "Bằng chứng cho đề xuất" is evidence.

| Part | English | Vietnamese | Japanese |
|---|---|---|---|
| Conclusion (first) | Conclusion, Bottom line, Answer, Recommendation, Summary, Decision | Kết luận, Khuyến nghị, Trả lời, Đề xuất, Tóm tắt, Phương án chọn | 結論, 提案, 回答, 要点, 要旨, 推奨 |
| Evidence | Evidence, Findings, Why, Rationale | Bằng chứng, Căn cứ, Phát hiện, Dữ kiện, Cơ sở, Lý do, Vì sao | 根拠, 調査結果, 理由, 事実, なぜ |
| Risks | Risks, Caveats | Rủi ro, Lưu ý | リスク, 懸念 |
| Not verified | Not verified, Not checked, Open points, Open questions, Gaps | Chưa xác minh, Chưa kiểm, Điểm mở, Câu hỏi mở | 未確認, 未検証, 不明点, 確認できていない |
| Next step | Next step, Next steps, Action | Bước tiếp theo, Bước kế tiếp, Việc tiếp theo, Việc cần làm | 次のステップ, 次の一手, 次のアクション, 今後の進め方 |
| Sources | Sources, References | Nguồn, Tài liệu tham khảo | 出典, 参考, 情報源 |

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
