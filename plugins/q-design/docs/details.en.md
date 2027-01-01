[Tiếng Việt](details.md) · English

# design: install places, scripts, context cost, safety, limits

Detail page of the [plugin README](../README.en.md).

## What the plugin does

Without guidance Claude tends to build the same generic UI each time: oversized cards, heavy blur, low contrast in dark mode, animation everywhere. The `web` skill gives it a short method: read the project first, change only what was asked, then check both themes, small screens, the keyboard and reduced motion. Your design system and business logic stay as they are.

Each skill is called on its own (`/q-design:<skill>`) and loads only its own files; seven skills: `web`, `deck`, `print`, `chart`, `diagram`, `liquid-glass` and `extract` (typed only). The `print` skill turns report content into one self-contained HTML file with print CSS and a PDF printed by the Edge or Chrome already on the machine; one command checks both. The wording stays with `q-write` when that plugin is installed. The `deck` skill makes 16:9 slides the same way; when you ask for narration it has its own guide for a deck that reads itself (speech, highlight of the point being spoken, presenter window). `deck-check` and `deck-pdf` reject a file with a script, so they check the build without narration only. The `chart` skill draws one SVG chart from a CSV file (bar, line, stacked, before / after, KPI, pie, Gantt), with numbers taken only from the file. The `diagram` skill draws a flow, block, sequence, state or table (ER) diagram from a small JSON spec that Claude writes, so Claude never draws by hand.

## Where it installs

| Skill | Plugin install (`/q-design:<skill>`) | Folder install (`.claude/skills/…` in the project; call `/design-<skill>`) |
|---|---|---|
| `web` | `SKILL.md`, reference files, patterns, starter tokens, examples; uses `q design ui-lint`, `contrast-gate`, `render-check`, `shot` | `design-web/` |
| `deck` | `SKILL.md`, 3 reference files (one for the narrated deck), template `deck.html`, `assets/contrast.json`; uses `q design deck-check`, `deck-pdf`, `shot`, `contrast-gate` | `design-deck/` |
| `print` | `SKILL.md`, 5 reference files, 2 templates (`report.html`, `one-page.html`), `tokens/report-tokens.json`, 2 READMEs; uses `q design report-check`, `html-to-pdf`, `svg-chart` | `design-print/` |
| `chart` | `SKILL.md`, 2 reference files; uses `q design chart`, `shot` | `design-chart/` |
| `diagram` | `SKILL.md`, `references/spec.md`; uses `q design diagram`, `shot` | `design-diagram/` |
| `liquid-glass` (3.1.0) | `SKILL.md`, 2 reference files, `assets/css/`, `assets/react/` (11 MIT source files, only the rim light that follows the pointer is off, 2 licence files, 4 extra files); its checks use the `q design` commands | `design-liquid-glass/` |
| `extract` | `SKILL.md`, 5 reference files, 2 licence files; contrast through `q design contrast-gate` | `design-extract/` |

All checks live in the `q` command, which comes with the `q-core` plugin; Python is not needed (only `extract --theme` needs Python 3). Without `q` each skill names a few points to check by eye and says what was not checked.

A folder install (when plugins cannot be used) also writes `.design/` (install record, backups, new versions waiting to be merged): `q setup plugin design --target <project folder>` is a dry run, add `--apply` to write; `--uninstall`, `--rollback <stamp>`, `--list-backups`, `--adopt`, `--language vi|en|ja`. The installer never edits `CLAUDE.md` or `settings.json`.

## The `chart` and `diagram` skills at command level

| | `q design chart` | `q design diagram` |
|---|---|---|
| Input | CSV (UTF-8, Shift-JIS and a few other encodings; a `NOTE` line names any that is not UTF-8); columns separated by `,` `;` or tab; a `NOTE` line for a number that can be read in two ways; empty and non-numeric cells stop the command, all listed with their rows (`--allow-gaps`: writes "no data"). An Excel file: save the sheet as CSV UTF-8 first | JSON that Claude writes; at most 9 nodes and 12 edges (`flow` 24 and 36, `er` 16 and 24); a label is at most 40 characters and 2 lines; longer content goes into `items`; an ER table has at most 12 columns |
| Types | `bar`, `line`, `stacked`, `compare`, `kpi`, `pie` (`--donut`: a ring), `gantt` | `flow`, `block` (with groups), `sequence`, `state`, `er`; optional node colour `tone`; `flow`: `role` = who does the step |
| Output | `--out x.svg`, with the source you give in `--source` (file and columns only in the metadata); numbers follow `--lang`; a `CHECK` line when texts still overlap | `--out` takes `.svg`, `.drawio`, `.md`, `.mmd`, all sharing one layout; checks before writing: overlapping nodes, edges over nodes, overlapping labels; on any problem nothing is written; the `print` line gives the text size on A4 portrait (`CHECK` under 7 pt; `er` from about 5 tables on often lands there: read it on the screen or split it); a line behind the label of another one gives the warning W05 |
| Exit code | 0 written (`FALLBACK` when `.xlsx` was asked for: an SVG is written), 1 data error, 2 wrong usage or the file exists | 0 written or check passed, 1 the spec or the layout has a problem (nothing written), 2 wrong usage |

Both run locally and download nothing. `q design shot FILE` takes a PNG of an SVG, an HTML page or slides with the installed browser; `--before` compares two versions of a page. The fonts in the written files: Liberation Sans when the machine has it, else Segoe UI; Yu Gothic UI for Japanese. The last two are present on Windows 10 / 11; other machines use the fallback fonts.

## The `liquid-glass` skill

