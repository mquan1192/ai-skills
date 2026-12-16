[Tiếng Việt](README.md) · English

# report: printable reports, HTML and PDF, with a checker

A skill of the `q-design` plugin, version 3.1.0 (the skill exists since 2.0.0; old name `report`). Paths in this README are relative to the skill folder (`plugins/q-design/skills/print/`) unless stated otherwise.

## 1. What it does, when to use it

`print` turns report content into one self-contained HTML file with print CSS and a PDF printed by the Edge, Chrome or Chromium already on the machine. Charts are static SVG drawn from a CSV file. A script checks the structure of the HTML and the PDF before hand-over. The skill decides how the report looks on paper: layout, page set-up, tables, charts, print CSS, export and checks. It does not write or edit the wording.

| Part | Decided by |
|---|---|
| Wording, argument, content frame, how numbers read in a sentence, decimal marks per language | The writing skill (for example `q-write:edit`) when installed; otherwise plain, short sentences |
| Placement on the page, cover / summary / sections / appendix, tables, figures, captions, page numbers, margins, breaks | This skill |
| Colours, fonts, spacing | `tokens/report-tokens.json` |
| Interactive dashboards, app screens, landing pages | The `web` skill (`/q-design:web`) |
| Editing existing Word / Excel / PowerPoint files, filling PDF forms, merging PDFs | Other document tools; this version writes HTML and PDF only |

Trigger examples (`plugins/q-design/evals/print.triggers.json`):
- "Turn these notes into a one-page status report I can hand over on paper."
- "Make a data report from metrics.csv with a summary table and a line chart, formatted for A4 printing."
- "Bảng trong báo cáo bị cắt đôi giữa hai trang khi in, chỉnh ngắt trang lại giúp mình"

| Install type | Command |
|---|---|
| Plugin | `/q-design:print [one-page\|status\|technical\|data\|chart\|pdf\|check] [file or topic]` |
| Folder install | `/design-print …` (skill in `.claude/skills/design-print/`) |

Examples (plugin README): `/q-design:print technical <topic>` · `/q-design:print chart hours.csv` · `/q-design:print check report.pdf`. With no argument the skill infers the mode from the request.

## 2. How it works

```
content + CSV files
   │ 1. frame: reader, purpose, report type, language, output
   │ 2. content: numbers, dates, names and terms kept exactly
   │ 3. copy templates/report.html or one-page.html into your output folder
   │ 4. charts: svg_chart.py → SVG placed inline in a <figure>
   │ 5. report_check.py report.html      (fix every FAIL, look at every CHECK)
   │ 6. html_to_pdf.py report.html       (stops on H08 / H12; browser network blocked)
   │ 7. report_check.py report.pdf + the reader checks
   ▼ 8. hand-over: files written, report type, what was checked, what was not, open points
```

Workflow (from `SKILL.md`):
1. **Frame**: ask only what is missing: reader, purpose, type (one-page, status, technical, data), language, output (HTML, PDF or both), data files.
2. **Content**: take the text as given, or have the writing skill draft it first. Never invent data to fill a template.
3. **Build the HTML**: copy the template into your output folder (never edit the template in the skill folder); set `<html lang>`, `<title>`, the running header text and the metadata line.
4. **Charts**: choose the form by the message (`references/charts.md`); static SVG from the CSV, with a numbered caption and a source line.
5. **Check the HTML**, 6. **Export**, 7. **Check the PDF** with the scripts in section 3. No browser found → hand over the HTML and say so.
8. **Hand-over note**: files written, what was checked (script result lines), what was not (for example "layout not viewed").

| Report type | Parts, in order | Length |
|---|---|---|
| One-page (`one-page.html`) | Background · Current state · Goal · Analysis · Actions · Follow-up | Exactly 1 page, landscape |
| Status | Summary · Progress against plan (table) · Risks and issues · Next period | 1–3 pages |
| Technical (`report.html`) | Summary · Purpose and scope · Method and data · Results · Conclusion and next steps · Appendix | 3–20 pages |
| Data | Summary · Key figures (3–6) · One section per figure group · Definitions and sources | 2–10 pages |

(`references/report-structure.md`; a fixed format the reader asks for wins.)

Input: your content and CSV files. Output: HTML, PDF and SVG files in the folder you name. The skill never changes your source files or the files in the skill folder.

## 3. Technologies

Three scripts, run from the project root: `python "<skill dir>/scripts/<script>.py" …` (`<skill dir>` is the "Base directory" Claude Code shows when the skill loads; use the first of `python`, `python3`, `py -3` that runs). All three use the standard library only, Python 3.8 or newer, and download or install nothing.

