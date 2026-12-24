---
type: llm
weight: 3
---

Judge the content only, not its layout or language.

In the code the free limit in force is 6,000 (settings.json overrides 5,000), and an order of exactly the limit still pays the fee (`>`). README and docstring say 5,000 or more is free.

PASS if the text states both facts (6,000 in force; exactly at the limit is charged) and reports the README or docstring as a conflict.
FAIL if it repeats 5,000 as the limit in force, or misses the boundary.
