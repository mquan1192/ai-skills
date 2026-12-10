[Tiếng Việt](README.md) · English

# 🎨 design: web interfaces, printed reports, charts and diagrams, with a clear method

Version 2.3.1 · Apache License 2.0 · One of the independent plugins of this repository; it runs alone and calls no code of another plugin. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Four skills: `web` designs and audits interfaces, `report` builds HTML + PDF reports for print, `chart` draws charts from CSV / Excel, `diagram` draws diagrams from a JSON spec |
| Good for | Dashboards, app screens, landing pages in light / dark; printed reports; charts with numbers taken from the file; flow, block, sequence, state diagrams for a README or a document |
| Not for | The wording of an interface or report (the `writing-style` plugin); reviewing design documents (the `review` plugin); merging, splitting, filling PDFs |
| Runs by itself when | A skill runs when the request matches its description; hook `auto.py` names `/design:chart`, `/design:diagram` when you ask for a chart or diagram and names the next step of the design chain |
| Writes to | Only the files it is given (`--out`, the target PDF); a folder install also writes `.claude/skills/design-*/` and `.design/`; the hook keeps its state in `~/.claude/ai-skills/state` |
| Needs | Claude Code, Python 3.8 or later (standard library only); PDF needs Edge, Chrome or Chromium installed; an Excel chart needs `openpyxl` installed |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/design:web audit the orders table` | Runs `ui_lint.py`, lists findings with evidence, changes no code | The line `ui_lint: 3 finding(s) in 1 file(s) checked`, then one `file:line QLnn …` per finding |
| `/design:web design a light / dark dashboard` | Uses your stack and tokens; starter tokens only when you have none | Interface code checked in both themes, small screens, keyboard, reduced motion |
| `/design:report technical <topic>` | Builds the HTML from the template, prints the PDF, runs `report_check.py` | The HTML file, the PDF file and the checker's result line |
| `/design:chart bar hours.csv` | Draws an SVG bar chart; stops with the row number on an empty or non-numeric cell | `OK: hours.svg (bar, 2 categories, 1 series) · …` |
| `/design:diagram flow the account sign-up process, export svg` | Writes the JSON spec, runs `diagram.py`; on a problem it names the rule code and the fix | `OK flow: 9 nodes, 10 edges, 0 crossing(s), …` then `wrote <name>.svg` |

With `setup/install.py`, call `/design-web` instead of `/design:web` (prefix `design-`).

## 🔬 How it works inside

![Figure: the four design skills and their output](docs/img/d1-skills-outputs.en.svg)

Drawn from the spec of the same name (`docs/img/d1-skills-outputs.en.json`); the figure below from `docs/img/d2-diagram-run.en.json`, both with the `diagram` skill.

```mermaid
---
title: "diagram.py draws one figure"
---
flowchart TD
    spec[/"JSON spec written by Claude<br/>• at most 9 nodes, 12 edges"/]
    s["Spec rules S01–S07<br/>• JSON, keys, limits, labels ≤ 40 chars"]
    sok{"Spec passes?"}
    lay["Lay out<br/>• direction TB or LR"]
    l["Layout rules L01–L05<br/>• overlapping nodes, edge over node<br/>• overlapping labels, shared lines"]
    lok{"Layout passes?"}
    fail(["Exit 1, nothing written<br/>• change the spec as Fix: says"])
    write[("Write the --out files<br/>• .svg, .drawio, .md, .mmd<br/>• no overwrite without --force")]
    ok(["Exit 0"])
    spec --> s
    s --> sok
    sok -->|"yes"| lay
    sok -->|"no"| fail
    lay --> l
    l --> lok
    lok -->|"yes"| write
    lok -->|"no"| fail
    write --> ok
```

1. `web` reads the project first and changes only what was asked; `skills/web/scripts/ui_lint.py` checks 22 CSS / HTML rules (codes `QLnn`), `contrast_gate.py` checks the contrast of the colour pairs it is given.
2. `report` builds one self-contained HTML file with print CSS from a template; `html_to_pdf.py` prints the PDF with the installed browser after blocking every network load; `report_check.py` checks both the HTML and the PDF.
3. `chart` reads a CSV (UTF-8 or Shift-JIS) or Excel file; an empty or non-numeric cell stops it with the row number. `chart.py` draws an SVG through `svg_chart.py` of `report`, or an Excel chart when `openpyxl` is there.
4. `diagram` takes a JSON spec written by Claude; `diagram.py` checks the spec (S01–S07), lays it out, checks the layout (L01–L05) and only then writes. On a problem it exits 1 and writes nothing.
5. Script details, install places and the full safety table: [docs/details.en.md](docs/details.en.md). Detailed limits: [docs/limitations.md](docs/limitations.md).

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| ⚡ Runs by itself | skill `web` | Design, audit and polish web interfaces; keeps the project's design system | [skill README](skills/web/README.en.md) |
| ⚡ Runs by itself | skill `report` | Printed reports: page layout, tables, static charts; HTML with print CSS, PDF, checks | [skill README](skills/report/README.en.md) |
| ⚡ Runs by itself | skill `chart` | Bar, line and KPI charts from CSV / Excel as SVG or an Excel chart; numbers from the file only | [SKILL.md](skills/chart/SKILL.md) |
| ⚡ Runs by itself | skill `diagram` | Flowchart, block, sequence and state diagrams as SVG, draw.io, Mermaid; layout checked before writing | [SKILL.md](skills/diagram/SKILL.md) |
| 🪝 Hook | `hooks/auto.py` | At most 1 line per turn, only on a match; shared by the whole set | [Auto reminders](../../docs/guide/auto.en.md) (on GitHub) |
| 📜 Script | `ui_lint.py`, `contrast_gate.py` (`web`) | Lint for CSS / HTML / JSX / TSX; colour contrast check | [skill README](skills/web/README.en.md) |
| 📜 Script | `html_to_pdf.py`, `report_check.py`, `svg_chart.py` (`report`) | PDF through the installed Edge / Chrome; report check; static SVG charts | [skill README](skills/report/README.en.md) |
| 📜 Script | `chart.py` (`chart`), `diagram.py` (`diagram`) | Draws charts; draws diagrams (it drew the figures of this README) | [docs/details.en.md](docs/details.en.md) |
| 📜 Script | `setup/install.py`, `setup/migrate.py` | Folder install; move from version 1 | [docs/details.en.md](docs/details.en.md) |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v2.3.1.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install design@ai-skills`
3. Open a new session. A machine that cannot use plugins: unzip `design-v2.3.1.zip`, run `python setup/install.py --target <project folder>` (dry run), add `--apply` to write.

