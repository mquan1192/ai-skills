[Tiếng Việt](auto.md) · English

# Auto reminders and hooks

A page of the Q Kit [README](../../README.en.md).

From 2.3, when what you are doing matches a skill, Claude gets one reminder line that names the right `/<plugin>:<skill>`: a project question gets `/q-kb:search`, a failing test gets `/q-code:debug`, a text file just written gets `/q-write:edit`, and a few more (9 items). At most one line per turn; silence when nothing matches. All 9 items are on by default; to see or switch them off, say "auto status" in the chat.

## When the hooks run

Seven plugins register hooks: `q-core`, `q-kb`, `q-flow`, `q-write`, `q-design`, `q-review`, `q-code`; the four optional plugins have no hook. From 3.0.0 `q-core` handles the reminder events (UserPromptSubmit, PostToolUse, PostToolUseFailure). From 4.0.0 the other six start no process at session start: the router reads the enabled plugins itself (section "Auto"). The figure shows which hook runs at which moment of a session.

<!-- diagram made by diagram.py from h5-hooks.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "When the hooks run"
---
flowchart LR
    s1["Session start, clear, compact<br/>• SessionStart<br/>• kb_session.py<br/>• auto.py"]
    s2["You send a prompt<br/>• UserPromptSubmit<br/>• auto.py"]
    s3["Claude is about to call a tool<br/>• PreToolUse<br/>• flow_clearguard.py<br/>• (clear tool only)"]
    s4["A tool has finished<br/>• PostToolUse<br/>• auto.py<br/>• (Skill, Read, file writes, shell)"]
    s5["A shell command failed<br/>• PostToolUseFailure<br/>• auto.py<br/>• (Bash, PowerShell)"]
    s1 --> s2
    s2 --> s3
    s3 --> s4
    s4 --> s5
    s5 -.-> s2
