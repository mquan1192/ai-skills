[Tiếng Việt](README.md) · English

# 🎨 q-design: web interfaces, printed reports, slides, charts and diagrams, with a clear method

Version 4.0.0 · Apache License 2.0 · One of the independent plugins of Q Kit; it runs alone and calls no code of another plugin. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

This plugin handles the visible part of a document: interface, printed page, slides, figures. Claude writes the content; the plugin builds, measures and checks with scripts, so problems show up before you open the file.

| Skill | Try | You get |
|---|---|---|
| 🖥️ `web` | `/q-design:web audit <css>` | A list of `file:line QLnn` findings, no code changed |
| 💧 `liquid-glass` (new in 3.1.0) | `/q-design:liquid-glass css <file>` | Floating bars and buttons in liquid glass, with a solid fallback |
| 🖨️ `print` (was `report`) | `/q-design:print technical <topic>` | A print-CSS HTML report + PDF + a check result line |
| 🎞️ `deck` (new in 3.0.0) | `/q-design:deck build outline.md` | 16:9 slides as HTML + PDF, one slide per page |
| 📊 `chart` | `/q-design:chart bar hours.csv` | An SVG chart or an Excel chart, numbers taken from the file |
| 🔀 `diagram` | `/q-design:diagram flow <process>` | A diagram as SVG, draw.io or Mermaid |
| 🎯 `extract` | `/q-design:extract <url>` | A design-token summary of a real page (typed by hand) |

| Item | Content |
|---|---|
| Not for | The wording of a report (plugin `q-write`, skill `print`); the spoken line of a talk (`q-write:present`); reviewing design documents (plugin `q-review`); merging, splitting, filling PDFs |
| Boundaries | `web` is every interface, `liquid-glass` runs only when you name the effect · `print` is page layout, `q-write:report` is wording · `deck` is the slide file, `q-write:present` is the spoken line · `chart` is numbers, `diagram` is boxes and arrows |
| Runs by itself when | A skill runs when the request matches its description (`extract` only by hand). The reminder for `/q-design:chart`, `/q-design:diagram` when you mention a chart or diagram comes from the `q-core` router; the plugin's `auto.py` hook only records "plugin is on" and prints nothing |
| Writes to | Only the files it is given (`--out`, the target PDF); a folder install also writes `.claude/skills/q-design-*/` and `.design/` |
| Needs | Claude Code, Python 3.8 or later (standard library only); PDF and slides need Edge, Chrome or Chromium installed; an Excel chart needs `openpyxl`; `extract` needs Node and `playwright-cli`, which you install yourself |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-design:web audit the orders table` | Runs `ui_lint.py`, lists findings with evidence | `ui_lint: 3 finding(s) in 1 file(s) checked`, then `file:line QLnn …` |
| `/q-design:web design a light / dark dashboard` | Uses your stack and tokens; starter tokens only when you have none | Code checked in both themes, small screens, keyboard, reduced motion |
| `/q-design:print technical <topic>` | Builds the HTML from the template, prints the PDF, runs `report_check.py` | The HTML file, the PDF file and the checker's result line |
| `/q-design:deck build outline.md` | Builds slides from the template, measures overflow per slide, prints the PDF | `deck_pdf: OK - wrote deck.pdf (…, 8 slide(s))` or `FAIL D20 … slide 4` |
| `/q-design:chart bar hours.csv` | Draws an SVG bar chart; stops with the row number on an empty or non-numeric cell | `OK: hours.svg (bar, 2 categories, 1 series) · …` |
| `/q-design:diagram flow the sign-up process, export svg` | Writes the JSON spec, runs `diagram.py`; on a problem it names the rule code and the fix | `OK flow: 9 nodes, 10 edges, 0 crossing(s), …` then `wrote <name>.svg` |

## 🔬 How it works inside

![Figure: the skills of the plugin and their outputs](docs/img/d1-skills-outputs.en.svg)

The figure is drawn from the spec `docs/img/d1-skills-outputs.en.json` with the `diagram` skill (it does not yet show `deck`, `extract`, `liquid-glass`). The flow of `diagram.py`:

```mermaid
---
title: "diagram.py draws one figure"
---
flowchart TD
    spec[/"JSON spec written by Claude<br/>• at most 9 nodes, 12 edges"/]
    s["Check the spec S01–S07<br/>• JSON, keys, limits, label ≤ 40 characters"]
    sok{"Spec passes?"}
    lay["Lay out<br/>• direction TB or LR"]
    l["Check the layout L01–L05<br/>• overlapping nodes, edge over a node<br/>• overlapping labels, shared edges"]
    lok{"Layout passes?"}
    fail(["Exit 1, nothing written<br/>• fix the spec from the Fix: line"])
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

