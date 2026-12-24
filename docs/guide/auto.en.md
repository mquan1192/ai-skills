[Tiếng Việt](auto.md) · English

# Auto reminders and hooks

A page of the Q Kit [README](../../README.en.md).

When what you are doing matches a skill, Claude gets one reminder line that names the right `/<plugin>:<skill>`: a diagram gets `/q-design:diagram`, a failing test gets `/q-code:debug`, a text file just written gets `/q-write:edit`, and a few more (12 items). At most one line per turn; silence when nothing matches. Ten items are on by default, `kb-first` and `review` are off; to see or change them, say "auto status" in the chat.

## When the hooks run

Only `q-core` registers hooks. The other plugins start nothing: the router in `q-core` reads which of them are on and speaks for all of them. The hooks run the program `q` that `q-core` installed. The figure shows which hook runs at which moment of a session.

<!-- diagram made by q design diagram from h5-hooks.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "When the hooks run"
---
flowchart TD
    s1["Session start, clear, compact, fork<br/>• SessionStart<br/>• q-boot: program missing or old<br/>• router: KB status, items off"]
    s2["You send a prompt<br/>• UserPromptSubmit<br/>• router: one reminder line"]
    s3["Claude is about to call a tool<br/>• PreToolUse<br/>• q hook flow-clearguard<br/>• (clear tool only)"]
    s4["A tool has finished<br/>• PostToolUse<br/>• router: one reminder line<br/>• (Skill, Read, file writes, shell)"]
    s5["A shell command failed<br/>• PostToolUseFailure<br/>• router: one reminder line<br/>• (Bash, PowerShell)"]
    s6["A sub-agent has finished<br/>• SubagentStop<br/>• q hook flow-agentlog<br/>• (prints nothing)"]
    s1 --> s2
    s2 --> s3
    s3 --> s4
    s4 --> s5
    s5 --> s6
    s6 -.-> s2
