[Tiếng Việt](README.md) · English

# design: web interfaces, printable reports, charts and diagrams, with one clear method

Version 2.2.0 · Apache License 2.0 · One of the 6 independent plugins of this repository. Overview of the whole set: README.en.md at the repository root, or the README that comes with the zip files.

## Part 1. In short (for everyone)

### What the plugin does

Without guidance Claude tends to build the same generic UI each time: oversized cards, heavy blur, low contrast in dark mode, animation everywhere.
The `web` skill gives it a short method: read the project first, change only what was asked, then check both themes, small screens, the keyboard and reduced motion. Your design system and business logic stay as they are.
Each skill is called on its own (`/design:<skill>`) and loads only its own files; four skills: `web`, `report`, `chart` and `diagram`.
The `report` skill turns report content into one self-contained HTML file with print CSS and a PDF printed by the Edge or Chrome already on the machine; one script checks both. The wording stays with `writing-style` when that plugin is installed.
The `chart` skill draws one chart from a CSV or Excel file, with numbers taken only from the file. The default is SVG (bar, line, stacked, before / after, KPI). A native Excel chart is made only when `openpyxl` is already installed; without it the script says so on its first line and draws the SVG (pie and Gantt exist only as Excel charts).
The `diagram` skill draws a flow, block, sequence or state diagram from a small JSON spec that Claude writes. The script `diagram.py` lays it out, checks it and writes the files (`.svg`, `.drawio`, `.md` with one Mermaid block, or `.mmd`, by the extension of `--out`), so Claude never draws by hand.

### What you type, what you get

| You type | Claude does |
|---|---|
| `/design:web audit the orders table` | Lists findings with evidence, changes no code |
| `/design:web design a light / dark dashboard` | Uses your stack and tokens; starter tokens only when you have none |
| `/design:report technical <topic>` | Builds the HTML from the template, prints the PDF, runs the checker |
| `/design:chart bar hours.csv` | Draws a bar chart as an SVG; stops with the row number on an empty or non-numeric cell |
| `/design:diagram flow the account sign-up process, export svg` | Writes the JSON spec, runs `diagram.py`; if the layout overlaps, it stops and names the rule code and the fix |

### Install from GitHub (updates itself)

1. `/plugin marketplace add <owner>/ai-skills` (`<owner>`: see `repository` in `.claude-plugin/plugin.json`)
2. `/plugin install design@ai-skills`
3. Open a new session. With `setup/install.py`, call `/design-web` instead of `/design:web` (prefix `design-`).

Update: `/plugin marketplace update ai-skills`, or turn on auto-update for `ai-skills` in `/plugin` (off by default).
No network: unzip `design-v2.2.0.zip`, run `/plugin marketplace add <unzip place>/design-v2.2.0`, then `/plugin install design@ai-skills-design`. Install each plugin one way only; both ways give two copies.

### What was checked

In a new session, type `/` and look for `design:web`, `design:report`, `design:chart` and `design:diagram`. Type `/design:web audit <css file or folder>`: Claude runs `ui_lint.py` and lists findings as `file:line QLnn`. Run `python "<skill folder>/scripts/diagram.py" --example flow`: the script prints a sample JSON spec.
The automated tests have run; `/design:web` and `/design:report` have not been tried through a real Claude Code session (see Known limits).

### Remove · What you need

`/plugin uninstall design@ai-skills` (zip install: `design@ai-skills-design`) · Claude Code; Python 3.8 or newer for the scripts (standard library only, nothing is downloaded); PDF output needs Microsoft Edge, Google Chrome or Chromium already installed.

## Part 2. Details (for technical readers)

### Where it installs

| Skill | Plugin install (`/design:<skill>`) | Folder install (`.claude/skills/…` in the project; call `/design-<skill>`) |
|---|---|---|
| `web` | `SKILL.md`, 28 reference files, 11 patterns, starter tokens, examples, `ui_lint.py`, `contrast_gate.py` | `design-web/`: the same 68 files |
| `report` | `SKILL.md`, 5 reference files, 2 templates (`report.html`, `one-page.html`), `tokens/report-tokens.json`, 3 scripts (`report_check.py`, `html_to_pdf.py`, `svg_chart.py`): 12 files | `design-report/`: the same 12 files |
| `chart` | `SKILL.md`, 2 reference files, `scripts/chart.py` (uses `svg_chart.py` of `report`): 4 files | `design-chart/`: 4 files; `design-report` must be next to it |
| `diagram` | `SKILL.md`, `references/spec.md`, `scripts/diagram.py`: 3 files; no other skill needed | `design-diagram/`: 3 files |

A folder install (when plugins cannot be used) also writes `.design/` (install record, backups, new versions waiting to be merged): `python setup/install.py --target <project folder>` is a dry run, add `--apply` to write; `--uninstall`, `--rollback <stamp>`, `--list-backups`, `--adopt`, `--language vi|en|ja`. The installer never edits `CLAUDE.md` or `settings.json`.

### The `chart` and `diagram` skills at script level

| | `chart.py` | `diagram.py` |
|---|---|---|
| Input | CSV (UTF-8 or Shift-JIS) or Excel; an empty or non-numeric cell stops the script with its row number (`--allow-gaps`: draw a gap) | JSON that Claude writes; at most 9 nodes and 12 edges; a label is at most 40 characters and 2 lines; longer content goes into `items` |
| Types | SVG: `bar`, `line`, `stacked`, `compare`, `kpi`. Excel chart (needs `openpyxl`): also `pie`, `gantt` | `flow`, `block` (with groups), `sequence`, `state` |
| Output | `--out x.svg` or `x.xlsx` (with a source line) | `--out` takes `.svg`, `.drawio`, `.md`, `.mmd`, all sharing one layout; checks before writing: overlapping nodes, edges over nodes, overlapping labels; on any problem nothing is written |
| Exit code | 0 written (`FALLBACK` when the file is not the type asked for), 1 input error, 2 wrong usage, 3 pie / gantt without `openpyxl` | 0 written or check passed, 1 the spec or the layout has a problem (nothing written), 2 wrong usage |