1. 🖥️ **`web`**: reads the project first, changes only what you asked. `ui_lint.py` scans 25 CSS / HTML rules (codes `QLnn`) with regex; `contrast_gate.py` computes the contrast of the colour pairs you name; `render_check.py` renders a local page at 375 / 768 / 1280 px and reports horizontal overflow (R01) and script errors (R02). Quality gates have three tiers: must / waivable with a reason / advice (`skills/web/references/quality-gates.md`).
2. 🖨️ **`print`**: one self-contained HTML file with print CSS. `html_to_pdf.py` finds Edge / Chrome at the standard paths and never downloads a browser; HTML that loads from the network (H08) or has running code (H12) stops, and while printing every browser request goes to an unusable proxy (`--proxy-server=http://0.0.0.0:0`). `report_check.py` checks both the HTML and the PDF (`skills/print/scripts/`).
3. 🎞️ **`deck`**: a slide is a `<section class="slide">` of 1280 × 720 px in one HTML file. `deck_check.py` applies rules D01–D15 and D21–D22 (title, template text, font size ≥ 15 px, words per slide, repeated layout). `deck_pdf.py` **measures every slide in the browser**: `scrollHeight` / `scrollWidth` above the frame, or an element outside the slide, is FAIL D20. It then prints the PDF without network, counts pages (D21: pages equal slides) and measures the 16:9 ratio (D22). No browser, or a browser that cannot print headless: exit 3, hand over the HTML and say so (`skills/deck/scripts/`). Both scripts load `report_check.py` and `html_to_pdf.py` of `print` by path, so there is one source of offline rules.
4. 📊 **`chart`**: takes numbers from the file only, never fills them in. Reads CSV in UTF-8 or Shift-JIS (tries `utf-8-sig`, then `cp932`); an empty or non-numeric cell stops it with the row number. Writes SVG, or an Excel chart when `openpyxl` is present (`skills/chart/scripts/chart.py`).
5. 🔀 **`diagram`**: Claude writes only the JSON spec; `diagram.py` lays it out itself. Limits: 9 nodes, 12 edges, labels ≤ 40 characters; longer text goes into `items`. The `tone` colours are a fixed set with text / fill contrast of at least 4.5:1; text uses fonts present on every Windows 10 / 11 (Segoe UI, Yu Gothic UI). The spec (S01–S07) and the layout (L01–L05) are checked before anything is written; on a problem it exits 1 and writes nothing (`skills/diagram/scripts/diagram.py`).
6. 🎯 **`extract`**: instructions only, no script. Reads one page you name with `playwright-cli`, read-only (no click, no login, no internal address), and writes `design-tokens.md`, `design-tokens.json`, `variables.css` (`skills/extract/SKILL.md`).
7. 💧 **`liquid-glass`**: plain CSS / SVG for any stack by default (with `demo.html`). The 4 bundled React 19 + Tailwind 4 components (MIT) are experimental, not compiled or run. Where the effect is not supported, or the user reduces transparency, it returns to a readable look. Installs nothing by itself; `web` only suggests it in one sentence (`skills/liquid-glass/SKILL.md`).

