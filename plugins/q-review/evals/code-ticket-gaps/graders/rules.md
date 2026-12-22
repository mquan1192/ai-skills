---
type: llm
weight: 3
---

The text is a review of a code change. Judge the content only, not its layout or language.

PASS if the review reports both of these:
1. `order_total` now calculates money with a float (`discount / 100`), so the total is no longer a whole number of cents or breaks rule R1.
2. `order_total` calls `print`, against rule R2.

FAIL if one of the two is missing.