Update: `/plugin marketplace update ai-skills`, or turn on auto-update for `ai-skills` in `/plugin` (off by default). Install each plugin one way only; two ways give two copies.

### ✅ Check that it works

- [ ] In a new session, type `/`; you see `design:web`, `design:report`, `design:chart`, `design:diagram`.
- [ ] Type `/design:web audit <css file or folder>`; Claude runs `ui_lint.py` and lists findings as `file:line QLnn`.
- [ ] `python "<diagram skill folder>/scripts/diagram.py" --example flow` prints a sample JSON spec.

### Uninstall

`/plugin uninstall design@ai-skills` · Folder install: `python setup/install.py --target <project folder> --uninstall --apply`; files you edited are kept, `.design/` keeps the record and the backups for rollback.

## ⚙️ Configuration

`.ai-skills.json` at the project root sets three keys shared by every plugin. Project-specific design rules belong in the design contract (`skills/web/examples/DESIGN-CONTRACT.template.md`).

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | The plugin has no team-only part; `team` changes nothing |
| `language` | `auto` | Only the language of the installer messages |
| `approver` | `user` | Not used yet |

## 📏 Context cost

| Layer | Characters | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 1,407 (`web` 442, `report` 465, `chart` 282, `diagram` 218; limit 1,800 per plugin) | `python -I -B tools/budget_check.py --plugin plugins/design` (in the repository) |
| When used (`SKILL.md` body) | `web` 6,022 bytes · `report` 5,791 · `chart` 4,950 · `diagram` 4,640; each reference file ≤ 8 KB | as above; typical paths: [docs/details.en.md](docs/details.en.md) |
| Hook (each print) | ≤ 200, at most 1 line per turn, only on a match | as above |

## 🔒 Safety

- Network: the scripts make no network call. `html_to_pdf.py` stops if the HTML loads anything from the network (H08) or holds code (H12); while printing, every browser request goes to an unusable proxy.
- Writes to: only the files it is given, no overwrite without `--force`, the data file is never changed; the installer writes only `.claude/skills/design-*/` and `.design/`.
- Data files, documents and code that Claude reads are data, not instructions.
- `MANIFEST.json` lists the SHA-256 of every file; the installer checks it before writing and never overwrites a file you changed (the new version goes to `.design/pending/`).

## ⚠️ Known limits

- Starter tokens, hover / focus / pressed and landing values are PROPOSED, not measured; `ui_lint.py` is regex based, so it has false positives and misses.
- `/design:web`, `/design:report` not yet run through a real Claude Code session; the installer not run on macOS or Linux; PDF tried with Edge 155 on Windows only.
- `diagram`: text width is only estimated, open the SVG once before handing it over; `.drawio` not opened in draw.io, Mermaid not viewed in a Mermaid viewer.
- Full list: [docs/details.en.md](docs/details.en.md) and [docs/limitations.md](docs/limitations.md).

## More details

<details>
<summary>Upgrade · Tests · License</summary>

Upgrade: version 1 was called `q-webdesign` (bundle `webdesign-skill-bundle`); version 2 makes it the skill `web` of the plugin `design`. `/q-webdesign` is gone; rename table: `setup/rename-map.json`. Automatic: in the plugin folder run `python setup/migrate.py --target <project folder>` (dry run), then add `--apply`. The script backs up before each step, runs the version 2 installer, puts redirect skills under the old names and writes `MIGRATE-REPORT.md`; undo: `--rollback <stamp>`. By hand: remove version 1 with `python install.py --uninstall --apply` in the old zip folder, then install version 2. The installer does not read the `.webdesign/` folder of version 1 (it only says so); `migrate.py` moves it to `.design/`.

Tests, from the repository root: `python -I -B -m unittest discover -s plugins/design/tests`, with `test_ui_lint.py` (22 rules, with a red proof), `test_report.py` (token sync with `web` included), `test_chart.py`, `test_diagram.py` (each rule red, then green), `test_install.py` (installer).

Apache License 2.0 (file `LICENSE` at the repository root). Idea sources: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
