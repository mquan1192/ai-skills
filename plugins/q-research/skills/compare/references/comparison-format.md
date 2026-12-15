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
- Mark a failed must-have in the cell (for example "no [S2] - fails").
- Units and the date or version of each value appear once under the table.

## 3. Verdict

```
Verdict: Option A fits if C2 (open export) is required; Option B is cheaper but fails C2.
Evidence: C2 row (S2, S3); C1 row (S1, S2).
Close call: no. A cost gap of 25 does not outweigh a failed must-have.
Would change if: Option C's cost becomes known and is under 95, or C2 stops being a must-have.
```

## 4. Not compared and why

- Criteria dropped: ... because ...
- Options left out: ... because ...
- Values missing: Option C cost (no public price found).
- Sources not read: ...

## 5. Sources

`ID | where (file and place, or URL) | date or version`
