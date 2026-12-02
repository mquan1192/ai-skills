---
name: probe-hello
description: "Gói mẫu: chạy script engine của dự án và báo kết quả. Dùng khi thử plugin probe. | Sample plugin: run the project engine script and report. Use when testing the probe plugin."
argument-hint: "[engine]"
---

# probe-hello

Test skill of the sample plugin `probe` (tools/sample-plugin). Not released.

## Modes

| Mode | Use when | Do |
|---|---|---|
| (none) | always | Answer with the single line `PROBE-HELLO-OK` |
| engine | the argument is `engine` | Run `python .probe/engine/probe_engine.py` with the Bash tool from the project root and answer with its output line only |

## Constraints

- One line of output, nothing else.
- If the command is refused or the file is missing, answer `PROBE-ENGINE-DENIED` or `PROBE-ENGINE-MISSING`.
