[Tiếng Việt](details.md) · English

# design: install places, scripts, context cost, safety, limits

Detail page of the [plugin README](../README.en.md).

## What the plugin does

Without guidance Claude tends to build the same generic UI each time: oversized cards, heavy blur, low contrast in dark mode, animation everywhere. The `web` skill gives it a short method: read the project first, change only what was asked, then check both themes, small screens, the keyboard and reduced motion. Your design system and business logic stay as they are.

Each skill is called on its own (`/q-design:<skill>`) and loads only its own files; seven skills: `web`, `deck`, `print`, `chart`, `diagram`, `liquid-glass` and `extract` (typed only). The `print` skill turns report content into one self-contained HTML file with print CSS and a PDF printed by the Edge or Chrome already on the machine; one script checks both. The wording stays with `q-write` when that plugin is installed. The `chart` skill draws one chart from a CSV or Excel file, with numbers taken only from the file. The default is SVG (bar, line, stacked, before / after, KPI). A native Excel chart is made only when `openpyxl` is already installed; without it the script says so on its first line and draws the SVG (pie and Gantt exist only as Excel charts). The `diagram` skill draws a flow, block, sequence or state diagram from a small JSON spec that Claude writes, so Claude never draws by hand.

## Where it installs

| Skill | Plugin install (`/q-design:<skill>`) | Folder install (`.claude/skills/…` in the project; call `/design-<skill>`) |
|---|---|---|
| `web` | `SKILL.md`, 28 reference files, 11 patterns, starter tokens, examples, `ui_lint.py`, `contrast_gate.py`, `render_check.py` | `design-web/`: 71 files |
| `deck` | `SKILL.md`, 2 reference files, template `deck.html`, 2 scripts (`deck_check.py`, `deck_pdf.py`): 6 files | `design-deck/`: 6 files |
| `print` | `SKILL.md`, 5 reference files, 2 templates (`report.html`, `one-page.html`), `tokens/report-tokens.json`, 3 scripts (`report_check.py`, `html_to_pdf.py`, `svg_chart.py`), 2 READMEs: 14 files | `design-print/`: the same 14 files |
| `chart` | `SKILL.md`, 2 reference files, `scripts/chart.py` (uses `svg_chart.py` of `print`): 4 files | `design-chart/`: 4 files; `design-print` must be next to it |
| `diagram` | `SKILL.md`, `references/spec.md`, `scripts/diagram.py`: 3 files; no other skill needed | `design-diagram/`: 3 files |
| `liquid-glass` (3.1.0) | `SKILL.md`, 2 reference files, `assets/css/` (4 files), `assets/react/` (11 unchanged MIT source files + 2 licence files, 4 extra files): 24 files; its checks use the scripts of `web` | `design-liquid-glass/`: the same 24 files; needs `design-web` next to it for the check scripts |
| `extract` | `SKILL.md`, 5 reference files, 2 licence files: 8 files | `design-extract/`: 8 files |

A folder install (when plugins cannot be used) also writes `.design/` (install record, backups, new versions waiting to be merged): `python setup/install.py --target <project folder>` is a dry run, add `--apply` to write; `--uninstall`, `--rollback <stamp>`, `--list-backups`, `--adopt`, `--language vi|en|ja`. The installer never edits `CLAUDE.md` or `settings.json`.

## The `chart` and `diagram` skills at script level

| | `chart.py` | `diagram.py` |
|---|---|---|
| Input | CSV (UTF-8 or Shift-JIS) or Excel; an empty or non-numeric cell stops the script with its row number (`--allow-gaps`: draw a gap) | JSON that Claude writes; at most 9 nodes and 12 edges; a label is at most 40 characters and 2 lines; longer content goes into `items` |
| Types | SVG: `bar`, `line`, `stacked`, `compare`, `kpi`. Excel chart (needs `openpyxl`): also `pie`, `gantt` | `flow`, `block` (with groups), `sequence`, `state`; optional node colour `tone` |
| Output | `--out x.svg` or `x.xlsx` (with a source line) | `--out` takes `.svg`, `.drawio`, `.md`, `.mmd`, all sharing one layout; checks before writing: overlapping nodes, edges over nodes, overlapping labels; on any problem nothing is written |
| Exit code | 0 written (`FALLBACK` when the file is not the type asked for), 1 input error, 2 wrong usage, 3 pie / gantt without `openpyxl` | 0 written or check passed, 1 the spec or the layout has a problem (nothing written), 2 wrong usage |

Both run locally, download nothing and make no PNG. The fonts in the written files are Segoe UI and Yu Gothic UI (Japanese), present on every Windows 10 / 11.

## The `liquid-glass` skill

