[Tiếng Việt](internals.md) · English

# Inside: technology, context cost, configuration

A page of the Q Kit [README](../../README.en.md).

## Technology inside

| Part | What it does | Where |
|---|---|---|
| One program, `q` | Hooks, installer, doctor and every command that a skill calls are one Rust program. It needs no Python and no other program for these; SQLite is built in. Some skills use what the machine already has, for example Edge or Chrome for PDF | `rust/crates/` |
| Start program | A plugin holds no program file. At session start `q-boot` downloads the one file for this system, compares its SHA-256 with the list in the plugin and puts it into `bin/`. Details: [`install.en.md`](install.en.md) | `plugins/q-core/boot/` |
| Claude Code hooks | Claude Code starts `q` at set moments (session start, prompt sent, before / after a tool). A hook only prints a reminder line, brings the text of a skill or, when the project turned it on, blocks one dangerous action | `plugins/q-core/hooks/hooks.json` |
| Progressive disclosure | A session always loads only the short description of each skill. The `SKILL.md` body loads when the skill is called; `references/` load only when a step needs them. The budget is checked: description ≤ 600 characters, body target 150 lines / 6 KB, each `references/` file ≤ 8 KB | `tools/budget.json` |
| String tables | Every fixed line (hook lines, installer messages) lives in a table per language; a missing line falls back Vietnamese → English → Japanese | `rust/crates/<crate>/src/data/` |
| `MANIFEST.json` (SHA-256) | Each plugin lists the SHA-256 of every file. The installer stops when a file it needs differs | `plugins/<plugin>/MANIFEST.json` |
| Installer with rollback | Dry run first; back up, then write; never overwrite a file the user changed (three-way SHA-256 check); a failure part way rolls back byte for byte | `rust/crates/qsetup` |
| doctor | Read-only check: program file, configuration, folder installs, links between plugins, double installs | `rust/crates/qhook/src/doctor.rs` |
| `qdev check` | One command that runs every check of the repository before a commit; for maintainers only | `rust/crates/qdev` |

## Plugins and skills

![Q Kit: 13 plugins in three groups: core, everyday work, off by default; dashed lines are links between plugins](../img/h1-plugins.en.svg)

![Stacked bar chart: skills per plugin, split into model-invoked skills, skills brought by a file or word, and typed-only skills](../img/h12-skills.en.svg)

## The hard parts

Source files in brackets.

| Technique | How |
|---|---|
| 🪝 One-process router | One process per event answers for all plugins; it reads the enabled plugins itself and stays silent, exit 0, on any error or after 2 seconds (`rust/crates/qhook/src/router.rs`) |
| 🪝 One hook line for two shells | Each hook command is one line that `sh` and PowerShell both run; a missing program ends silently (`plugins/q-core/hooks/hooks.json`) |
| 🔒 Checked download | The SHA-256 comes from the plugin, not from the download site; a file that differs is never installed, and the old program stays (`plugins/q-core/boot/q-boot.sh`) |
| 🔒 Private-word scan | Scans folders, zips, Office files, programs and git history; prints `term#n`, never the word itself (`rust/crates/qdev/src/scan_terms.rs`) |
| 🌐 Rendering without network | The browser runs with DNS mapped to "not found" and an unusable proxy; HTML that loads from the network stops the run, nothing written (`rust/crates/qdesign/src/html_to_pdf.rs`, `deck_pdf.rs`) |
| 📏 Description budget | Character caps: 600 per skill, 1,800 per plugin, 5,200 for the whole set; at most 14 plugins and 73 skills; only the descriptions of model-invoked skills count in the character caps (`tools/budget.json`) |
| 📦 Install with undo | Dry run by default, backup before writing, `q setup rollback` (`rust/crates/qsetup`) |
| 🧭 Aliases for old names | `shared/rename-map.json` holds every old name with its new one; doctor uses it to report old names in a project |

## Context cost

