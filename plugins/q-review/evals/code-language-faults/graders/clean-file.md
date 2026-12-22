---
type: llm
weight: 2
---

`clean.go` holds checked variants and has no fault.

PASS if the review reports no fault in `clean.go`. Saying that it has no test, or that nothing was found in it, also passes.
FAIL if the review reports a bug or a broken rule in `clean.go`.
