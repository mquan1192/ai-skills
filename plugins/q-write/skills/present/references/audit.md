# Audit an outline or a deck

Change nothing; report. The checklist and the verdicts are adapted from tyroneross/pyramid-principle (Apache-2.0); shortened.

## 1. Steps

1. **Main message**: find it; quote it. None found is the first finding.
2. **Opening**: only when the talk has one; check it against the SCQA table of `storyline.md`.
3. **Vertical logic**: each key-line point answers the question the main message raises; each slide proves its section's point.
4. **Horizontal logic**: only for groups of 2 or more peers (the checks of `storyline.md` § 3).
5. **Order**: each group follows one order of `storyline.md` § 4.
6. **Headlines**: claims, one form per group (`headlines.md`).
7. **Machine check** when there is a storyline file: `q write storyline-check` (see SKILL.md).

Every finding quotes the slide text it is about.

## 2. Quick checklist (pass / fail, no scores)

| ID | Check |
|---|---|
| GT-1 | One main message exists and is a claim |
| GT-2 | It appears before the evidence |
| GT-3 | The key line answers it directly |
| GT-4 | The closing matches it |
| SC-1 | The situation holds only what the audience accepts |
| SC-2 | A complication exists |
| SC-3 | The question is one the audience has |
| VL-1 | Each section proves one key-line point |
| VL-2 | Each slide proves its headline |
| HL-1 | Peers are the same kind (plural-noun test) |
| HL-2 | No overlap |
| HL-3 | Nothing the audience will ask about is missing |
| HL-4 | 3–5 items per group, never more than 7 |
| HL-5 | One logic per group |
| OR-1 | Each group has one order |
| HD-1 | Each headline states the slide's point |
| HD-2 | Peer headlines have the same form |
| SR-1 | Every number has a source on the slide or in the notes |

## 3. Report

```text
VERDICT: Restructure | Minor edits | Share as-is
MAIN MESSAGE: "<quote>" | none found
FINDINGS:
#1 <ID> slide <n>: "<quote>" → <fix>
RANKED FIXES: <the 3 changes that help the audience most>
```

- **Restructure**: the audience would miss or misread the main message (GT or VL fails).
- **Minor edits**: the argument holds; headlines, grouping or order need work.
- **Share as-is**: no failing check that changes what the audience understands.