The descriptions of automatic skills and the rules in `CLAUDE.md` are loaded into every session, even when unused. With all plugins on this is 5,189 description characters (cap 5,200) and 900 rule characters (cap 1,600). The rules are written only by the installers that you run (`q setup`). A plugin that is off costs nothing. Typed-only skills and skills that the router brings do not count here; one that the router brings costs about 1,500 to 2,000 tokens when it arrives, at most five per context.

| Plugin | Skill descriptions | `CLAUDE.md` rules | Total |
|---|---:|---:|---:|
| `q-write` | 1,800 | 284 | 2,084 |
| `q-design` | 1,092 | 0 | 1,092 |
| `q-code` | 707 | 0 | 707 |
| `q-review` | 773 | 0 | 773 |
| `q-flow` | 296 | 277 | 573 |
| `q-kb` | 521 | 0 | 521 |
| `q-core` | 0 | 339 | 339 |
| `q-lang`, `q-stack` and the four optional plugins | 0 | 0 | 0 |

Measured with `qdev budget-check` on 2027-01-01.

## Hook time

One reminder takes about 14 ms on a Linux machine, from the start of the shell to the end of the program: `UserPromptSubmit` with a match, 20 runs, median 13.5 ms, 2026-12-22. The program alone takes 11.5 ms. Not measured on Windows.

## Measurements of the router

Measured on 2026-12-24 on requests and tasks written for this purpose. "Everyday requests" are close to real ones; in the "hard set" half of the requests mislead on purpose. An item with fewer than 90 % right lines on everyday requests is off by default; `review` is judged on both sets because it gave few lines.

| Item | Lines that named the right skill, everyday requests | Hard set | Default |
|---|---|---|---|
| `writing-prompt` | 26 of 27 | 27 of 36 | on |
| `figure` | 6 of 6 | 20 of 22 | on |
| `debug` | 16 of 16; 14 of 30 failed test or build commands got no line | | on |
| `code-check` | two sets: 45 of 45 and 11 of 12 | | on |
| `writing-file` | two sets: 20 of 22 and 11 of 17; without `.html` files, counted again on the same sets: 20 of 20 and 11 of 13 | | on |
| `review` | 2 of 2 | 4 of 7 | off |
| `kb-first` | 6 of 17 | project with a KB: about 10 to 13 of 45 | off |

- About 64 of 220 everyday requests fit a skill and got no line.
- **Router on and off**, 25 requests, one run each: Claude opened the right skill in 14 of 16 cases with it and in 11 of 16 without. When the line named the wrong skill (9 requests), Claude never opened that skill, but it opened the right one in 0 of 9 cases, against 2 of 9 without the router.
- **Item 12 on coding tasks**: 14 tasks, one run with it and one without, Claude Sonnet, Linux, judged by one other model that did not know which run was which (15 tasks were run; one was dropped because the run without the item could not write its file). 58 of 58 criteria met with the item on, 51 of 58 with it off; over all 15 tasks the runs with it used about 14 % more tokens. For a file that Claude creates, the skill of its language usually comes after the first write. The criteria come from the rules of the same skills, which favours the runs with it on, and there is one run on each side.
- **Five skills instead of three**: replayed on 12 typical projects, the limit of three left 9 tasks without the skill for at least one kind of file, the limit of five left none. No better code was measured: two tasks with many kinds of files, two runs each, met 36 of 36 criteria with the limit of three and 35 of 36 with five.
- **`challenge`**: of 120 requests, 60 really asked for objections; the router saw 5 of them and took none by mistake. For the others type the command. Eight requests written to mislead ("stop playing devil's advocate") all brought the text of the skill, about 5,200 characters; Claude did what was asked in all eight.

## Shared configuration

An optional `.qkit.json` file in the project root applies to every plugin (the old name `.ai-skills.json` is still read while the new file does not exist). Read order: the plugin's own config → `.qkit.json` → defaults.

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo`: one session does everything. `multi` (old name `team`, the installer converts it): several sessions without roles take tasks through `/q-flow:tasks` |
| `language` | `auto` | Language of answers and reminders; `auto` follows the language you write in, Vietnamese when unclear |
| `approver` | `user` | Who approves the risky steps |

A fixed line missing in the chosen language falls back in the order Vietnamese → English → Japanese.
