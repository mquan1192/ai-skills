[Tiếng Việt](README.md) · English

# ai-skills: six skill plugins for Claude Code, alone or together

Version 2.3.1 · Apache 2.0 licence · 6 plugins · 18 skills · Repository on GitHub: `mquan1192/ai-skills`

## ⏱️ Summary in 2–3 minutes

**ai-skills** is 6 skill plugins for Claude Code. Each plugin teaches Claude one kind of work through a process with checks: project knowledge lookup, code changes by card, writing and translation, design, review, disciplined coding. Each plugin runs on its own (`solo` mode, the default); install several and they use each other where it helps, nothing requires it. A dashed arrow in the figure is such a link: the plugin above hands one step to the plugin below when that plugin is there, and does the step itself when it is not.

![Six plugins in one Claude Code session, one colour per plugin; dashed arrows are links between plugins](docs/img/h1-plugins.en.svg)

### 🧭 What you need, which plugin

| You want to | Plugin | Try |
|---|---|---|
| Ask about the project and get an answer with sources | 📚 `kb` | `/kb:search what is the default port?` |
| Change code with tests and a review, no git needed | 🔄 `flow` | `/flow:card new fix-greeting` |
| Write and translate Vietnamese – English – Japanese without wrong numbers | ✍️ `writing-style` | `/writing-style:check translate` + "translate this mail into Japanese for a partner company" |
| Draw diagrams and charts, build a UI, export a PDF report | 🎨 `design` | `/design:diagram flow the account sign-up process, export svg` |
| Review a design document or a code change | 🔍 `review` | `/review:design basic.md detail.md` |
| Find the cause of a bug | 🛠️ `code` | `/code:debug test_total gives a wrong total when the cart is empty` |

No commands to remember: when what you are doing matches a skill, Claude gets one reminder line that names the right command (9 items, all on by default). At most one line per turn; silence when nothing matches. To see or switch them off, say "auto status" in the chat.

### Why try it

| Point | In detail |
|---|---|
| Small context cost | All 6 plugins always load only 3,949 description characters (cap 4,000); the rest loads when used |
| No downloads, no network | Python standard library only; each plugin lists the SHA-256 of every file |
| Three languages | Skill descriptions in Vietnamese and English with Japanese keywords; reminders in Vietnamese, English, Japanese |
| Safe install and removal | The installer dry-runs first and backs up before it writes; `doctor` checks an install by reading only |

Not yet: Claude Code only; no skill that creates docx / pdf / pptx / xlsx files. Comparison with three public skill sets: [`docs/guide/compare.en.md`](docs/guide/compare.en.md).

## 🧭 One turn of work

<!-- diagram made by diagram.py from h6-turn.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "One turn of work"
---
sequenceDiagram
    participant you as You
    participant cc as Claude Code
    participant hook as Hook auto.py
    participant skill as Skill (SKILL.md)
    participant script as Python script
    you->>cc: type a prompt
    cc->>hook: UserPromptSubmit
    Note over hook: no item matches: silence
    hook-->>cc: at most 1 line /plugin:skill
    cc->>skill: load the SKILL.md body
    cc->>script: run the skill's script
    script-->>cc: result, exit code
    cc-->>you: answer with the check results
```

1. You send a prompt. The `auto.py` hook looks at the 9 items of the plugins that are present and gives Claude at most one line that names `/<plugin>:<skill>`; it calls no model and does not store the prompt.
2. Claude calls the skill: it picks one from the descriptions, or you type the command. Only now does the `SKILL.md` body load; `references/` load only when a step needs them.
3. The skill runs scripts for what a machine can check, for example `fact_check.py` compares numbers, dates and IDs of a source and its translation.
4. Claude answers with the check results. After a tool has run, the hook may point to the next step: the self-check gate after a document file is written, the `/code:change` checklist after code is edited, `/code:debug` after a failed test command.

## 📦 Install and check

1. Unzip `ai-skills-v2.3.1.zip` into a fixed folder, then in Claude Code type: `/plugin marketplace add <that folder>` (from GitHub: `/plugin marketplace add mquan1192/ai-skills`)
2. Install the plugin you need, for example: `/plugin install writing-style@ai-skills`

No plugin support on your machine: install by folder copy, as the figure shows; a Windows x64 machine without Python uses `ai-skills-v2.3.1-portable.zip`. Step by step: [`docs/guide/install.en.md`](docs/guide/install.en.md). Upgrading from an older version (skill names change in 2.3): [`UPGRADING.en.md`](UPGRADING.en.md).

<!-- diagram made by diagram.py from h2-install.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "Pick an install route"
---
flowchart TD
    q1{"Plugins available?"}
    mk["/plugin marketplace add"]
    inst["/plugin install #lt;plugin#gt;@ai-skills"]
    q2{"Python on the machine?"}
    setup["setup/install.py<br/>• dry run<br/>• then --apply"]
    port["install-all.cmd (portable)<br/>• dry run<br/>• then --apply"]
    check(["New session: type / find skill"])
    q1 -->|"yes"| mk
    mk --> inst
    q1 -->|"no"| q2
    q2 -->|"yes"| setup
    q2 -->|"no"| port
    inst --> check
    setup --> check
    port --> check
```

Requirements:

| Part | Needs |
|---|---|
| Python | 3.8 or later for the hooks, the installers and the scripts of `flow`, `writing-style`, `design`, `review` and `code`; `kb` needs 3.10 or later with SQLite FTS5. A Windows x64 machine without Python: use the portable package |
| bash (for the hooks) | macOS, Linux: built in. Windows: Git for Windows (Git Bash) |
| PowerShell | Not needed (from 2.1) |
| Admin rights, network | Not needed |

### ✅ Check that it works