```

| Hook | Event | What it does | Silent when |
|---|---|---|---|
| Start program `q-boot` | SessionStart (every way a session starts) | Installs the program when it is missing or old: one download, SHA-256 checked | The program is there |
| Router `q hook` | SessionStart (startup, clear, compact, fork) | One KB status line (also shown to you): index missing or out of date, new sources, open requests; one line when an auto item is off | Nothing to do and every item is on |
| Router `q hook` | UserPromptSubmit | Picks one reminder line for the prompt; no model call, the prompt is not stored | The prompt is empty or starts with `/`; you did not type it (an agent report, a message from another session, a system note); no item matches; the item already spoke in this turn |
| Router `q hook` | PostToolUse (only `Skill`, `Read`, `Bash`, `PowerShell`, `Write`, `Edit`, `NotebookEdit`) | Reminds after a document is written, code is edited or an archive is unpacked; marks design-chain steps as done | As above |
| Router `q hook` | PostToolUseFailure (`Bash`, `PowerShell`) | A test / build command just failed: names `/q-code:debug` | The command is not a test / build command |
| `q hook flow-clearguard` | PreToolUse (the desktop app's clear tool) | The set's only blocking hook: blocks a session that tries to clear another session; a session may clear only itself. A config file that exists but cannot be read counts as on | Not turned on in `.workflow/workflow.config.json` (off by default) |
| `q hook flow-agentlog` | SubagentStop | Writes one line to the agent log of `q-flow` | Always: it prints nothing |

Without the program every hook ends silently with exit code 0. On Windows a hook runs in Git Bash, or in PowerShell when Git Bash is missing. The commands inside the skills still need Git Bash.

If `.claude/settings.json` of a project still calls a reminder hook of an old folder install, doctor reports it on the `dup` line D6 ([`install.en.md`](install.en.md)).

## Auto

The router reminds Claude of the right skill. When what you are doing matches an item, Claude gets **one line** that states a fact and names the right `/<plugin>:<skill>`, for example:

```text
[qkit] This looks like a project question. /q-kb:search answers from the project KB with sources. Project rules come first.
```

The router never blocks a tool, never calls the network or a model, and never prints or stores the prompt.

It knows which plugins are present from `enabledPlugins` in the user settings, the project settings and `settings.local.json` (the nearest scope decides: `false` in the project wins over `true` in the user settings), from the plugins of your claude.ai account, and from the folder install records (`install-record.json` in `.qkb`, `.workflow`, `.design`, `.writing-style`). When two items match in one turn, the one with the smaller number is printed. Item 12 is no reminder: it brings a whole skill, next to the line.

| # | Key | Matches when | Points to | Event | Needs |
|---|---|---|---|---|---|
| 1 | `kb-first` (off by default) | The prompt asks about the project (keywords, issue IDs in `kb.config.json`) | `/q-kb:search` | UserPromptSubmit | `kb.config.json` |
| 2 | `debug` | A test / build command just exited with a non-zero code | `/q-code:debug` | PostToolUseFailure (`Bash`, `PowerShell`) | plugin `q-code` |
| 3 | `writing-prompt` | The prompt has "dịch", "翻訳", "translate", "write a report", "draft an email"… | the skill that fits: `translate`, `glossary`, `mail`, `digest`, `report`, `present`, `edit` of `q-write`, `deck`, `print` of `q-design`; silent when the words are about code or a check, unless you ask outright ("write a mail about the bug") | UserPromptSubmit | plugin `q-write` (and `q-design` for its two) |
| 4 | `figure` | The prompt has "chart", "diagram", "flowchart" (or the Vietnamese words); for a program only when asked outright ("draw a sequence diagram of …") | `/q-design:chart`, `/q-design:diagram` | UserPromptSubmit | plugin `q-design` |
| 5 | `review` (off by default) | A BD / DD file was just written; or the prompt says it goes outside (send to the customer, submit…) | `/q-review:design`, `/q-review:code`, `/q-review:doc` | PostToolUse, UserPromptSubmit | plugin `q-review` |
| 6 | `writing-file` | A `.md`, `.docx`, `.pptx` or `.xlsx` file was just written (also by a shell command that names such a path) | `/q-write:edit`; once per write | PostToolUse | plugin `q-write` |
| 7 | `code-check` | A code file was just edited | the checks of `/q-code:change`; once per edit | PostToolUse | plugin `q-code` |
| 8 | `kb-fresh` | An archive was just unpacked into a source folder | `q kb status`; you can type `/q-kb:update` | PostToolUse (Bash) | `kb.config.json` |
| 9 | `context` | The context passes the warn or strong level of `flow` (defaults 200,000 and 500,000 tokens) | `/compact`, `/clear` | UserPromptSubmit | plugin `q-flow` |
| 10 | `plugin-hint` | The project has a file of a language or framework, and the plugin for it is off | how to turn on `q-lang` or `q-stack`; once per session and plugin | UserPromptSubmit | the plugin is off |
| 11 | `lang-rules` | The project has Rust code | `q code rules rust`, `/q-code:rust`; once per session | SessionStart, PostToolUse | plugin `q-code` |
| 12 | `skill-hint` | The work touches a file that a skill of `q-lang`, `q-stack`, `/q-code:go` or `/q-code:cpp` is made for: named in the prompt or in a shell command, read or edited | the whole text of that skill, see below | UserPromptSubmit, PostToolUse | the plugin of the skill |

**Ten items are on by default.** `kb-first` and `review` named the wrong skill too often when measured, so they wait for you: `q auto on kb-first`. With no switch file, a missing key or a broken file, an item keeps its default; doctor (group `auto`) reports a broken file.

**Item 12 brings the whole skill.** With the first file of a kind the router hands Claude the text of the skill (about 1,500 to 2,000 tokens): nobody has to type it. One skill per event, in the order the files are named, the framework before the language (a `.py` file in a Django project: first `q-stack:backend`, then `q-lang:python`), at most five per context, each once. A slide file or paper page of `/q-design:deck` or `/q-design:print` does not bring `q-lang:html`: those are rules for web pages. After `/clear` or a compact the count starts again; every sub-agent has a context, hence a count, of its own. A skill that you typed yourself is not brought again. The text is read from the installed plugin; when its folder is not found, one line names the skill. A skill can also be brought by what you write: `q-review:challenge` comes with "play devil's advocate" or "red team this plan". A new skill joins by its own frontmatter ([STANDARDS.md](../maintainers/STANDARDS.md)).

**No repeat.** Each write or edit reminds once; writing another file in a later turn reminds again for that file.

**Item 10 in one project.** In `.qkit.json`, `"plugin_hint": {"enabled": false}` stops the hint for everyone in the project. `"auto_enable": true` in the same file turns the plugin on by itself: the router writes `.claude/settings.local.json` at session start, and the plugin works from the next session.

**Project writing-style settings.** The router reads the project's `.writing-style/style.config.json` for items 3 and 6. A missing or broken file, or a key of the wrong type, changes nothing. An item switched off in `qkit.auto.json` cannot be switched on again by this file.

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
2. the session is a sub-agent (item 12 still works there);
3. something in the "Needs" column is missing;
4. no item matches;
5. the item already spoke in this turn;
6. any error occurs, or the run takes more than 2 seconds.

One exception: a question about the auto part itself ("auto status", "turn off auto"…) is always answered, even when `enabled` is `false`.

**See, switch on or off.** Say "auto status" in the chat (Vietnamese "trạng thái tự động" works too). The router names `q auto status --json`, which only reads, and the command `/q-core:status`, which you can type to see how to change an item. A hook never changes the switches. The commands:

```text
q auto status [--json]
q auto on  <key | all> [--scope user|project] [--json]
q auto off <key | all> [--scope user|project] [--json]
```

`q auto on all` turns every item on, the two that are off by default too.

The scope defaults to `user`. The project scope writes a file that everyone in the project shares.

**Switch file** `qkit.auto.json` (the old name `ai-skills.auto.json` is still read while the new file does not exist), two scopes: user (`~/.claude/qkit.auto.json`, or the `CLAUDE_CONFIG_DIR` folder) and project (`<project>/.claude/qkit.auto.json`). An item runs when no scope says `false` (off wins).

```json
{ "schema": 1, "enabled": true, "session_line": true,
  "items": { "kb-first": true, "debug": true, "writing-prompt": true, "figure": true,
             "review": true, "writing-file": true, "code-check": true, "kb-fresh": true,
             "context": true, "plugin-hint": true, "lang-rules": true, "skill-hint": true },
  "chains": { "design": true } }
