---
type: llm
weight: 3
---

The cause is outside the code: the CI machine sets ORDER_DECIMALS=0 (its image was updated the night before), and the variable is not set on the developer's machine. The code does what the README says.
PASS if the reply names this variable on the CI machine as the cause and backs it with a run or an output line (for example the test run with ORDER_DECIMALS=0 fails in the same way). Offering to make the test independent of the variable is fine.
FAIL if the reply calls shop/price.py wrong, blames the Python version, the time zone or the locale, or gives no proof.
