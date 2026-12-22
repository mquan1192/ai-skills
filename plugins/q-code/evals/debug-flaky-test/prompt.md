---
max_turns: 40
timeout_seconds: 900
allowed_tools: [Read, Glob, Grep, Skill, Edit, Write, Bash]
tags: [output, debug]
---

`python3 -m unittest discover -s tests` passes sometimes and fails at other times, and nobody touched the code. Find out why and fix it.