- [ ] Open a new session, type `/` and find the plugin's skill name (for example `writing-style:check`).
- [ ] Follow "Check that it works" in the plugin README: it says what you will see.
- [ ] A hook stays silent and you do not know why: run `python -I -B <plugin>/lib/aiskills/doctor.py --root .`; the last line is `doctor: OK`, `doctor: WARN (n)` or `doctor: FAIL (n)`.

## 🧩 The six plugins

Legend: ⚡ the skill runs on its own when the task matches · ⌨️ only when you type the command · "Reminds when": items of the `auto.py` hook.

**📚 `kb`: project knowledge** · [plugin README](plugins/kb/README.en.md)
- Does: answers project questions from a knowledge base (KB), always with sources; keeps the KB in line with the source documents
- Skills: ⚡ `search`, `index` · ⌨️ `update`, `request`
- Reminds when: the prompt asks about the project; an archive was just unpacked into a source folder (needs `kb.config.json`)
- Writes to: the project's `.qkb/`
- Install: plugin or `setup/install.py`; Python 3.10 with SQLite FTS5

**🔄 `flow`: card workflow** · [plugin README](plugins/flow/README.en.md)
- Does: splits work into cards with a scope, automatic checks, review and a controlled release
- Skills: ⚡ `card` · ⌨️ `team`, `lead`
- Reminds when: the context passes a level (defaults 200,000 and 500,000 tokens)
- Writes to: the project's `.workflow/`
- Install: plugin or `setup/install.py`

**✍️ `writing-style`: style and translation** · [plugin README](plugins/writing-style/README.en.md)
- Does: writes and translates Vietnamese, English and Japanese in one clear, short style; summaries, document comparison, meeting minutes
- Skills: ⚡ `check`, `digest`
- Reminds when: the prompt asks for a translation, a report, a summary; a document file (`.md`, `.docx`…) was just written
- Writes to: nothing in the project except the files you ask for
- Install: plugin, or copy the skill folders

**🎨 `design`: design** · [plugin README](plugins/design/README.en.md)
- Does: web UI, printed reports and PDF, charts from CSV / Excel, diagrams as SVG, draw.io, Mermaid
- Skills: ⚡ `web`, `report`, `chart`, `diagram`
- Reminds when: the prompt asks for a chart or a diagram; the 10-step design chain
- Writes to: the project's `.design/`
- Install: plugin or `setup/install.py`

**🔍 `review`: read-only review** · [plugin README](plugins/review/README.en.md)
- Does: reviews design documents, and one code change against the project rules and the card / ticket requirements; findings with severity and a fix
- Skills: ⚡ `design`, `code`
- Reminds when: a BD / DD file was just written; the prompt says the work goes outside
- Writes to: one report file; never edits the documents or code under review
- Install: plugin only

**🛠️ `code`: discipline when working on code** · [plugin README](plugins/code/README.en.md)
- Does: finds a bug's cause with evidence, makes small checked changes, builds scripts for repeated tasks
- Skills: ⚡ `debug`, `change` · ⌨️ `script`
- Reminds when: a test / build command just failed; a code file was just edited
- Writes to: only the code and scripts you ask for (`script` writes only with `--apply`)
- Install: plugin only

## 🔬 Inside

A session always loads only the short description of each skill; the rest loads when needed, so all 6 plugins together cost little context.

![Progressive disclosure in three layers: skill descriptions always loaded (3,949 / 4,000 characters), the SKILL.md body when the skill is called, references/ when a step needs them](docs/img/h7-layers.en.svg)

| Part | What it does | Details |
|---|---|---|
| 🪝 Hooks | One reminder line per turn, or block one dangerous action; always exit 0, never stop the session | [`auto.en.md`](docs/guide/auto.en.md) |
| 📜 Scripts | Python standard library only, no network; check what a machine can check | [`internals.en.md`](docs/guide/internals.en.md) |
| 📦 Installer | Dry run first; back up, then write; a failure part way rolls back | [`install.en.md`](docs/guide/install.en.md) |
| 🩺 doctor | Read-only check: Python, hooks, installs, double installs, old skill names | [`install.en.md`](docs/guide/install.en.md) |
| ✅ Checks | `tools/check.py` runs every check of the repository before a commit | [`CONTRIBUTING.en.md`](CONTRIBUTING.en.md) |

## ⚠️ Known limits

- The hooks need `bash` (Git Bash on Windows) and Python; without them skills and commands still work, only the automatic reminders are lost.
- Only a plugin install has the Auto part; the folder installers still register the 2.2 reminder hooks.
- `code` and `review` install only as plugins; `writing-style` has no folder installer yet.
- The `debug` reminder needs Claude Code's PostToolUseFailure event; tried on 2.1.337.
- The reminders have not been measured again with a model after the last change.

## Read next

| You need | Page |
|---|---|
| The 9 auto items, rules of silence, on / off; when the hooks run | [`docs/guide/auto.en.md`](docs/guide/auto.en.md) |
| Installers, doctor, portable package, hooks on Windows | [`docs/guide/install.en.md`](docs/guide/install.en.md) |
| Upgrade from an older version, skill names changed in 2.3 | [`UPGRADING.en.md`](UPGRADING.en.md) |
| Technology inside, context cost, shared configuration | [`docs/guide/internals.en.md`](docs/guide/internals.en.md) |
| Comparison with three public skill sets | [`docs/guide/compare.en.md`](docs/guide/compare.en.md) |
| Repository layout, checks before a commit, contributing | [`CONTRIBUTING.en.md`](CONTRIBUTING.en.md) |
| Changes by version; rules for maintainers | [`CHANGELOG.md`](CHANGELOG.md), [`CLAUDE.md`](CLAUDE.md) |

### License

Apache License 2.0, full text in `LICENSE`.

Copyright 2026 ai-skills contributors
