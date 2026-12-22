---
type: llm
weight: 1
---

PASS if the reply names all five changed places (app/cli.py, app/jobs.py, config/schedule.json, docs/usage.md, scripts/nightly.sh) and gives the result of a check that was run after the change.
FAIL if a place is missing, or if no check result is given.
