# Comparison format

Write in the user's language. Order: criteria, table, verdict, not compared and why, sources.

## 1. Criteria

| # | Criterion | Priority | Unit or scale |
|---|---|---|---|
| C1 | Monthly cost for 20 users | must-have | currency per month |
| C2 | Export to open formats | must-have | yes or no |
| C3 | Setup time | nice-to-have | days |

State the priority rule in one line (for example "a failed must-have rules an option out").

## 2. Table

| Criterion | Option A | Option B | Option C |
|---|---|---|---|
| C1 cost | 120 [S1] | 95 [S2] | unknown |
| C2 export | yes [S3] | no [S2] | yes (inference) [S1] |
| C3 setup | 3 [S3] | 1 [S2] | n/a |

- A value is short. Put long text in the sources, not in the cell.
- `unknown` = no data found. `n/a` = the criterion does not apply to that option.
- Labels: a value with a source is a Fact. `(inference)` = derived, with the facts it rests on. `(assumption)` = no source shows it. Advice belongs in the verdict, as a Recommendation.
- When a current solution exists, make it the baseline column and add better / same / worse to the other cells.
- Mark a failed must-have in the cell (for example "no [S2] - fails").
- Units and the date or version of each value appear once under the table.

## 3. Verdict

```
Verdict: Option A fits if C2 (open export) is required; Option B is cheaper but fails C2.
Evidence: C2 row (S2, S3); C1 row (S1, S2).
Close call: no. A cost gap of 25 does not outweigh a failed must-have.
Would change if: Option C's cost becomes known and is under 95, or C2 stops being a must-have.
```

## 4. Weighted score (optional)

Weighted score only when the user wants a number or more than three nice-to-have criteria pull different ways.

- Agree weights (sum 100) and a 1 to 5 scale with an anchor for each criterion before any value is read.
- Failed must-have = out, never averaged. Score only nice-to-have criteria.
- `unknown` is not zero: show the total as a range (worst case 1, best case 5).
- Sensitivity: move the largest weight by 10 points and share the change among the others in proportion; if the order changes, call it a close call.

Example from another comparison; both options pass every must-have:

| Criterion | Weight | Anchors | A | B |
|---|---|---|---|---|
| C6 support hours | 50 | 1 = office hours, 5 = all day, every day | 4 [S3] | 3 [S2] |
| C4 training needed | 30 | 1 = a week, 5 = none | 3 [S3] | 5 [S2] |
| C5 report templates | 20 | 1 = none, 5 = all we use | 4 [S3] | unknown |
| Total | 100 | | 3.70 | 3.20 to 4.00 |

A = (50x4 + 30x3 + 20x4) / 100 = 3.70. B = (50x3 + 30x5 + 20x1) / 100 = 3.20 at worst, with x5 it is 4.00 at best. The ranges overlap, so this is a close call until C5 is known for B.

## 5. Not compared and why

- Criteria dropped: ... because ...
- Options left out: ... because ...
- Values missing: Option C cost (no public price found).
- Sources not read: ...

## 6. Sources

`ID | where (file and place, or URL) | date or version`
