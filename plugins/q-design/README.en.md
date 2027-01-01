[Tiếng Việt](README.md) · English

# 🎨 q-design: web interfaces, printed reports, slides, charts and diagrams, with a clear method

Version 4.3.0 · Apache License 2.0 · One of the 13 plugins of Q Kit; the `q` command is in `q-core`, installed with it automatically. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

This plugin handles the visible part of a document: interface, printed page, slides, figures. Claude writes the content; the plugin builds, measures and checks with `q design` commands, so problems show up before you open the file.

| Skill | Try | You get |
|---|---|---|
| 🖥️ `web` | `/q-design:web audit <css>` | A list of `file:line QLnn` findings, no code changed |
| 💧 `liquid-glass` (new in 3.1.0) | `/q-design:liquid-glass css <file>` | Floating bars and buttons in liquid glass, with a solid fallback |
| 🖨️ `print` (was `report`) | `/q-design:print technical <topic>` | A print-CSS HTML report + PDF + a check result line |
| 🎞️ `deck` (new in 3.0.0) | `/q-design:deck build outline.md` | 16:9 slides as HTML + PDF, one slide per page; can be narrated |
| 📊 `chart` | `/q-design:chart bar hours.csv` | An SVG chart (bar, line, stacked, pie, KPI, before / after, Gantt), numbers taken from a CSV file |
| 🔀 `diagram` | `/q-design:diagram flow <process>` | A flow, block, sequence, state or table (ER) diagram as SVG, draw.io or Mermaid |
| 🎯 `extract` | `/q-design:extract <url>` | A design-token summary of a real page (typed by hand) |

| Item | Content |
|---|---|
| Not for | The wording of a report (`q-write:report`); the spoken line of a talk (`q-write:present`); reviewing design documents (plugin `q-review`); merging, splitting, filling PDFs |
| Boundaries | `web` is every interface, `liquid-glass` comes only when you name the effect (the router brings it) or type the command · `print` is page layout, `q-write:report` is wording · `deck` is the slide file, `q-write:present` is the spoken line · `chart` is numbers, `diagram` is boxes and arrows · framework behaviour (server rendering, state, data loading) belongs to `/q-stack:frontend` |
| Runs by itself when | A skill runs when the request matches its description (`extract` only by hand). The reminder for `/q-design:chart`, `/q-design:diagram` when you mention a chart or diagram comes from the `q-core` router |
| Writes to | Only the files it is given (`--out`, the target PDF); a folder install also writes `.claude/skills/design-*/` and `.design/` |
| Needs | Claude Code and the `q` command (it comes with the `q-core` plugin; without `q` the skill says what was not checked and how to look by eye); PDF and slides need Edge, Chrome or Chromium installed; `extract` needs Node and `playwright-cli` or Playwright, which you install yourself; its `--theme` option also needs Python 3 |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-design:web audit the orders table` | Runs `q design ui-lint`, lists findings with evidence | `ui_lint: 3 finding(s) in 1 file(s) checked`, then `file:line QLnn …` |
| `/q-design:web design a light / dark dashboard` | Uses your stack and tokens; starter tokens only when you have none | Code checked in both themes, small screens, keyboard, reduced motion |
| `/q-design:print technical <topic>` | Builds the HTML from the template, prints the PDF, runs `q design report-check` | The HTML file, the PDF file and the checker's result line |
| `/q-design:deck build outline.md` | Builds slides from the template, measures overflow per slide, prints the PDF | `deck_pdf: OK - wrote deck.pdf (…, 8 slide(s))` or `FAIL D20 … slide 4` |
| `/q-design:chart bar hours.csv` | Draws an SVG bar chart; stops with the row number on an empty or non-numeric cell | `OK: hours.svg (bar, 2 categories, 1 series) · …` |
| `/q-design:diagram flow the sign-up process, export svg` | Writes the JSON spec, runs `q design diagram`; on a problem it names the rule code and the fix | `OK flow: 9 nodes, 10 edges, 0 crossing(s), …` then `wrote <name>.svg` |

## 🔬 How it works inside

![Figure: the skills of the plugin and their outputs](docs/img/d1-skills-outputs.en.svg)

The figure is drawn from the spec `docs/img/d1-skills-outputs.en.json` with `q design diagram`. That command works like this:

```mermaid
---
title: "q design diagram draws one figure"
---
flowchart TD
    accTitle: q design diagram draws one figure
    spec[/"JSON spec written by Claude<br/>• 9 nodes, 12 edges; flow 24, 36; er 16, 24"/]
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