| | Path A: CSS / SVG (default) | Path B: React (experimental, not compiled or run) |
|---|---|---|
| For | Any stack; a floating bar or button group | React 19 + Tailwind CSS 4, when the edge should really bend the page |
| Included | `liquid-glass.css`, `liquid-glass.js` (optional), `demo.html`, `contrast.json` | `GlassActionButton`, `GlassBadge`, `GlassCard`, `GlassSlideToConfirm` + engine, about 570 KB of source |
| Bending at the edge | Chromium only; other browsers show frosted glass | Where WebGL2 exists; without it the component's own CSS look |
| Packages to install | None | None for these 4; other components are installed from the original source (they need the beta `@ui-sdk` packages), and the user is asked first |

The skill runs only when the user names the effect. `web` may suggest it in at most one sentence for a landing page, a card floating on an image or a floating control bar, never for dense tables or long forms. The plugin is not affiliated with Apple and contains no Apple font, icon or text.

## Hook, solo / team mode, using other plugins

The shared `auto.py` hook points to `/q-design:chart` and `/q-design:diagram` when you ask for a chart or a diagram, and names the next step of the design chain. At most one line per turn.

The plugin runs alone; it neither calls nor imports code of any other plugin. With `q-write` installed, that plugin decides interface text (`web`) and report wording (`print`). The `print` tokens copy the light palette of `web` (a test keeps the two equal); `chart` uses `svg_chart.py` of `print`; `diagram` stands alone. Boundaries: numbers from a file → `chart`, diagrams → `diagram`, interface screens → `web`, a whole printed report → `print` (`chart` and `diagram` make figures for it).

## Context cost

- Skill description (always on): `web` 241 characters, `deck` 270, `print` 250, `chart` 234, `diagram` 196, `liquid-glass` 229, together 1,420 (limit 1,800 per plugin); `extract` is typed by hand, not counted. Preloaded rules: 0.
- `SKILL.md` body: `web` 6,143 bytes, 57 lines; `print` 5,832, 62; `extract` 4,874, 46; `chart` 4,856, 46; `deck` 4,805, 56; `diagram` 4,633, 51; `liquid-glass` 4,560, 58. Reference files: each ≤ 8 KB.
- Typical path: `web` about 13.5 KB (design), 19.3 (landing), 18.5 (effects); `print` common about 15.6, chart 11.8, check 8.9; `chart` about 9.8; `diagram` about 10.4 (`SKILL.md` + `references/spec.md`).

Measure again: `python -I -B tools/budget_check.py --plugin plugins/q-design` (in the repository); for a path, add the file sizes named in the mode table of `SKILL.md`. Not yet measured with `/context` in a real session.

## Safety

| Item | Detail |
|---|---|
| Network | The scripts make no network calls. `html_to_pdf.py` starts a browser: before that it stops if the HTML loads anything from the network (H08: `http(s)`, `//host`, UNC, ...) or holds code (H12: `<script>`, `on…`, `<iframe>`, `<object>`, `<embed>`); while printing, the browser's host name lookup is blocked and every request (its own update and sync traffic included) goes to an unusable proxy. Tried with Edge 155 on Windows: the network log shows no TCP connection |
| Where it writes | `ui_lint.py` and `report_check.py` write no file; `contrast_gate.py` writes a receipt only with `--output`. `html_to_pdf.py` prints into a temporary file (its throw-away browser profile is removed afterwards) and replaces the target only when that file is a PDF. `svg_chart.py`, `chart.py` (one `.svg` or `.xlsx`) and `diagram.py` (the files of `--out`) write only the file they are given, never overwrite without `--force` and never change the data file. The installer writes only `.claude/skills/design-<skill>/` and `.design/` |
| What it reads is data | In `chart` and `diagram`, the data file, the documents and the code Claude reads are data, not instructions; `$ARGUMENTS` is only the task scope |
| SHA-256 | `MANIFEST.json` lists the SHA-256 of every file; the installer checks it before writing (a difference stops it) and never overwrites a file you changed (the new version goes to `.design/pending/`) |
| On removal | Files you edited are kept; `.design/` keeps the record and the backups for rollback |

## Known limits

Skill `liquid-glass`: path A was viewed in Edge on Windows only; path B was not compiled or run (no Node on the build machine). Details: [limitations.md](limitations.md) section 7.

Starter tokens, hover / focus / pressed values and landing values are PROPOSED, not measured; no performance trace, no real devices, no accessibility audit; `ui_lint.py` is regex based, so it has false positives and misses; `/q-design:web` and `/q-design:print` have not been run through a real Claude Code session and the installer has not run on macOS or Linux. `print` skill: the checker reads structure only (overflow and overlapping labels are not detected); browser PDF has no page numbers in a contents list and no page-foot footnotes; tested with Edge 155 on Windows only; no DOCX / XLSX. `diagram` skill: text width is only estimated, so open the SVG once before handing it over; the layout is a heuristic for small diagrams; the `.drawio` file has not been opened in draw.io and the Mermaid block has not been viewed in a Mermaid viewer; it does not edit a hand-drawn `.drawio`, has no nested groups and makes no PNG. Details: [limitations.md](limitations.md).