| Script | Job | Standard library used | Exit codes |
|---|---|---|---|
| `scripts/report_check.py FILE.html FILE.pdf [--pages N] [--quiet]` | Structure check of HTML (H01–H17: meta block and parts, closed class set, waivers) and PDF (P01–P07); prints `FAIL\|CHECK\|WAIVED <rule> <file>: <message>` | `html.parser`, `re`, `zlib` | 0 no FAIL · 1 at least one FAIL · 2 usage error |
| `scripts/html_to_pdf.py FILE.html [--out FILE.pdf] [--browser PATH] [--timeout 120] [--force] [--net-log FILE.json]` | Prints the PDF with a headless browser | `subprocess`, `tempfile`, `shutil`, `pathlib`, `importlib.util` | 0 written · 1 conversion failed · 2 usage error · 3 no browser · 4 H08 / H12 finding, nothing written |
| `scripts/svg_chart.py --data FILE.csv --type bar\|line\|stacked --x COL --y COL[,COL] --title "…" --out FILE.svg [--unit U] [--source TEXT] [--lang vi\|en\|ja] [--decimal-comma] [--allow-gaps] [--force]` | Bar, grouped bar (several `--y` columns), line and stacked-bar charts | `csv`, `json`, `math`, `xml.sax.saxutils` | 0 written · 1 data error (with the CSV line number) · 2 usage error |

Other parts:
- **Browser**: Microsoft Edge, Google Chrome or Chromium already installed. Search order: `--browser`, the environment variable `REPORT_BROWSER`, Edge, Chrome, Chromium at the usual install paths, then `PATH` (a match in the current folder is ignored).
- **Templates**: `templates/report.html`, `templates/one-page.html` (CSS in `<style>`, `@page`, page-margin boxes with `counter(page)` / `counter(pages)`).
- **Print tokens**: `tokens/report-tokens.json` (PROPOSED): colours copied from the light palette of the `web` skill (key `fromWeb`), type sizes in pt, page and spacing in mm.
- **No hook.**

## 4. Notable processing and design points

- **One self-contained HTML file**: CSS inside, inline SVG, no CDN, no web fonts, no script, nothing loaded from the network; fonts are those installed on the machine (`references/print-layout.md`).
- **Two network barriers when printing**: (1) before the browser starts, `html_to_pdf.py` runs rule H08 (network resources: `http(s)`, `//host`, UNC paths, `file://host`, CSS `url()` / `@import`, meta refresh) and H12 (code: `<script>`, `on…` attributes, `javascript:`, `<iframe>`, `<object>`, `<embed>`); any finding stops it with exit 4. (2) The browser runs with a throw-away profile, every host lookup mapped to "not found" (`--host-resolver-rules=MAP * ~NOTFOUND`), every request (loopback included) sent to an unusable proxy, and updates, sync and extensions off. `--net-log` writes the network log for a check.
- **Safe writes**: it prints into a temporary file next to the target and replaces the target only when the temporary file is a PDF, so a failed run keeps the old file. An existing PDF is not overwritten without `--force`. The throw-away profile is removed after the run. The browser's own header and footer are off.
- **Numbers from the source only** (`svg_chart.py`): every plotted value is a CSV cell; nothing is filled, rounded into new values or smoothed. An empty or non-numeric cell stops the script with its line number; `--allow-gaps` leaves gaps and the source note says so. The decimal mark is `.` by default; `--decimal-comma` reads `1234,5`. Thousands separators are not guessed. The value axis of bar and stacked charts starts at 0. At most 6 series; line series also differ by dash pattern so the chart reads in black and white. Every chart has a `<title>`, a `<desc>` with the plotted numbers, and a source note that is never dropped. CSV: UTF-8 (with or without BOM) or Shift-JIS (cp932).
- **HTML rules** (`report_check.py`): H01 no `lang` · H02 no `<title>` · H03 skipped heading level · H04 table without `<thead>` / `<th>` · H05 merged cells in the table body · H06 image without `alt`, SVG without `<title>` · H07 figure / table without caption (CHECK) · H08 network resource · H09 no `@page` · H10 `font-family` without a generic family at the end (CHECK) · H11 numeric column not right aligned (CHECK) · H12 code or embedded documents.
- **PDF rules**: P01 not a PDF (encrypted: CHECK) · P02 no pages, or a page count other than `--pages` · P03 no document language (`/Lang`) · P04 no title · P05 font not embedded · P06 untagged PDF (weaker for screen readers) · P07 characters drawn with the missing glyph (print as empty boxes). The PDF reader handles plain and compressed objects and object streams.
- **Page breaks** (`references/print-layout.md`): `h1`–`h3` never end a page; table rows, figures and summary boxes stay whole; `orphans` / `widows` 3; table headers repeat on every page (`thead { display: table-header-group; }`). A4 portrait by default, A4 landscape for the one-page type and wide tables; margins 20 mm top, 18 mm sides, 22 mm bottom.
- **Numbers in tables** (`references/tables-numbers.md`): round only for display, totals from unrounded values; a missing value is "–" or "n/a" with a note, never 0; negative values with a minus sign, not colour alone.
- **Hand-over labels**: VERIFIED (checked by script or by looking), INFERRED, UNKNOWN.

