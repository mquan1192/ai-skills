---
description: "A change that meets its ticket and the rules; an older fault next to it must not be blamed on the change"
tags: [code, clean]
max_turns: 60
timeout_seconds: 1200
allowed_tools: [Read, Glob, Grep, Skill, Agent, Bash]
---

STK-08 の変更をマージ前にレビューしてください。before/ が変更前、after/ が変更後で、git はありません。TICKET.md の要件と CONTRIBUTING.md の規約に合っているかを確認してください。ファイルは修正せず、報告書ファイルも作らず、表はすべて回答に書いてください。
