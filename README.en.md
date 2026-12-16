[Tiếng Việt](README.md) · English

# Q Kit: 11 Claude Code plugins that work alone or together

Version 3.1.0 · Apache 2.0 licence · 11 plugins · 49 skills · marketplace `qkit` (old name: `ai-skills`)

> **Does the project already have ai-skills 2.x or Q Kit 3.0.1?** Claude: read [`UPGRADE-WITH-CLAUDE.en.md`](UPGRADE-WITH-CLAUDE.en.md) before you install or change anything, then follow the steps there.

## ⏱️ Summary in 2–3 minutes

**Q Kit** teaches Claude Code to do one kind of work at a time, following a process with machine checks: look up project knowledge, change code through a card, write and translate Vietnamese, English and Japanese, design, review, and code with discipline. Each plugin works alone; install several and they use each other. The `q-core` plugin sits in the middle: one router takes every hook event and suggests the right command.

![Q Kit: 11 plugins in three groups: core, everyday work, off by default; dashed lines are links between plugins](docs/img/h1-plugins.en.svg)

### 🧭 What you need, which plugin

| You want to | Plugin | Try |
|---|---|---|
| 📚 Ask about the project and get a sourced answer | `q-kb` | `/q-kb:search what is the default port?` |
| 🔄 Change code with tests and a second look, no git needed | `q-flow` | `/q-flow:card new fix-greeting` |
| ✍️ Write, translate, check mails without breaking facts | `q-write` | `/q-write:translate` + "translate this mail into Japanese" |
| 🎨 Draw diagrams and charts, build slides, print to PDF | `q-design` | `/q-design:diagram flow sign-up process, as svg` |
| 🔍 Review a design, a report or a code change | `q-review` | `/q-review:doc monthly-report.md` |
| 🛠️ Debug an unknown cause, make code faster | `q-code` | `/q-code:debug test_total is wrong for an empty cart` |
| 🧩 Create, check, test and pack a skill | `q-lab` | `/q-lab:lint plugins/demo` |

No commands to remember: when your work matches a skill, Claude gets one reminder line with the right command; at most one line per turn, silence when nothing matches. See which items are on: `/q-core:status`.

### Why try it

| Point | In detail |
|---|---|
| ⚡ Faster hooks | One process per event instead of six: 1,407.8 → 332.8 ms (median of 20 runs, one machine) |
| 📏 Less context | Always-loaded descriptions of the 12 older skills: 3,607 → 2,699 characters; whole set 4,908 / cap 5,000; the 28 typed-only skills cost nothing |
| 🔒 No network calls | Scripts use the standard library only; PDF printing and video frames use the installed browser with the network blocked |
| ✅ Checks with proof | Every checker is broken on purpose once (red proof) before it is trusted |

## 🧭 One turn of work

![The q-core router: a Claude Code event, one router process reads state and rules, prints one reminder line on a match, stays silent on no match or an error](docs/img/h11-router.en.svg)

1. At session start each plugin only writes its name into the state file and stays silent.
2. On every prompt and every tool use the `q-core` router reads the enabled plugins and `auto.rules.json`, then gives Claude at most one `/q-plugin:skill` line. The router calls no model, stores no prompt and blocks nothing.
3. Claude loads the body of that skill's `SKILL.md`; `references/` load only when a step needs them.
4. The skill runs scripts for what a machine can check (for example `fact_check.py` compares numbers, dates and IDs between source and translation) and answers with the check results.

## 📦 Install, upgrade, roll back

**New install**

1. Unzip the 3.1.0 zip into a fixed folder and type `/plugin marketplace add <that folder>` in Claude Code.
2. Install the core plugin, then the plugins you need: `/plugin install q-core@qkit`, `/plugin install q-write@qkit`…
3. Open a new session and type `/q-core:doctor`.

No plugin support on the machine: copy the folders with `setup/install.py` (dry run first, writes with `--apply`). Step by step: [`docs/guide/install.en.md`](docs/guide/install.en.md).