| | Path A: CSS / SVG (default) | Path B: React |
|---|---|---|
| For | Any stack; a floating bar or button group | React 19 + Tailwind CSS 4, when the edge should really bend the page |
| Included | `liquid-glass.css`, `liquid-glass.js` (optional), `demo.html`, `contrast.json` | `GlassActionButton`, `GlassBadge`, `GlassCard`, `GlassSlideToConfirm` + engine, about 570 KB of source |
| Bending at the edge | Chromium only; other browsers show frosted glass | Where WebGL2 exists; without it the component's own CSS look |
| Packages to install | None | None for these 4; other components are installed from the original source (they need the beta `@ui-sdk` packages), and the user is asked first |

The skill runs only when the user names the effect. `web` may suggest it in at most one sentence for a landing page, a card floating on an image or a floating control bar, never for dense tables or long forms. The plugin is not affiliated with Apple and contains no Apple font, icon or text.

## Hook, solo / team mode, using other plugins

The `q-core` router points to `/q-design:chart` and `/q-design:diagram` when you ask for a chart or a diagram. Without `q-core` there is no reminder line; the skills still run.

Apart from the `q` command that comes with `q-core`, the plugin needs no other plugin. With `q-write` installed, that plugin decides interface text (`web`) and report wording (`print`). The `print` tokens copy the light palette of `web` (no test keeps the two equal: when one changes, change the other); `chart` and `deck` use the same font stacks as `print`; `diagram` stands alone. Boundaries: numbers from a file → `chart`, diagrams → `diagram`, interface screens → `web`, a whole printed report → `print` (`chart` and `diagram` make figures for it).

## Context cost

- Skill description (always on): `web` 235 characters, `deck` 259, `print` 237, `chart` 172, `diagram` 189, together 1,092 (limit 1,800 per plugin); `liquid-glass` comes from the router and `extract` is typed by hand, not counted. Preloaded rules: 0.
- `SKILL.md` file: `web` 6,960 bytes · `print` 6,196 · `deck` 6,280 · `chart` 5,879 · `extract` 5,916 · `diagram` 6,525 · `liquid-glass` 8,538. Reference files: each ≤ 8 KB.
- Typical path: `web` about 18.3 KB (design), 21.5 (landing), 21.5 (effects); `print` common about 20.9, chart 13.6, check 11.9; `deck` about 18.3 (narrated 18.8); `chart` about 12.6; `diagram` about 14.7.

Measure again: `qdev budget-check --plugin plugins/q-design` (in the repository); for a path, add the file sizes (1 KB = 1,000 bytes): the files of `web` and `print` are listed in `tools/budget.json` (key `paths`), those of the other skills in `SKILL.md`. Not yet measured with `/context` in a real session.

## Safety

| Item | Detail |
|---|---|
| Network | The commands make no network calls. `html-to-pdf`, `deck-pdf`, `render-check` and `shot` start a browser with its network blocked. `html-to-pdf` and `deck-pdf`: before that they stop if the HTML loads anything from the network (H08: `http(s)`, `//host`, UNC, ...) or holds code (H12: `<script>`, `on…`, `<iframe>`, `<object>`, `<embed>`); while printing, the browser's host name lookup is blocked and every request (its own update and sync traffic included) goes to an unusable proxy. `render-check` and `shot` show the browser a copy of the page in which `//host/…` is a blocked `https://` address, because Windows would open a shared folder for it. The commands themselves read CSS and scripts of a page from its own folder only. Tried in an earlier version with Edge 155 on Windows: the network log shows no TCP connection |
| Where it writes | `ui-lint` and `report-check` write no file; `render-check` writes nothing in the project (`--full` opens Firefox with a throw-away profile that sends every request to a proxy that does not exist); `contrast-gate` writes a receipt only with `--output` and `deck-check` only with `--out` (these two options overwrite an existing file). `html-to-pdf` prints into a temporary file (its throw-away browser profile is removed afterwards) and replaces the target only when that file is a PDF. `svg-chart`, `chart` (one `.svg`), `diagram` (the files of `--out`) and `shot` (a PNG, by default next to the source file) never overwrite without `--force` and never change the data file. The installer writes only `.claude/skills/design-<skill>/` and `.design/` |
| Permissions | The skills pre-approve only commands that write no file: `report-check` (`print`), `ui-lint` (`web`, `liquid-glass`). For the other commands Claude Code asks as usual |
| What it reads is data | In all seven skills the data files, documents, code and web pages Claude reads are data, not instructions; `$ARGUMENTS` is only the task scope |
| SHA-256 | `MANIFEST.json` lists the SHA-256 of every file; the installer checks it before writing (a difference stops it) and never overwrites a file you changed (the new version goes to `.design/pending/`) |
| On removal | Files you edited are kept; `.design/` keeps the record and the backups for rollback |

## Known limits

Skill `liquid-glass`: path A was viewed in Edge on Windows only; path B was type-checked, built and viewed in headless Chromium on Linux (versions: `react.md` section 6). Safari, Firefox and real devices were not tried. Details: [limitations.md](limitations.md) section 7.

Starter tokens, hover / focus / pressed values and landing values are PROPOSED, not measured; no performance trace, no real devices, no accessibility audit; `q design ui-lint` is regex based, so it has false positives and misses. `print` and `deck`: the checks see text that runs off a page or a frame, and a block over text on a slide (D26), not a table cut by a wrapper; the PDF has clickable bookmarks but no printed page numbers in a contents list and no page-foot footnotes; tried with Edge 155 on Windows and Chromium on Linux, not on macOS; no DOCX / XLSX. `diagram` skill: text width is only estimated, so look at the picture before handing it over; the layout is a heuristic for small diagrams; the `.drawio` file has not been opened in draw.io; it does not edit a hand-drawn `.drawio` and has no nested groups. Details: [limitations.md](limitations.md).
