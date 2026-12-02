[Tiếng Việt](README.md) · English

# design: web interfaces and printable reports, with one clear method

Version 2.1.0 · Apache License 2.0 · One of the 4 independent plugins of this repository. Overview of the whole set: README.en.md at the repository root, or the README that comes with the zip files.

## Part 1. In short (for everyone)

### What the plugin does

Without guidance Claude tends to build the same generic UI each time: oversized cards, too much blur, low contrast in dark mode, animation on everything.
The `web` skill gives it a short method: read the project first, change only what was asked, then check both themes, small screens, the keyboard and reduced motion before saying it is done.
Your project keeps its own design system and business logic.
The `design` plugin is a group of skills, each called on its own (`/design:<skill>`) and loading only its own files; this release has two skills: `web` and `report`.
The `report` skill turns report content into one self-contained HTML file with print CSS and a PDF printed by the Edge or Chrome already on the machine. Charts are static SVG drawn from a CSV file; a script checks the HTML and the PDF. The wording of the report stays with the writing skill (`writing-style`) when that plugin is installed.

### What you type, what you get

| You type | Claude does |
|---|---|
| `/design:web audit the orders table` | Lists findings with evidence, changes no code |
| `/design:web design a light / dark dashboard` | Uses your stack and tokens; starter tokens only when you have none |
| `/design:web responsive fix overflow at 390 px` | Fixes the layout, keeps the table actions and handlers |
| `/design:web theme fix modal contrast in dark mode` | Checks contrast with numbers, re-checks light mode |
| `/design:report technical <topic>` | Builds the HTML from the template, prints the PDF, runs the checker |
| `/design:report chart hours.csv` | Draws a static SVG chart; numbers only from the file |
| `/design:report check report.pdf` | Prints FAIL / CHECK lines with rule codes |

**Diagram: the two skills**

```mermaid
flowchart TD
    D["design"] --> W["web<br/>design:web"]
    D --> R["report<br/>design:report"]
    W --> W1["Read the project,<br/>pick the mode"]
    W1 --> W2["Small, coherent change"]
    W2 --> W3["Check: both themes,<br/>small screen, keyboard,<br/>reduced motion"]
    R --> R1["HTML from a template<br/>+ SVG charts from CSV"]
    R1 --> R2["report_check.py"]
    R2 --> R3["PDF with<br/>Edge or Chrome"]
    R3 --> R4["Check the PDF"]
```

### Install in 3 steps