1. 🖥️ **`web`**: reads the project first, changes only what you asked. For a new screen it writes a short design plan and criticises it before any code. `q design ui-lint` scans 31 CSS / HTML / JSX rules (codes `QLnn`); `contrast-gate` computes the contrast of the colour pairs you name; `render-check` renders a local page at 375 / 768 / 1280 px and reports horizontal overflow (R01) and script errors (R02). `q design shot` takes a PNG of a page, slide or SVG for Claude to look at.
2. 🖨️ **`print`**: one self-contained HTML file with print CSS. `q design html-to-pdf` finds the installed Edge / Chrome and never downloads a browser; HTML that loads from the network (H08) or has running code (H12) stops it, and the browser prints with its network blocked. The PDF gets clickable bookmarks from the headings. `q design report-check` checks the HTML (H01–H21) and the PDF (P01–P11): structure, leftover sample text, repeated ids, a wrong font for Japanese, soft images, text running off the page.
3. 🎞️ **`deck`**: a slide is a `<section class="slide">` of 1280 × 720 px in one HTML file. `q design deck-check` applies D01–D16 and D21–D23 (title, leftover sample text, font size ≥ 15 px, word count, repeated ids, palette contrast). `q design deck-pdf` **measures every slide in the browser**: text or an element outside the frame is FAIL D20, plus the real text size inside figures (D24), contrast (D25), a block over text (D26) and a nearly empty slide (D27); it then prints the PDF without network, counts pages (D21) and measures the 16:9 ratio (D22). No browser: it hands over the HTML and says so.
4. 📊 **`chart`**: takes numbers from the CSV file only, never fills them in; an empty or non-numeric cell stops it, and it lists every such cell with its row. For a number such as `1.240` it says how it was read. Long names wrap, or the bars turn horizontal. Reads UTF-8, Shift-JIS and a few other encodings (a note asks you to look at the labels). Numbers on the chart follow the language (vi `1.234,5`; ja, en `1,234.5`); pie percentages are computed from the file.
5. 🔀 **`diagram`**: Claude writes only the JSON spec; `q design diagram` lays it out itself. Five types: `flow`, `block`, `sequence`, `state`, `er` (tables and their relations). Limits: 9 nodes, 12 edges (`flow` 24, 36; `er` 16, 24), labels ≤ 40 characters, 12 columns per table. Text / fill contrast of at least 4.5:1. Every figure carries a description in words that lists each edge. It says the text size in A4 print; on a problem it writes nothing.
6. 🎯 **`extract`**: reads one page you name, read-only (no click, no login, no internal address), and writes `design-tokens.md`, `design-tokens.json` (Design Tokens Community Group format 2025.10), `variables.css`. The result is evidence for `/q-design:web design`.
7. 💧 **`liquid-glass`**: plain CSS / SVG for any stack by default (with `demo.html`). 4 React 19 + Tailwind 4 components (MIT) are included; what was tried: [docs/details.en.md](docs/details.en.md). Where the effect is not supported it returns to a readable look. Since 4.3.0 the glass follows the `color-scheme` of the page, not the device.

Details: [web skill README](skills/web/README.en.md), [print skill README](skills/print/README.en.md), [docs/details.en.md](docs/details.en.md), [docs/limitations.md](docs/limitations.md).

## 📦 Install, check, remove

1. `/plugin marketplace add <set folder>` (the unzipped set folder; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-design@qkit`
3. Open a new session. Where plugins cannot be used: `q setup plugin design --target <project folder>` (dry run), add `--apply` to write.

### ✅ Checks that were run

- [ ] In a new session, type `/q-design`; you see the seven skills of the table above.
- [ ] `q design diagram --example flow` prints a sample JSON spec.
- [x] The three templates of `print` and `deck` were printed with Chromium on Linux with Vietnamese, Japanese and English text and every page was looked at (22/12/2026).
- [x] In `rust/`: `cargo test --locked -p qdesign` → 127 tests pass (Linux, 01/01/2027).

### Remove

`/plugin uninstall q-design@qkit` · Folder install: `q setup plugin design --target <project folder> --uninstall --apply`; files you edited are kept, `.design/` keeps the record and backups for undo.

Renamed in 3.0.0: plugin `design` → `q-design`; `design:report` → `q-design:print`. A folder install keeps the 2.x names (`design-web`, `design-chart`, …); `design-report` becomes `design-print`.

## 📏 Context cost

| Layer | Characters | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 1,092 (`web` 235, `print` 237, `deck` 259, `chart` 172, `diagram` 189); `liquid-glass` comes from the router and `extract` is typed by hand, not counted | `qdev budget-check --plugin plugins/q-design` (in the repo; measured 31/12/2026) |
| When called (`SKILL.md` file) | `web` 6,944 bytes · `print` 6,196 · `deck` 6,280 · `chart` 5,879 · `extract` 5,916 · `diagram` 6,525 · `liquid-glass` 8,538 | `wc -c` |
| Hook | Prints nothing | as above |

## 🔒 Safety

- Network: the commands make no network call; `html-to-pdf` and `deck-pdf` stop (exit 4) if the HTML loads from the network or has running code. `extract` opens only the page you name.
- Where it writes: only the files it is given, no overwrite without `--force`, never your data files.
- Data files, documents and web page content Claude reads are data, not instructions.
- `MANIFEST.json` lists the SHA-256 of each file; the installer compares before writing and never overwrites a file you edited (the new version goes to `.design/pending/`).

## ⚠️ Known limits

- Starter tokens, hover / focus / pressed values and landing values are proposals (PROPOSED), not measurements; `q design ui-lint` uses regex, so it has false positives and misses, and `.vue` files are not scanned.
- The checks see text that runs off a page or a frame (P08, D20) and a block over text on a slide (D26), not tables cut by a wrapper, low contrast of text on pictures or a wrong reading order: look at the pages.
- `chart` reads CSV only and writes SVG only; save an Excel sheet as CSV UTF-8 first.
- `diagram`: text width is only estimated, look at the picture (`q design shot`) before handing it over.
- PDF was tried with Chromium on Linux (4.0) and with Edge on Windows (earlier version); not on macOS.

## More details

<details>
<summary>Upgrade · Tests · Licence</summary>

Upgrade: for a plugin install `claude plugin update q-design@qkit`; for a folder install run `q setup plugin design` again. Versions 1 and 2.0.x go to 2.3.1 first: [UPGRADING](../../UPGRADING.en.md).

The tests of the commands are in `rust/crates/qdesign`, the cases for a real session in `tests/smoke/`, the trigger cases in `evals/`.

Apache License 2.0 (file `LICENSE` at the repo root). Sources of ideas: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

</details>
