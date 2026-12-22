---
max_turns: 40
timeout_seconds: 900
allowed_tools: [Read, Glob, Grep, Skill, Edit, Write, Bash]
tags: [output, debug]
---

v1.0 では 3 個 × 0.335 と 1 個 × 0.335 の注文の合計が 1.34 でしたが、今の版では 1.35 になります（`python3 -m shop.cli 3x0.335 1x0.335`）。どの変更でおかしくなったのか原因を特定して、直してください。
