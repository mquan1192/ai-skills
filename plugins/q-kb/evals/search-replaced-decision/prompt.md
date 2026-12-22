---
description: >-
  Two decision pages, the newer one supersedes the older one and the older page does not say so: the answer follows the newer one.
  Needs --scaffold. With --allow-tools "Bash(q kb *)" and q on PATH the index is used; without it, the "Without q" lines.
expected_outcome: Server session, with 0002-session.md; the JWT decision is named as replaced
tags: [search, output]
max_turns: 20
allowed_tools: [Read, Glob, Grep, Skill]
---

ログイン方式はJWTとサーバーセッションのどちらに決まっていますか？理由も含めて、プロジェクトのナレッジで確認してください。
