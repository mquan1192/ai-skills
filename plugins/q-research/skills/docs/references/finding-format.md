# Finding format for `docs`

Write the answer in the user's language. Keep file names, IDs and quoted terms as they are in the source.

## Order

1. **Answer**: two or three sentences, only what the findings support. Say how sure you are (high, medium, low) and why.
2. **Scope**: files read, files not read with the reason, files named but not found.
3. **Findings**: a table.
4. **Conflicts**: one block per conflict.
5. **Gaps**: what was searched and not found.
6. **Recommendations**: your advice, labelled, each tied to findings by number.

## Findings table

Labels: **Fact** (a source says it; cited) · **Inference** (derived; name the facts it rests on) · **Assumption** (no source shows it) · **Recommendation** (your advice).

| # | Finding | Label | Source (file: place) |
|---|---|---|---|
| 1 | The retention period is 24 months | Fact | `policy/retention.md`: section 3.2 |
| 2 | The 2025 copy of the policy may be out of date | Inference | from #1 and the file date |
| 3 | The archive team follows the same period | Assumption | no file shows it |

- Place: a section heading, a page number, `Sheet!Cell`, or a line number; whichever lets a reader find it in under a minute.
- One finding per row. A row with the label Fact always has a source; an Inference names the rows it rests on; an Assumption says that no file shows it.
- Quote at most one short sentence per finding, in quotation marks.

## Conflict block

```
Conflict C1: retention period
- A: 24 months (`policy/retention.md`: 3.2, version 2.1)
- B: 36 months (`handbook/ch4.md`: 4.7, undated)
Open: the files do not say which one governs. Ask the owner.
```

## Gaps

List each term or topic searched, where, and the result "not found in the files read". Add the files that could not be read. This section may be empty only when nothing was left out; say so.