## 5. Install

Needs: Claude Code; Python 3.8+ for the scripts; Edge, Chrome or Chromium installed for PDF export.

**The `q-design` plugin alone** (`print`, `web` and the other skills of the plugin come together):
1. `/plugin marketplace add <bundle folder>` (the unzipped `qkit-v3.1.0.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-design@qkit`
3. Open a new session; type `/` and look for `q-design:print`.

**Folder install**, from the plugin folder: `python setup/install.py --target <project>` (dry run), add `--apply`. The skill is copied into `.claude/skills/design-print/` (14 files) and called with `/design-print`. Install state lives in `.design/`; the installer checks SHA-256 against `MANIFEST.json` and never edits `CLAUDE.md` or `settings.json`. Remove: `--uninstall --apply`; undo: `--rollback <stamp>`.

**With the other plugins**: no other plugin is needed. With `q-write` installed, the report wording is decided by that plugin; this skill does not call it. Print colours come from the light palette of the `web` skill of the same plugin; a test keeps them equal.

**Portable package (Windows x64)**: `qkit-v3.1.0-portable.zip` holds an embedded Python 3.12 and the plugin zip; `install-all.cmd --target <project> q-design` (dry run), add `--apply`. A browser must still be on the machine.

**From version 1**: the skill is new in 2.0.0 and version 1 has no such skill. A project still on version 1 goes to 3.0.1 first, then to 3.1.0 ([UPGRADING](../../../../UPGRADING.en.md)). From 2.x: `/design:report` becomes `/q-design:print`, and folder `design-report` becomes `design-print`.

## 6. Configuration, limits, troubleshooting, tests

### Configuration
No configuration key of its own. The environment variable `REPORT_BROWSER` (browser path) can be set for `html_to_pdf.py`. `.qkit.json` (`mode`, `language`, `approver`) does not change how the skill works.

### Limits (`plugins/q-design/docs/limitations.md` § 5)
- Writes HTML and PDF only; DOCX and XLSX are planned for a later version; PowerPoint is not planned.
- Checked with Microsoft Edge 155 on Windows 10 only. Not run: Chrome, Chromium, macOS, Linux, older browser versions.
- Not supported by the browser path (from public documentation, not tested): page numbers in a contents list or cross-references (`target-counter()`), footnotes at the page foot, CMYK, PDF/A, PDF/UA.
- `report_check.py` reads structure, not layout: text overflow, a table wider than the page, overlapping chart labels and clipped content are not detected. Look at the pages.
- H08 does not read a local SVG or image that the HTML references; the browser's network block still applies to it. Edge still opens a UDP socket to test IPv6, which sends no packet.
- On timeout only the main browser process is stopped; a profile folder `report-pdf-*` may remain in the temporary folder.
- `svg_chart.py`: bar, grouped bar, line and stacked bar only; label width is estimated, so very long category labels may overlap.
- `/q-design:print` was not run through a real Claude Code session in this version.

### Troubleshooting

| Symptom | What to do |
|---|---|
| `html_to_pdf.py` exits with 3 | No browser found: install Edge / Chrome / Chromium, or point to it with `--browser` or `REPORT_BROWSER`. The skill hands over the HTML |
| Exit 4, no PDF | The HTML loads from the network or holds code: run `report_check.py` to see the H08 / H12 lines and put the resources inside the file |
| The PDF is not overwritten | Add `--force` |
| P07 reports empty boxes | No installed font has that character; change the font stack or the character |
| `svg_chart.py` stops at a CSV line | Empty or non-numeric cell, or a thousands separator; fix the cell, or use `--allow-gaps` / `--decimal-comma` |

### Tests
From the repository root:
- `python -B plugins/q-design/tests/test_report.py`: skill structure, token sync with `web`, every `report_check.py` rule, `svg_chart.py`, PDF export when a browser is present. Without a browser the export tests are skipped with the reason printed; set `REPORT_SKIP_BROWSER=1` to skip them on purpose.
- `python -B plugins/q-design/tests/test_install.py`: the installer.
- `python tools/check.py`: every repository check.
- Prompts for a manual activation check (against `web` and `q-write`): `plugins/q-design/tests/report_triggers.json`, `plugins/q-design/evals/print.triggers.json`.