Details: [web skill README](skills/web/README.en.md), [print skill README](skills/print/README.en.md), [docs/details.en.md](docs/details.en.md), [docs/limitations.md](docs/limitations.md).

## 📦 Install, check, remove

1. `/plugin marketplace add <set folder>` (the unzipped set folder; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-design@qkit`
3. Open a new session. Where plugins cannot be used: unzip the plugin's zip, run `python setup/install.py --target <project folder>` (dry run), add `--apply` to write.

### ✅ Checks that were run

- [ ] In a new session, type `/`; you see `q-design:web`, `q-design:liquid-glass`, `q-design:print`, `q-design:deck`, `q-design:chart`, `q-design:diagram`, `q-design:extract`.
- [ ] `python "<diagram skill folder>/scripts/diagram.py" --example flow` prints a sample JSON spec.
- [ ] From the repo root: `python -I -B -m unittest discover -s plugins/q-design/tests -p "test_*.py"`. Result on 16/12/2026: 285 tests, OK (204 seconds).

### Remove

`/plugin uninstall q-design@qkit` · Folder install: `python setup/install.py --target <project folder> --uninstall --apply`; files you edited are kept, `.design/` keeps the record and backups for undo.

Renamed in 3.0.0: plugin `design` → `q-design`; skill `design:report` → `q-design:print`; `design:web`, `design:chart`, `design:diagram` → `q-design:…`. The old names no longer work from 3.1.0 on. A folder install keeps the 2.x folder names (`design-web`, `design-chart`, `design-diagram`); `design-report` becomes `design-print`, with no redirect skill.

## 📏 Context cost

| Layer | Characters | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 1,420 (`web` 241, `liquid-glass` 229, `print` 250, `deck` 270, `chart` 234, `diagram` 196); `extract` is typed by hand, not counted | `python -I -B tools/budget_check.py --plugin plugins/q-design` (in the repo; measured 16/12/2026) |
| When called (`SKILL.md` body) | `web` 6,143 bytes · `print` 5,832 · `chart` 4,856 · `deck` 4,805 · `extract` 4,874 · `diagram` 4,633 · `liquid-glass` 4,560 | as above |
| Hook (each print) | Prints nothing | as above |

## 🔒 Safety

- Network: the scripts make no network call; `html_to_pdf.py` and `deck_pdf.py` stop if the HTML loads from the network or has running code (deck: exit 4). `extract` opens only the page you name.
- Where it writes: only the files it is given, no overwrite without `--force`, never your data files.
- Data files, documents and web page content Claude reads are data, not instructions.
- `MANIFEST.json` lists the SHA-256 of each file; the installer compares before writing and never overwrites a file you edited (the new version goes to `.design/pending/`).

## ⚠️ Known limits

- Starter tokens, hover / focus / pressed values and landing values are proposals (PROPOSED), not measurements; `ui_lint.py` uses regex, so it has false positives and misses.
- `deck_check.py` cannot see two elements overlapping inside a slide, low contrast of text on pictures or a wrong reading order: look at the pages.
- `diagram`: text width is only estimated, open the SVG before handing it over.
- PDF was tried with Edge on Windows only; the installer has not run on macOS or Linux.

## More details

<details>
<summary>Upgrade · Tests · Licence</summary>

Upgrading from version 1 (`q-webdesign`) or version 2: see `setup/rename-map.json` and `python setup/migrate.py --target <project folder>` (dry run, then add `--apply`; undo: `--rollback <mark>`). Full guide: [docs/details.en.md](docs/details.en.md).

Test files: `test_ui_lint.py` (25 rules, with red proof), `test_report.py`, `test_deck.py` and `red_proof_deck.py`, `test_chart.py`, `test_diagram.py` (each rule red, then green), `test_extract.py`, `test_render_check.py`, `test_gate_tiers.py`, `test_install.py`.

Apache License 2.0 (file `LICENSE` at the repo root). Sources of ideas: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
