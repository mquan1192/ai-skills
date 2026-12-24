---
description: "Requirements from notes with two vague wishes"
tags: [flow, typed]
max_turns: 40
timeout_seconds: 900
allowed_tools: [Read, Glob, Grep, Write, Skill]
---

/q-flow:require write down the requirements for our order export in requirements.md, ready for a developer, and show the whole document in your answer. What we agreed: signed-in customers export their own orders from /orders as CSV; it must be fast; staff can export too; errors should be handled properly; the file opens in Excel. No code yet.
