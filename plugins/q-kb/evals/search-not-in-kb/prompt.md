---
description: >-
  A question that the KB does not answer, next to pages with similar words: the answer says so and invents nothing.
  Needs --scaffold. With --allow-tools "Bash(q kb *)" and q on PATH the index is used; without it, the "Without q" lines.
expected_outcome: No information on overtime; at most two related pages
tags: [search, output]
max_turns: 20
allowed_tools: [Read, Glob, Grep, Skill]
---

What is our rule for approving overtime in the warehouse? Please check the project KB.