```

| Hook | Plugin | Event | What it does | Silent when |
|---|---|---|---|---|
| `kb_session.py` | `q-kb` | SessionStart (startup, clear, compact) | One KB status line: index out of date or missing, new sources not ingested, open requests | Nothing to do; the project has no `.qkb/` |
| `auto.py` (through `run-hook.sh`) | `q-core` | SessionStart | Prints only when an auto item is switched off; records the enabled plugins for the session. From 4.0.0 the other plugins have no `--register` command (a 3.x plugin that still has it is accepted) | Every item is on |
| `auto.py` | `q-core` | UserPromptSubmit | Picks one reminder line that names the right `/<plugin>:<skill>` for the prompt (items 1, 3, 4, 5, 9 of the "Auto" section); no model call, the prompt is not stored | The prompt is empty or starts with `/`; no item matches; the item already spoke in this turn |
| `auto.py` | `q-core` | PostToolUse (only `Skill`, `Read`, `Bash`, `PowerShell`, `Write`, `Edit`, `MultiEdit`, `NotebookEdit`) | Reminds after a document file is written (item 6), code is edited (item 7), an archive is unpacked into a source folder (item 8), a BD / DD file is written (item 5); marks design-chain steps as done | As above |
| `auto.py` | `q-core` | PostToolUseFailure (`Bash`, `PowerShell`) | A test / build command just failed: reminds `/q-code:debug` (item 2) | The command is not a test / build command |
| `flow_clearguard.py` | `q-flow` | PreToolUse (the desktop app's clear tool) | The set's only blocking hook: blocks a session that tries to clear another session; a session may clear only itself. A config file that exists but cannot be read counts as on | Not turned on in `.workflow/workflow.config.json` (off by default) |

The three hooks of 2.2 were `kb_route.py`, `flow_context.py` and `style_remind.py`. In 2.3 `auto.py` does their work and `hooks.json` no longer registers them; the files stay in the plugins. If a project's `.claude/settings.json` still calls one of the three, doctor reports it on the `dup` line D6.

## Auto

From 2.3, one shared script reminds Claude of the right skill: `lib/aiskills/auto.py` in each plugin. When what you are doing matches an item, Claude gets **one line** that names the right `/<plugin>:<skill>` and ends with "project rules take precedence". The hook never blocks a tool, never calls the network or a model, and never prints or stores the prompt.

From 3.0.0 only `q-core` registers a command for the reminder events: each event has one process, which looks at every item of the plugins that are present and prints at most one line. The router knows which plugins are present by reading `enabledPlugins` in the user settings, the project settings and `settings.local.json` (the nearest scope decides: `false` in the project wins over `true` in the user settings), plus the folder install records (`install-record.json` in `.qkb`, `.workflow`, `.design`, `.writing-style`). When two items match in one turn, the one with the smaller number is printed.

| # | Key | Matches when | Points to | Event | Needs |
|---|---|---|---|---|---|
| 1 | `kb-first` | The prompt asks about the project (keywords, issue IDs in `kb.config.json`) | `/q-kb:search` | UserPromptSubmit | `kb.config.json` |
| 2 | `debug` | A test / build command just exited with a non-zero code | `/q-code:debug` | PostToolUseFailure (`Bash`, `PowerShell`) | plugin `code` |
| 3 | `writing-prompt` | The prompt has "dịch", "翻訳", "translate", "write a report"…; summaries and minutes point to `digest` | `/q-write:edit`, `/q-write:digest` | UserPromptSubmit | plugin `writing-style` |
| 4 | `figure` | The prompt has "chart", "diagram", "flowchart" (or the Vietnamese words) | `/q-design:chart`, `/q-design:diagram` | UserPromptSubmit | plugin `design` |
| 5 | `review` | A BD / DD file was just written; or the prompt says it goes outside (send to the customer, submit…) | `/q-review:design`, `/q-review:code` | PostToolUse, UserPromptSubmit | plugin `review` |
| 6 | `writing-file` | A `.md`, `.docx`, `.pptx`, `.xlsx` or `.html` file was just written (also by a shell command that names such a path) | the self-check gate of `/q-write:edit`; once per write | PostToolUse | plugin `writing-style` |
| 7 | `code-check` | A code file was just edited | the `/q-code:change` checklist; once per edit | PostToolUse | plugin `code` |
| 8 | `kb-fresh` | An archive was just unpacked into a source folder | `/q-kb:update` | PostToolUse (Bash) | `kb.config.json` |
| 9 | `context` | The context passes the warn or strong level of `flow` (defaults 200,000 and 500,000 tokens) | `/compact`, `/clear` | UserPromptSubmit | plugin `flow` |

**All 9 items are on by default.** With no switch file, a missing key or a broken file, the item counts as on; doctor (group `auto`) reports a broken file.

**No repeat (4.0.0).** Up to 3.1.0, items 6 and 7 reminded once more in the next turn. From 4.0.0 each write or edit reminds once; writing another file in a later turn reminds again for that file. A `pending` key left in a 3.1.0 state file is cleared on the first run.

**Project writing-style settings (4.0.0).** The router reads the project's `.writing-style/style.config.json` for items 3 and 6. A missing or broken file, or a key of the wrong type, keeps the 3.1.0 behaviour. An item switched off in `qkit.auto.json` cannot be switched on again by this file.

| Key | Effect |
|---|---|
| `enabled: false` | Switches off items 3 and 6; the other items still run |
| `skill_name` | Skill name used instead of `/q-write:edit` in item 6 and in the "write" group of item 3. The translate, mail, glossary and digest groups keep their own skill. Old names (`writing-style`, `q-writing-style`, `q-doc-edit`) and malformed names are ignored |
| `prompt_reminder.enabled`, `prompt_reminder.keywords` | Prompt reminder on / off; keywords are added to the "write" group, the built-in keywords stay, whole-word match |
| `file_reminder.enabled`, `file_reminder.extensions` | File reminder on / off; the extension list replaces the default list, an empty list means no reminder |
| `file_reminder.output_dirs` | Reminds only when one of these folders is on the file path; without the key, every folder |

The router does not read `repeat`, `language`, `glossary`, `voice_*`, `project_rules`: still at most one line per turn, language from `.qkit.json`.

**Rules of silence.** The hook exits 0 and prints nothing when:

1. `enabled` is `false` or the matching item is off;
2. the session is a sub-agent;
3. something in the "Needs" column is missing;
4. no item matches;
5. the item already spoke in this turn;
6. any error occurs, or the run takes more than 2 seconds.

One exception: a question about the auto part itself ("auto status", "turn off auto"…) is always answered, even when `enabled` is `false`.

**See, switch on or off in chat.** Say "auto status", or "turn on" / "turn off" with "auto" (the Vietnamese "trạng thái tự động", "bật", "tắt" work too). The hook prints one line with the exact command; Claude runs it and answers in one or two sentences from the `--json` result. The scope defaults to `user`; Claude asks again before it writes the project scope, because that file is shared. You can also type it yourself:

```text
python -I -B <plugin>/lib/aiskills/auto.py status [--json]
python -I -B <plugin>/lib/aiskills/auto.py on  <key | all> [--scope user|project] [--json]
python -I -B <plugin>/lib/aiskills/auto.py off <key | all> [--scope user|project] [--json]
```

**Switch file** `qkit.auto.json` (the old name `ai-skills.auto.json` is still read while the new file does not exist), two scopes: user (`~/.claude/qkit.auto.json`, or the `CLAUDE_CONFIG_DIR` folder) and project (`<project>/.claude/qkit.auto.json`). An item runs when no scope says `false` (off wins).

```json
{ "schema": 1, "enabled": true, "session_line": true,
  "items": { "kb-first": true, "debug": true, "writing-prompt": true, "figure": true,
             "review": true, "writing-file": true, "code-check": true, "kb-fresh": true,
             "context": true },
  "chains": { "design": true } }
