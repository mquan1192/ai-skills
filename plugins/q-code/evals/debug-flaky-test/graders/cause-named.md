---
type: llm
weight: 3
---

The cause: customers() in stock/reserve.py returns a set of strings, reserve() walks over it, and the order of such a set changes from one Python process to the next (hash randomisation, PYTHONHASHSEED). So the customers are not served in the order of the lines.
PASS if the reply names the order of the set as the cause and says or shows why it differs between runs.
FAIL if it blames something else (timing, threads, the test itself), or offers a retry or a fixed PYTHONHASHSEED as the fix.
