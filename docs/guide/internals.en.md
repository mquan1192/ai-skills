[Tiếng Việt](internals.md) · English

# Inside: technology, context cost, configuration

A page of the Q Kit [README](../../README.en.md).

## Technology inside

| Part | What it does | Where |
|---|---|---|
| Python, standard library only | Hooks, installers, doctor and scripts use only the modules that ship with Python. Nothing is downloaded, no network call. Only `q-design:chart` needs `openpyxl` for a native Excel chart; without it the chart is SVG | every plugin |
| Claude Code hooks | Claude Code starts a script at set moments (session start, prompt sent, before / after a tool). A hook only prints a reminder line or blocks one dangerous action; it always exits 0 and never stops the session | `plugins/<plugin>/hooks/hooks.json` |
| `run-hook.sh` | Wrapper of every hook: finds Python 3.8 or later (`$AI_SKILLS_PYTHON`, then `python3`, `python`, `py`) and runs `python -I -S -B -X utf8 <script>`. No Python: stays silent and leaves a marker for doctor | `shared/run-hook.sh` |
| Progressive disclosure | A session always loads only the short description of each skill. The `SKILL.md` body loads when the skill is called; `references/` load only when a step needs them. The budget is checked: description ≤ 600 characters, body target 150 lines / 6 KB, each `references/` file ≤ 8 KB | `tools/budget.json` |
| String tables | Every fixed line (hook lines, installer messages) lives in `i18n/vi.json` and `i18n/en.json`; a missing line falls back Vietnamese → English → Japanese | `shared/aiskills/i18n.py` |
| One source for shared parts | Shared parts are written once in `shared/` and copied into each plugin, so each plugin stays self-contained. `check.py` fails when a copy differs from its source | `tools/sync_shared.py` |
| `MANIFEST.json` (SHA-256) | Each plugin lists the SHA-256 of every file. The installer and the packaging tool refuse to run when a file differs or an unknown file is present | `tools/build_manifest.py` |
| Installer with rollback | Dry run first; back up, then write; never overwrite a file the user changed (three-way SHA-256 check); a failure part way rolls back byte for byte | `shared/aiskills/installer_core.py` |
| doctor | Read-only check: Python, whether the hooks run, older or newer installs, stale copies, links between plugins, double installs | `shared/aiskills/doctor.py` |
| Go standard library | `q.exe`: an optional router with the same decision as `auto.py`, without starting Python; from 3.0.1 Go runs first on Windows and Python is the fallback; `q.exe` is not in the repository, build it with `build.ps1`, check it with `--selftest` | `plugins/q-core/go/` |
| SQLite FTS5 | Search index of `q-kb` | `plugins/q-kb/engine/` |
| Installed Edge / Chrome, headless | PDF printing (`deck`, `print`), frame capture for video | `q-design`, `q-video` |
| ffmpeg | Joins frames into a video | `q-video` |
| Node.js | Only `extract` and the real-browser test of `gsap`; the `gsap` linter is Python | `q-design`, `q-motion` |
| `check.py` | One command that runs every check of the repository before a commit | `tools/check.py` |

## Plugins and skills

![Q Kit: 11 plugins in three groups: core, everyday work, off by default; dashed lines are links between plugins](../img/h1-plugins.en.svg)

![Stacked bar chart: skills per plugin, split into model-invoked and typed-only skills](../img/h12-skills.en.svg)

## The hard parts

Source files in brackets.

| Technique | How |
|---|---|
| 🪝 One-process router | Plugins only register at session start; `q-core` takes every event and stays silent, exit 0, on any error or after 2 seconds (`shared/aiskills/auto.py`, `plugins/q-core/go/main.go`) |
| 🧪 Red proof by mutation | Tests break the input or the checker on purpose; a checker is trusted only after it reports FAIL (`tests/red_proof_*.py`) |
| 🔒 Private-word scan | Scans folders, zips, Office files and git history; prints `term#n`, never the word itself (`tools/scan_terms.py`) |
| 🌐 Rendering without network | The browser runs with DNS mapped to "not found" and an unusable proxy; HTML that loads from the network stops the run, nothing written (`html_to_pdf.py`, `deck_pdf.py`) |
| 📏 Description budget | Character caps: 600 per skill, 1,800 per plugin, 5,000 for the whole set; plugin cap 12, skill cap 50; typed-only skills do not count (`tools/budget_check.py`, `tools/budget.json`) |
| 📦 Install with undo | Dry run by default, backup before writing, `--rollback <stamp>` (`shared/aiskills/installer_core.py`) |
| 🧭 Aliases for old names | `shared/rename-map.json` only gains rows, each with `since` and `remove_in`; redirect skills remain only for version 1; the 2.x aliases went in 3.1.0 (`tools/rename_map_check.py`) |

## Context cost

The descriptions of automatic skills and the rules in `CLAUDE.md` are loaded into every session, even when unused. The set keeps this small: 3,949 description characters in total (cap 4,000) and 446 rule characters (cap 1,600); at most 1,800 description characters per plugin. Manual skills (1,398 description characters) do not count.

![Stacked bar chart: characters always loaded per plugin; design 1,407, writing-style 789, kb 671, review 574, flow 537, code 417](../img/h4-budget.en.svg)

| Plugin | Skill descriptions | `CLAUDE.md` rules | Total |
|---|---:|---:|---:|
| `design` | 1,407 | 0 | 1,407 |
| `kb` | 671 | 0 | 671 |
| `flow` | 322 | 215 | 537 |
| `writing-style` | 558 | 231 | 789 |
| `review` | 574 | 0 | 574 |
| `code` | 417 | 0 | 417 |

Numbers from `tools/budget_check.py` on 2026-12-09; the chart data is in `docs/img/h4-budget.en.csv`.

## Measurements of 3.0.0

The two big cost changes of 3.0.0: a one-process router and shorter skill descriptions.

![Grouped bar chart: time of one hook event, UserPromptSubmit 1,407.8 ms with 6 processes, 332.8 ms with 1 process, 215.1 ms when Python is called directly](../img/h14-hook.en.svg)

- Version 2.4 ran 6 Python processes per event (one per plugin, racing for one lock); 3.0.0 runs 1 process through `q-core`.
- `run-hook.sh` (bash) adds about 110 ms over calling Python directly. The Go router `q.exe` skips the Python start-up.
- Measured on one machine, 20 runs, median, 2026-12-14; for comparison only. The 2.4 figures may be lower than real.

![Grouped bar chart: always-loaded description characters of the 12 older model-invoked skills, before and after 3.0.0, per plugin](../img/h13-desc.en.svg)

- 12 older model-invoked skills: 3,607 → 2,699 characters. New descriptions have 150–250 characters and say what the skill does; when to use it and which neighbour skill to use instead go into `when_to_use`.
- `q-code` grows a little because the `debug` description now names the real steps of the skill.
- Chart data: `docs/img/h13-desc.en.csv`, `docs/img/h14-hook.en.csv`.

## Shared configuration

An optional `.qkit.json` file in the project root applies to every plugin (the old name `.ai-skills.json` is still read while the new file does not exist). Read order: the plugin's own config → `.qkit.json` → defaults.

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo`: one session does everything. `team`: also turns on the parts for several sessions |
| `language` | `auto` | Language of answers and reminders; `auto` follows the language you write in, Vietnamese when unclear |
| `approver` | `user` | Who approves the risky steps |

A fixed line missing in the chosen language falls back in the order Vietnamese → English → Japanese.