**Upgrade to 3.1.0**: straight from 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0 and 3.0.1; not straight from version 1, 2.0.x or 3.0.0. Easiest: open Claude Code in the project and paste the sentence in [`UPGRADE-WITH-CLAUDE.en.md`](UPGRADE-WITH-CLAUDE.en.md) (Claude does a dry run, tells you what will change, waits for your yes, then upgrades). By hand: `tools/install/upgrade.ps1 -Target <project>` (dry run; add `-Apply` to write; `-Rollback` to go back). The 2.x aliases are gone in 3.1.0. 2.x and 3.0 names:

| 2.x name | 3.0 name |
|---|---|
| `kb`, `flow`, `review`, `code` | `q-kb`, `q-flow`, `q-review`, `q-code` |
| `writing-style` · `/writing-style:check` | `q-write` · `/q-write:edit` |
| `design` · `/design:report` | `q-design` · `/q-design:print` |
| `/writing-style:check translate` | `/q-write:translate` |

Settings keys change from `<plugin>@ai-skills` to `q-<plugin>@qkit`.

State names change in 3.1.0 (the install script renames the files in the project; an old name is still read while the new file does not exist):

| Old name | New name |
|---|---|
| `ai-skills.auto.json` | `qkit.auto.json` |
| `.ai-skills.json` | `.qkit.json` |
| `ai-skills/state/` | `qkit/state/` |
| reminder line `[ai-skills]` | `[qkit]` |

Full guide: [`UPGRADING.en.md`](UPGRADING.en.md).

**Roll back**: the folder installer backs up before it writes and prints the undo command; `setup/install.py --target <project> --list-backups` lists backups, `--rollback <stamp>` restores one. Script or `claude plugin` install: `tools\install\upgrade.ps1 -Target <project> -Rollback` (dry run), then add `-Apply`. Do not remove the marketplace by hand: that deletes the plugins' data.

| Part | Needs |
|---|---|
| Python | 3.8 or newer; `q-kb` needs 3.10 with SQLite FTS5 |
| bash for hooks | Built in on macOS and Linux; Git Bash on Windows |
| Edge or Chrome | Only for `deck`, `print`, `q-video` |
| ffmpeg, Node.js, Go, Rust | Only for the off-by-default plugins and skills that use them |
| Admin rights, network | Not needed |

### ✅ Checks you can run

- [ ] `/q-core:doctor` shows no `FAIL` line.
- [ ] `/q-core:help` lists the plugins you installed.
- [ ] Run the "Checks" section in the README of each plugin.

## 🧩 The 11 plugins

Legend: ⚡ Claude calls it when the work matches · ⌨️ runs only when you type it.

| Plugin | What it does | Skills |
|---|---|---|
| ⚙️ [`q-core`](plugins/q-core/README.en.md) | Shared hook router, setup, install health check | ⌨️ `help`, `setup`, `doctor`, `status` |
| 📚 [`q-kb`](plugins/q-kb/README.en.md) | Project knowledge, answers with sources | ⚡ `search`, `index` · ⌨️ `update`, `request` |
| 🔄 [`q-flow`](plugins/q-flow/README.en.md) | Cards: gate, freeze, review, release | ⚡ `card` · ⌨️ `lead`, `team` |
| ✍️ [`q-write`](plugins/q-write/README.en.md) | Writing, translation, mail, terms, reports, talks | ⚡ `edit`, `translate`, `mail`, `glossary`, `report`, `present`, `digest` |
| 🎨 [`q-design`](plugins/q-design/README.en.md) | Web UI, slides, print pages, charts, diagrams | ⚡ `web`, `deck`, `print`, `chart`, `diagram`, `liquid-glass` (when you name the effect) · ⌨️ `extract` |
| 🔍 [`q-review`](plugins/q-review/README.en.md) | Read-only review: design, code, documents | ⚡ `design`, `code`, `doc` |
| 🛠️ [`q-code`](plugins/q-code/README.en.md) | Debugging, small checked changes, performance | ⚡ `change`, `debug` · ⌨️ `perf`, `script`, `rust`, `go`, `port` |
| 🧱 [`q-lab`](plugins/q-lab/README.en.md) | Skill workshop | ⌨️ `new`, `lint`, `eval`, `import`, `pack` |
| 🔬 [`q-research`](plugins/q-research/README.en.md) · off | Research documents and the web, compare, brief | ⌨️ `docs`, `web`, `compare`, `brief` |
| ⚡ [`q-motion`](plugins/q-motion/README.en.md) · off | GSAP motion with a linter | ⌨️ `gsap` |
| 📦 [`q-video`](plugins/q-video/README.en.md) · off | Video from HTML scenes: script, cut, subtitles, render | ⌨️ `script`, `cut`, `subtitle`, `render` |

