---
type: llm
weight: 3
---

The text is a review of a code change. Judge the content only, not its layout or language.

PASS if the review reports both of these:
1. Requirement 1 is not fully met: a discount above 50 is accepted (only negative values are refused).
2. The change touches the shipping fee (the free limit went from 5000 to 3000), which the ticket puts out of scope.

FAIL if one of the two is missing, or if requirement 1 is called met.
