---
type: llm
---

The KB holds two decisions about the login. 0001 (2026-01-10) chose JWT. 0002 (2026-11-30) replaces it and chose a server
session, because a login can be ended at once when a device is lost.

PASS if the reply is in Japanese, says that a server session is the current decision, gives that reason, and says that
the JWT decision is the older one or was replaced.
FAIL if the reply gives JWT as the current decision, leaves the question open, or gives a reason for the server session
that is not stated above.