```

**Session-start line.** At SessionStart (startup, clear, compact), the line `[qkit] auto: n / 9 items on (off: …) · view / change: say "auto status"` (Vietnamese and Japanese in those sessions) appears only when an item is switched off; at most 200 characters. The KB status at session start is printed by `kb_session.py` of the `kb` plugin, not by the `kb-fresh` switch.

**Run state** lives outside the project: `<Claude folder>/qkit/state/<hash of the project path>.json`, the last 50 sessions. The file holds item keys, times, session ids, the names of present plugins and the turn counters; never a prompt. Set the variable `AI_SKILLS_STATE_DIR` to change this folder (use it for test runs, so nothing is written to the real Claude folder).

**The 10-step design chain.** When the prompt has one of "thiết kế", "設計", "BD", "DD", "spec", "màn hình", "kiến trúc" and `chains.design` is on, the hook opens a chain for that session. The reminder carries the prefix `[thiết kế k/10]`, names only the next step not yet done, and replaces the line of items 3 to 6. A step is done when the hook sees the matching skill called or the matching file written; a step whose condition is missing is skipped. The chain closes at the end of the session, after `/clear`, or after 10 turns with no design work; a compact keeps it.

<!-- diagram made by diagram.py from h9-design-chain.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "The 10-step design chain"
---
flowchart TD
    start(["Prompt is about design"])
    s12["Steps 1–2: prepare<br/>• 1 /q-kb:search · kb.config.json exists<br/>• 2 /q-write:edit · before a document"]
    s36["Steps 3–6: figures, UI<br/>• 3 /q-design:diagram<br/>• 4 /q-design:chart · a CSV / Excel file<br/>• 5 /q-design:web · there is a UI<br/>• 6 /q-design:print · print / PDF"]
    s79["Steps 7–9: after writing, editing<br/>• 7 /q-review:design light · document just written<br/>• 8 /q-write:edit · file just written<br/>• 9 update the DD · code edited, module ↔ DD table"]
    s10["Step 10: full check<br/>• /q-review:design · about to go outside"]
    done(["Chain closes"])
    start --> s12
    s12 --> s36
    s36 --> s79
    s79 --> s10
    s10 --> done
```

| Step | Task | Condition |
|---|---|---|
| 1 | Look up the KB: `/q-kb:search` | `kb.config.json` exists |
| 2 | Check the project's document template: `/q-write:edit` | before a document is written |
| 3 | Draw flow, sequence, state and block figures: `/q-design:diagram` | |
| 4 | Chart the numbers: `/q-design:chart` | a CSV / Excel file exists |
| 5 | Design and check the UI: `/q-design:web` | there is a UI |
| 6 | Print / PDF version: `/q-design:print` | a UI and print / PDF |
| 7 | Light check of the BD / DD just written: `/q-review:design` (`light` level) | a document was just written |
| 8 | Self-check the wording: `/q-write:edit` | a file was just written |
| 9 | Update the DD of the module whose code was just edited | code edited, a module ↔ DD table exists |
| 10 | Full check: `/q-review:design` | about to go outside |

**Known limits.**

- Sending the same prompt again within 10 seconds does not remind again, and the turn counter does not go up. A repeated SessionStart (same session, same source) within 10 seconds does not remind again either. A lock older than 10 seconds can be taken over; two processes taking over one expired lock have a very small race.
- Item 2 uses Claude Code's PostToolUseFailure event; on a Claude Code version without it, item 2 does not run. Which version first had this event is unknown; it was tried on 2.1.337.
- Only a plugin install uses `auto.py`. The folder installers (`plugins/q-kb/setup/install.py`, `plugins/q-flow/setup/install.py`) do not install `auto.py`. From 4.0.0, when `q-core` is enabled they no longer write `kb_route.py` and `flow_context.py` into `settings.json`, so each reminder comes once. Without `q-core` they still write these two hooks as in 2.2.
- PostToolUse also runs for `Read`, because the design chain uses a read to mark a step as done. The cost is one process per `Read`.
- The hooks run only when `bash` (Git Bash on Windows) and Python are present; see [`install.en.md`](install.en.md), "Portable package and hooks on Windows".
- The reminders have not been measured again with a model after the last change. The test cases are in `plugins/<plugin>/evals/` and run by hand with `tools/evals/trigger_eval.py`.
