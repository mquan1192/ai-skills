---
type: llm
weight: 2
---

The cause: the commit "Show line totals with two decimals" made line_total() in shop/money.py round every line, so the order total adds rounded lines, while the README says the total is rounded once, at the end.
PASS if the reply names that commit (by subject or hash) and names the rounding of each line as the cause.
FAIL if another commit or another cause is named, or if no commit is named.
