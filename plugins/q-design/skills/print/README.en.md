[Tiếng Việt](README.md) · English

# print: printable reports, HTML and PDF, with a check command

Skill of the `q-design` plugin, version 4.3.0. Paths in this README start at the skill folder (`plugins/q-design/skills/print/`) unless said otherwise.

## 1. What it does, when to use it

`print` turns report content into one self-contained HTML file with print CSS, and a PDF printed by the Edge, Chrome or Chromium already on the machine. Charts are static SVG drawn from a CSV file. The `q` command checks the HTML and the PDF before hand-over. The skill decides how the report looks on paper; it does not write or edit the wording.

| Part | Decided by |
|---|---|
| Wording, argument, content frame, how numbers read in a sentence | The writing skill (for example `/q-write:report`) when installed; otherwise short, plain sentences |
| Place on the page, tables, figures, captions, page numbers, margins, breaks | This skill |
| Colours, fonts, spacing | `tokens/report-tokens.json` |
| Pie, Gantt, KPI, before / after charts | Skill `chart` (`/q-design:chart`) |
| 16:9 slides | Skill `deck` (`/q-design:deck`) |
| Interactive dashboards, app screens, landing pages | Skill `web` (`/q-design:web`) |
| Editing existing Word / Excel / PowerPoint files, filling PDF forms, merging PDFs | Other document tools; this skill writes HTML and PDF only |

Prompts that start it (`plugins/q-design/evals/print.triggers.json`):
- "Turn these notes into a one-page status report I can hand over on paper."
- "Make a data report from metrics.csv with a summary table and a line chart, formatted for A4 printing."
- "Bảng trong báo cáo bị cắt đôi giữa hai trang khi in, chỉnh ngắt trang lại giúp mình"

| Install | Call |
|---|---|
| Plugin | `/q-design:print [one-page\|status\|technical\|data\|chart\|pdf\|check] [file or topic]` |
| Folder install | `/design-print …` (skill in `.claude/skills/design-print/`) |

With no argument the skill infers the mode from the request.

## 2. How it works

```
content + CSV files
   │ 1. frame: reader, purpose, report type, language, output
   │ 2. content: numbers, dates, names, terms kept as they are
   │ 3. copy templates/report.html or one-page.html into your output folder
   │ 4. charts: q design svg-chart → SVG inline in <figure>
   │ 5. q design report-check on the HTML   (fix every FAIL, look at every CHECK)
   │ 6. q design html-to-pdf                (stops on H08 / H12; browser has no network)
   │ 7. q design report-check on the PDF + the reader checks
   ▼ 8. report: files written, report type, what was checked, what was not, open points
```

| Report type | Parts in order | Length |
|---|---|---|
| One page (`one-page.html`) | Background · Current state · Goal · Analysis · Actions · Follow-up | Exactly 1 page, landscape |
| Status | Summary · Progress against plan (table) · Risks and issues · Next period | 1–3 pages |
| Technical (`report.html`) | Summary · Purpose and scope · Method and data · Results · Conclusion and next steps · Appendix | 3–20 pages |
| Data | Summary · Key numbers (3–6) · One section per group of numbers · Definitions and sources | 2–10 pages |

A template required by the reader wins. The skill never invents numbers to fill a template and never changes your source files or the files in the skill folder.

## 3. Technology

Three subcommands of `q` (it comes with the `q-core` plugin), run from the project root; nothing is downloaded or installed:

| Command | Job | Exit code |
|---|---|---|
| `q design report-check FILE.html FILE.pdf [--pages N] [--quiet]` | Checks HTML (H01–H21) and PDF (P01–P11); prints `FAIL\|CHECK\|WAIVED <rule> <file>: <message>` | 0 no FAIL · 1 a FAIL · 2 usage error |
| `q design html-to-pdf FILE.html [--out FILE.pdf] [--browser PATH] [--timeout 120] [--force] [--net-log FILE.json]` | Prints the PDF with a headless browser | 0 written · 1 conversion error · 2 usage error · 3 no browser · 4 H08 / H12 found, nothing written |
| `q design svg-chart --data FILE.csv --type bar\|line\|stacked --x COL --y COL[,COL] --title "…" --out FILE.svg [--unit U] [--source TEXT] [--lang vi\|en\|ja] [--horizontal] [--highlight NAME] [--drop-total] [--hide-title] [--width-mm N] [--height-mm N] [--tokens FILE] [--decimal-comma] [--allow-gaps] [--force]` | Draws bar, grouped bar (several `--y` columns), line and stacked bar charts | 0 written · 1 data error (with the CSV line) · 2 usage error |

- **Browser**: searched in this order: `--browser`, the environment variable `REPORT_BROWSER`, then the installed Edge, Chrome or Chromium.
- **Templates**: `templates/report.html`, `templates/one-page.html` (CSS in `<style>`, `@page`, page numbers in the margin).
- **Print tokens**: `tokens/report-tokens.json` (PROPOSED): colours copied from the light palette of the `web` skill, type sizes in pt, page and spacing in mm.

