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
| 📏 Description budget | Character caps: 600 per skill, 1,800 per plugin, 5,200 for the whole set; at most 14 plugins and 72 skills; only the descriptions of model-invoked skills count in the character caps (`tools/budget.json`) |
| 📦 Install with undo | Dry run by default, backup before writing, `q setup rollback` (`rust/crates/qsetup`) |
| 🧭 Aliases for old names | `shared/rename-map.json` holds every old name with its new one; doctor uses it to report old names in a project |

## Context cost

The descriptions of automatic skills and the rules in `CLAUDE.md` are loaded into every session, even when unused. With all plugins on this is 5,175 description characters (cap 5,200) and 561 rule characters (cap 1,600). The rules are written only by the folder install and by the installers that you run. A plugin that is off costs nothing. Typed-only skills and skills that the router brings do not count here; one that the router brings costs about 1,500 to 2,000 tokens when it arrives, at most three per context.

| Plugin | Skill descriptions | `CLAUDE.md` rules | Total |
|---|---:|---:|---:|
| `q-write` | 1,631 | 284 | 1,915 |
| `q-design` | 1,284 | 0 | 1,284 |
| `q-code` | 707 | 0 | 707 |
| `q-review` | 773 | 0 | 773 |
| `q-flow` | 296 | 277 | 573 |
| `q-kb` | 484 | 0 | 484 |
| `q-core` and the six optional plugins | 0 | 0 | 0 |

Measured with `qdev budget-check` on 2026-12-24.

## Hook time

One reminder takes about 14 ms on a Linux machine, from the start of the shell to the end of the program: `UserPromptSubmit` with a match, 20 runs, median 13.5 ms, 2026-12-22. The program alone takes 11.5 ms. Windows has not been measured with 4.0.

## Shared configuration

An optional `.qkit.json` file in the project root applies to every plugin (the old name `.ai-skills.json` is still read while the new file does not exist). Read order: the plugin's own config → `.qkit.json` → defaults.

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo`: one session does everything. `multi` (old name `team`, the installer converts it): several sessions without roles take tasks through `/q-flow:tasks` |
| `language` | `auto` | Language of answers and reminders; `auto` follows the language you write in, Vietnamese when unclear |
| `approver` | `user` | Who approves the risky steps |

A fixed line missing in the chosen language falls back in the order Vietnamese → English → Japanese.