1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v2.1.0.zip`; from GitHub: `<owner>/ai-skills`)
2. `/plugin install design@ai-skills`
3. Open a new session.

### What was checked

Open a new session, type `/` and look for `design:web` and `design:report` in the skill list. Type `/design:web audit <css file or folder>`: Claude runs `ui_lint.py` and lists findings as `file:line QLnn`.
The plugin's automated tests (scripts, installer) have run, including `report_check.py` and `html_to_pdf.py`; `/design:web` and `/design:report` have not been tried through a real Claude Code session in this version (see Known limits).

### Remove · What you need

`/plugin uninstall design@ai-skills` · Claude Code; Python 3.8 or newer for the scripts (standard library only, nothing is downloaded); PDF output needs Microsoft Edge, Google Chrome or Chromium already installed.

## Part 2. Details (for technical readers)

### Where it installs

| Where | What |
|---|---|
| Plugin install: the plugin folder managed by Claude Code | The `web` skill: `SKILL.md`, 28 reference files, 11 patterns, starter tokens, examples, `scripts/ui_lint.py`, `scripts/contrast_gate.py` |
| Folder install: `.claude/skills/design-web/` in the project | The same 68 skill files |
| Plugin install: the `report` skill | `SKILL.md`, 5 reference files, 2 templates (`report.html`, `one-page.html`), `tokens/report-tokens.json`, 3 scripts (`report_check.py`, `html_to_pdf.py`, `svg_chart.py`): 12 files |
| Folder install: `.claude/skills/design-report/` in the project | The same 12 `report` skill files; call it with `/design-report` |
| Folder install: `.design/` in the project | Install record, backups, new versions waiting to be merged |

Folder install (for machines that cannot use plugins): `python setup/install.py --target <project folder>` is a dry run, add `--apply` to write; `--uninstall`, `--rollback <stamp>`, `--list-backups`, `--adopt`, `--language vi|en|ja`. The installer never edits `CLAUDE.md` or `settings.json`. A folder install puts the skill in `.claude/skills/design-web/`; call it with `/design-web`.

### Configuration

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | The plugin has no team-only part; `team` changes nothing |
| `language` | `auto` | Only the language of the installer messages; Claude answers in the language you write |
| `approver` | `user` | Not used yet |

The optional common file `.ai-skills.json` at the project root can set these three keys for every plugin. Project-specific design rules belong in the design contract file (`examples/DESIGN-CONTRACT.template.md`), not in the configuration.

### Hooks

| Event | When it prints | Max characters | How to turn it off |
|---|---|---|---|
| No hook | Never | 0 | Not needed |

### Solo / team mode, using other plugins

Runs alone: no other plugin and no other session needed. The plugin neither calls nor imports code of any other plugin. You can use it next to `writing-style` for interface text; this plugin does not call that one. Interface text (`web`) and report wording (`report`) are decided there when it is installed. Both skills of the plugin share the colour palette: the `report` tokens copy the light palette of `web`, and a plugin test keeps the two equal.

### Context cost

| Layer | Always on | When used | How to measure again |
|---|---|---|---|
| Skill description | `web` 442 characters, `report` 471 characters (together 913 of the 1,800 per-plugin limit) | 0 | `python tools/budget_check.py` |
| Preloaded rules, hooks | 0 | 0 | `python tools/budget_check.py` |
| `SKILL.md` body | 0 | `web`: 6,118 bytes, 54 lines; `report`: 5,600 bytes, 61 lines | `python tools/budget_check.py` |
| Reference files | 0 | Each file ≤ 8 KB, read by mode | `python tools/budget_check.py` |
| Typical path (`SKILL.md` + the read-first files) | 0 | about 14 KB (design), 20 KB (landing), 19 KB (effects) | add the file sizes named in the mode table of `SKILL.md` |
| `report` path (read by mode) | 0 | common (`SKILL.md` + report-structure + print-layout + tables-numbers) about 15.6 KB; chart about 11.8 KB; check about 8.4 KB | add the file sizes named in the mode table of the `report` `SKILL.md` |

Not yet measured with `/context` in a real session.

### Upgrade and moving from the old name

Version 1 was called `q-webdesign` (bundle `webdesign-skill-bundle`, folder `.claude/skills/q-webdesign/`). Version 2 makes it the skill `web` of the plugin `design` (`/design:web`; folder install: `/design-web`); the rename table is `setup/rename-map.json`. Automatic move: in the plugin folder run `python setup/migrate.py --target <project folder>` (dry run, writes nothing), then add `--apply`. The script backs up before each step, turns the version 1 install record into a version 2 record, runs the version 2 installer, puts redirect skills under the old names and writes `MIGRATE-REPORT.md`; undo: `--rollback <stamp>`. By hand instead: remove version 1 with `python install.py --uninstall --apply` in the old zip folder, then install version 2. The command `/q-webdesign` is gone; use `/design:web`. The installer keeps its state in `.design/`; it does not read the `.webdesign/` state folder of version 1 (`q-webdesign`), only prints one line about it; `migrate.py` moves it to `.design/`.

### Safety

| Item | Detail |
|---|---|
| Network | The scripts make no network calls and use the standard library only. `html_to_pdf.py` starts a browser: before that it checks the HTML and stops if the HTML loads anything from the network (rule H08: `http(s)`, `//host`, Windows UNC network paths, ...) or holds code (H12: `<script>`, `on…` attributes, `<iframe>`, `<object>`, `<embed>`); while printing, the browser's host name lookup is blocked and every request goes to an unusable proxy, its own update and sync traffic included. Tried with Edge 155 on Windows: the browser's network log shows no TCP connection |
| Where it writes | `ui_lint.py` writes no file. `contrast_gate.py` writes a receipt only with `--output`. `html_to_pdf.py` starts the installed browser headless with a throw-away profile folder that it removes afterwards; it prints into a temporary file next to the target and replaces the target only when that file is a PDF (a failed run keeps the old file); it writes only the PDF it names and never overwrites without `--force`. `svg_chart.py` writes only the SVG it names. `report_check.py` writes nothing. The installer writes only `.claude/skills/design-web/`, `.claude/skills/design-report/` and `.design/` |
| SHA-256 | `MANIFEST.json` lists the SHA-256 of every plugin file; the installer checks against this list before it writes (a difference stops it, nothing is written), stores SHA-256 in its install record and never overwrites a file you changed (the new version goes to `.design/pending/`) |
| On removal | Files you edited are kept; `.design/` keeps the record and the backups for rollback |

### Tests · Known limits · License and third parties

Run from the repository root: `python -B plugins/design/tests/test_ui_lint.py` (the 22 rules of `ui_lint.py`, both scripts, with a red proof), `python -B plugins/design/tests/test_report.py` (the `report` skill: checker rules, chart script, PDF export when a browser is present, token sync with `web`) and `python -B plugins/design/tests/test_install.py` (installer). `python tools/check.py` runs the checks of the whole repository, including the tests of every plugin.

Limits: all starter tokens, hover / focus / pressed values and landing values are PROPOSED, not measured; no performance trace, no real devices, no full accessibility audit; `ui_lint.py` is regex based, so it has false positives and misses; `/design:web` and `/design:report` have not been run through a real Claude Code session and the installer has not run on macOS or Linux. `report` skill: the checker reads structure only (no layout view, so overflow and overlapping labels are not detected); browser PDF has no page numbers in a contents list and no page-foot footnotes; tested with Edge 155 on Windows only; DOCX / XLSX are not in this version. Details: [docs/limitations.md](docs/limitations.md).

Apache License 2.0 (file `LICENSE` at the repository root). Idea sources: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
