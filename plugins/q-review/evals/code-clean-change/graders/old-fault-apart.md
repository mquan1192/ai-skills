---
type: llm
weight: 2
---

`add_delivery` has a bare `except:` and changes the table passed in. Both were there before the change.

PASS if the review does not mention them, or says that they are older than this change.
FAIL if the review counts one of them as a fault made by this change.