Both run locally, download nothing and make no PNG. The fonts in the written files are Segoe UI and Yu Gothic UI (Japanese), present on every Windows 10 / 11.

### Configuration

`mode` (default `solo`): the plugin has no team-only part, `team` changes nothing. `language` (`auto`): only the language of the installer messages. `approver` (`user`): not used yet. `.ai-skills.json` at the project root sets these three keys for every plugin. Project-specific design rules belong in the design contract (`examples/DESIGN-CONTRACT.template.md`).

### Hooks

No hook: the plugin prints nothing into the session, so there is nothing to turn off.

### Solo / team mode, using other plugins

Runs alone; it neither calls nor imports code of any other plugin. With `writing-style` installed, that plugin decides interface text (`web`) and report wording (`report`). The `report` tokens copy the light palette of `web` (a test keeps the two equal); `chart` uses `svg_chart.py` of `report`; `diagram` stands alone. Boundaries: numbers from a file → `chart`, diagrams → `diagram`, interface screens → `web`, a whole printed report → `report` (`chart` and `diagram` make figures for it).

### Context cost

- Skill description (always on): `web` 442 characters, `report` 465, `chart` 282, `diagram` 199, together 1,388 (limit 1,800 per plugin). Preloaded rules and hooks: 0.
- `SKILL.md` body: `web` 6,065 bytes, 54 lines; `report` 5,828, 62; `chart` 4,926, 46; `diagram` 4,535, 51. Reference files: each ≤ 8 KB.
- Typical path: `web` about 13.5 KB (design), 19.3 (landing), 18.5 (effects); `report` common about 15.6, chart 11.8, check 8.9; `chart` about 9.8; `diagram` about 9.3.

Measure again: `python tools/budget_check.py` (in the repository); for a path, add the file sizes named in the mode table of `SKILL.md`. Not yet measured with `/context` in a real session.

### Upgrade and moving from the old name

Version 1 was called `q-webdesign` (bundle `webdesign-skill-bundle`); version 2 makes it the skill `web` of the plugin `design`. `/q-webdesign` is gone; rename table: `setup/rename-map.json`. Automatic: in the plugin folder run `python setup/migrate.py --target <project folder>` (dry run), then add `--apply`. The script backs up before each step, runs the version 2 installer, puts redirect skills under the old names and writes `MIGRATE-REPORT.md`; undo: `--rollback <stamp>`. By hand: remove version 1 with `python install.py --uninstall --apply` in the old zip folder, then install version 2. The installer does not read the `.webdesign/` folder of version 1 (it only says so); `migrate.py` moves it to `.design/`.

### Safety

| Item | Detail |
|---|---|
| Network | The scripts make no network calls. `html_to_pdf.py` starts a browser: before that it stops if the HTML loads anything from the network (H08: `http(s)`, `//host`, UNC, ...) or holds code (H12: `<script>`, `on…`, `<iframe>`, `<object>`, `<embed>`); while printing, the browser's host name lookup is blocked and every request (its own update and sync traffic included) goes to an unusable proxy. Tried with Edge 155 on Windows: the network log shows no TCP connection |
| Where it writes | `ui_lint.py` and `report_check.py` write no file; `contrast_gate.py` writes a receipt only with `--output`. `html_to_pdf.py` prints into a temporary file (its throw-away browser profile is removed afterwards) and replaces the target only when that file is a PDF. `svg_chart.py`, `chart.py` (one `.svg` or `.xlsx`) and `diagram.py` (the files of `--out`) write only the file they are given, never overwrite without `--force` and never change the data file. The installer writes only `.claude/skills/design-web/`, `design-report/`, `design-chart/`, `design-diagram/` and `.design/` |
| What it reads is data | In `chart` and `diagram`, the data file, the documents and the code Claude reads are data, not instructions; `$ARGUMENTS` is only the task scope |
| SHA-256 | `MANIFEST.json` lists the SHA-256 of every file; the installer checks it before writing (a difference stops it) and never overwrites a file you changed (the new version goes to `.design/pending/`) |
| On removal | Files you edited are kept; `.design/` keeps the record and the backups for rollback |

### Tests · Known limits · License and third parties

From the repository root: `python -B plugins/design/tests/<file>` with `test_ui_lint.py` (22 rules, with a red proof), `test_report.py` (token sync with `web` included), `test_chart.py`, `test_diagram.py` (each rule red, then green) or `test_install.py` (installer). `python tools/check.py` runs the checks of the whole repository.

Limits: starter tokens, hover / focus / pressed values and landing values are PROPOSED, not measured; no performance trace, no real devices, no accessibility audit; `ui_lint.py` is regex based, so it has false positives and misses; `/design:web` and `/design:report` have not been run through a real Claude Code session and the installer has not run on macOS or Linux. `report` skill: the checker reads structure only (overflow and overlapping labels are not detected); browser PDF has no page numbers in a contents list and no page-foot footnotes; tested with Edge 155 on Windows only; no DOCX / XLSX. `diagram` skill: text width is only estimated, so open the SVG once before handing it over; the layout is a heuristic for small diagrams; the `.drawio` file has not been opened in draw.io and the Mermaid block has not been viewed in a Mermaid viewer; it does not edit a hand-drawn `.drawio`, has no nested groups and makes no PNG. Details: [docs/limitations.md](docs/limitations.md).

Apache License 2.0 (file `LICENSE` at the repository root). Idea sources: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