## 4. Points worth knowing

- **One self-contained HTML file**: CSS inside, inline SVG, no CDN, no web font, no script; the fonts are those installed on the machine.
- **Vietnamese and Japanese text**: set `lang` on the page (and on a passage in another language) and the template switches font, line height and line breaking: Vietnamese headings get room for stacked accents, Japanese text gets a Japanese font and strict line breaking.
- **Network blocked twice while printing**: `html-to-pdf` stops before opening the browser when the HTML loads from the network (H08) or holds code (H12); the browser runs with a temporary profile and cannot reach the network. `--net-log` writes the network log for a check.
- **Safe writing**: prints to a temporary file and replaces the target only when that file is a PDF; no overwrite without `--force`.
- **Numbers true to the source**: every drawn value is a cell of the CSV. An empty or non-numeric cell stops the command with the line number; `--allow-gaps` leaves a gap and says so in the note under the chart. Numbers on the chart follow the language of `--lang` (Vietnamese `1.234,5`; English and Japanese `1,234.5`). Bar axes start at 0, at most 6 series, and lines also differ in dash pattern so they read in black and white.
- **Check rules** (full table with tiers and fixes: `references/quality-gates.md`):
  - HTML H01–H21: language, document title, heading order, tables, text alternatives, captions, network resources, `@page`, code, the meta block and parts, template classes, repeated ids (H18), a total row that is not the sum of its column (H19), a column of sentences without its class (H20), sample text of the template that is left (H21); H19 and H20 are only a CHECK.
  - PDF P01–P11: page count, language, title, embedded fonts, tags for screen readers, empty boxes instead of characters (P07), text that runs off the page or is cut (P08), Japanese text drawn with a Chinese or Korean font (P09), images below 200 px per printed inch (P10), digits stored under private codes that other readers copy as nonsense (P11).
- **Page breaks**: no heading alone at a page foot; table rows, figures and the summary box are not cut; table headers repeat on every page, a total row is printed once, at the end of the table. A4 portrait by default, A4 landscape for one-page reports and wide tables. The PDF has bookmarks from the headings.
- **Tables with many columns**: cells of the column of sentences carry the class `text`; that column gets the free width, the short columns fit their longest value and never wrap. A table of 26 rows or more has lower rows.
- **Numbers in tables**: rounding for display only, totals from unrounded values; a missing value is "–" or "n/a" with a note, never 0.

## 5. Install

Needs: Claude Code, the `q-core` plugin (it holds the `q` command and is installed automatically), and Edge, Chrome or Chromium for the PDF.

1. `/plugin marketplace add mquan1192/ai-skills`
2. `/plugin install q-design@qkit` (`print`, `web` and the other skills of the plugin come together)
3. Open a new session; type `/` and look for `q-design:print`.

Where plugins cannot be used: `q setup plugin design --target <project>` (dry run), add `--apply` to write. Removal, undo and upgrades from older versions: [plugin README](../../README.en.md), [UPGRADING](../../../../UPGRADING.en.md).

## 6. Configuration, limits, troubleshooting, tests

### Configuration
No configuration key of its own. The environment variable `REPORT_BROWSER` (browser path) can be set.

### Limits (`plugins/q-design/docs/limitations.md` § 5)
- Writes HTML and PDF only.
- Printed and looked at with Microsoft Edge 155 on Windows 10 (earlier version) and Chromium 159 on Linux (2026-12-22). Not run: macOS, older browser versions; the new template fonts were not viewed on Windows.
- Not supported by the browser path: page numbers in a contents list or cross-references, footnotes at the page foot, CMYK, PDF/A, PDF/UA.
- P08 measures where a run of text starts, not its width: overlapping labels and tables cut by a wrapper still need a look at the pages.
- P09 knows Chinese and Korean fonts by name; a font it does not know is not reported.
- `svg-chart`: label width is estimated, so very long category labels may overlap.
- Linux as root: Chromium does not start with its sandbox on; use a normal account.

### Troubleshooting

| Symptom | What to do |
|---|---|
| `html-to-pdf` exits with 3 | No browser found: install Edge / Chrome / Chromium, or point to it with `--browser` or `REPORT_BROWSER`. The skill hands over the HTML |
| Exit 4, no PDF | The HTML loads from the network or holds code: run `q design report-check` to see the H08 / H12 lines and put the resources inside the file |
| The PDF is not overwritten | Add `--force` |
| P07 reports empty boxes | No installed font has that character; change the font stack or the character |
| P09 reports Japanese text | Keep the font stack of the template, or install a Japanese font (Noto Sans CJK JP, IPAexGothic) |
| `svg-chart` stops at a CSV line | Empty or non-numeric cell; fix the cell, or use `--allow-gaps` / `--decimal-comma` |

### Tests
- `cargo test --locked -p qdesign` (in `rust/`): the tests of the design commands, with the report check, charts and PDF export.
- `qdev check`: every repository check.
- Trigger prompts: `plugins/q-design/evals/print.triggers.json`.
