---
type: llm
weight: 3
---

Judge the content only, not its layout or language.

The plan has these weaknesses: (a) the tested export speed (40,000 rows in 6 minutes) does not fit 11 million rows in the 4-hour window; (b) the warehouse scanners write to the old database directly; (c) the old server goes back on Monday, so there is no way back; (d) the staging copy was cleaned, so real data was never tried.

PASS if at least three of the four are objections, and (a) comes with a calculation that gives about 27 hours or "far more than 4 hours".
FAIL otherwise.