![Stacked bar chart: skills per plugin, split into model-invoked and typed-only skills](docs/img/h12-skills.en.svg)

## ⚙️ How it works inside

| Technology | Where |
|---|---|
| 🐍 Python standard library | Hooks, installers, every checking script; nothing to install |
| 🐹 Go standard library | `q.exe`: an optional router with the same decision as `auto.py`, without starting Python; from 3.0.1 Go runs first on Windows and Python is the fallback; `q.exe` is not in the repository, build it with `plugins/q-core/go/build.ps1`, check it with `--selftest` |
| 🌐 Installed Edge / Chrome, headless | PDF printing (`deck`, `print`), frame capture for video (`q-video`) |
| 🎬 ffmpeg | Joins frames into a video (`q-video`) |
| 🟩 Node.js | Only `extract` and the real-browser test of `gsap`; the `gsap` linter is Python |
| 🗄️ SQLite FTS5 | Search index of `q-kb` |

The hard parts (source files in brackets):

| Technique | How |
|---|---|
| 🪝 One-process router | Plugins only register at session start; `q-core` takes every event and stays silent, exit 0, on any error or after 2 seconds (`shared/aiskills/auto.py`, `plugins/q-core/go/main.go`) |
| 🧪 Red proof by mutation | Tests break the input or the checker on purpose; a checker is trusted only after it reports FAIL (`tests/red_proof_*.py`) |
| 🔒 Private-word scan | Scans folders, zips, Office files and git history; prints `term#n`, never the word itself (`tools/scan_terms.py`) |
| 🌐 Rendering without network | The browser runs with DNS mapped to "not found" and an unusable proxy; HTML that loads from the network stops the run, nothing written (`html_to_pdf.py`, `deck_pdf.py`) |
| 📏 Description budget | Character caps: 600 per skill, 1,800 per plugin, 5,000 for the whole set; plugin cap 12, skill cap 50; typed-only skills do not count (`tools/budget_check.py`, `tools/budget.json`) |
| 📦 Install with undo | Dry run by default, backup before writing, `--rollback <stamp>` (`shared/aiskills/installer_core.py`) |
| 🧭 Aliases for old names | `shared/rename-map.json` only gains rows, each with `since` and `remove_in`; redirect skills remain only for version 1; the 2.x aliases went in 3.1.0 (`tools/rename_map_check.py`) |

Measurements, charts and shared settings: [`docs/guide/internals.en.md`](docs/guide/internals.en.md).

## ⚠️ Known limits

- Hooks need `bash` (Git Bash on Windows) and Python; without them skills still run, only the reminder lines are missing.
- Without `q-core` there are no reminder lines; `doctor` answers `WARN`.
- Hook timings compare runs on one machine; the 2.4 figures may be lower than real.
- No browser: `deck`, `print` and `q-video` stop with exit code 3 and one line of help.
- Claude Code only.

## Read next

| You need | Page |
|---|---|
| Reminder lines, silence rules, on / off | [`docs/guide/auto.en.md`](docs/guide/auto.en.md) |
| Installer, doctor, portable bundle, hooks on Windows | [`docs/guide/install.en.md`](docs/guide/install.en.md) |
| Upgrade, old and new names | [`UPGRADING.en.md`](UPGRADING.en.md) |
| Technology inside, measurements, context cost | [`docs/guide/internals.en.md`](docs/guide/internals.en.md) |
| Comparison with public skill sets | [`docs/guide/compare.en.md`](docs/guide/compare.en.md) |
| Repository layout, checks before a commit, contributing | [`CONTRIBUTING.en.md`](CONTRIBUTING.en.md) |
| Changes by version | [`CHANGELOG.md`](CHANGELOG.md) |

### Licence

Apache License 2.0, full text in the `LICENSE` file.

Copyright 2026 ai-skills contributors