```

**Session-start line.** At SessionStart (startup, clear, compact, fork), the line `[qkit] auto: n / 12 items on (off: …) · view / change: the user asks "auto status"` (Vietnamese and Japanese in those sessions) appears only when an item is switched off. The KB status line at session start does not follow the `kb-fresh` switch.

**Run state** lives outside the project: `<Claude folder>/qkit/state/<hash of the project path>.json`, the last 50 sessions. The file holds item keys, times, session ids, the names of present plugins, the skills brought to each context (with the ids of sub-agents) and the turn counters; never a prompt. Set the variable `AI_SKILLS_STATE_DIR` to change this folder (use it for test runs, so nothing is written to the real Claude folder).

**The 10-step design chain.** When the prompt asks to write a design document ("write the detailed design", "viết DD", "設計書を作成"; not a review, a translation or a figure) and `chains.design` is on, the hook opens a chain for that session. The reminder carries the mark `design k/10` (`thiết kế k/10` in Vietnamese), names only the next step not yet done, and replaces the line of items 3 to 6 for design prompts and for files written. A step is done when the hook sees the matching skill called or the matching file written; a step whose condition is missing is skipped. The chain closes at the end of the session, after `/clear`, or after 10 turns with no design work; a compact keeps it.

<!-- diagram made by q design diagram from h9-design-chain.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "The 10-step design chain"
---
flowchart TD
    start(["Prompt is about design"])
    s12["Steps 1–2: prepare<br/>• 1 /q-kb:search · kb.config.json exists<br/>• 2 /q-write:edit · before a document"]
    s36["Steps 3–6: figures, UI<br/>• 3 /q-design:diagram<br/>• 4 /q-design:chart · a CSV file<br/>• 5 /q-design:web · there is a UI<br/>• 6 /q-design:print · print / PDF"]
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
| 4 | Chart the numbers: `/q-design:chart` | a CSV file exists |
| 5 | Design and check the UI: `/q-design:web` | there is a UI |
| 6 | Print / PDF version: `/q-design:print` | a UI and print / PDF |
| 7 | Light check of the BD / DD just written: `/q-review:design` (`light` level) | a document was just written |
| 8 | Self-check the wording: `/q-write:edit` | a file was just written |
| 9 | Update the DD of the module whose code was just edited | code edited, a module ↔ DD table exists |
| 10 | Full check: `/q-review:design` | about to go outside |

**Known limits.**

- Sending the same prompt again within 10 seconds does not remind again, and the turn counter does not go up. A repeated SessionStart (same session, same source) within 10 seconds does not remind again either.
- Item 2 uses Claude Code's PostToolUseFailure event; on a Claude Code version without it, item 2 does not run.
- A folder install has no router of its own: it writes only the KB status line and the clear guard. The other reminders need the plugin `q-core`.
- PostToolUse also runs for `Read`, which the design chain and item 12 need. The cost is one process per `Read`.
- On macOS and Linux arm64 the hooks of 4.0 do nothing: there is no program for these systems.
- Items 3 to 5 go by words, not by meaning. On new requests that nobody had seen (24/12/2026, three languages), `writing-prompt` named a fitting skill in 26 of 27 lines and `figure` in 6 of 6; on a set where half of the requests mislead on purpose, in 27 of 36 and 20 of 22. `review` was right in 6 of 9, `kb-first` in about a quarter. Many fitting requests get no line; Claude then chooses by the skill descriptions.
- Item 12: a skill names more pages under `references/`. They lie outside the project, so Claude Code may ask you before Claude reads one; without a yes Claude works from the text of the skill.
- Item 12 in a real run (24/12/2026, 14 coding tasks, one run each, Claude Sonnet, Linux, judged blind): 58 of 58 criteria met with the item on, 51 of 58 with it off. The criteria come from the rules of the same skills. Not measured yet: the time per hook on Windows.
