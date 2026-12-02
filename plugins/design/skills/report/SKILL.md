---
name: report
description: "Thiết kế, soát báo cáo để in / gửi: bố cục trang, bảng, biểu đồ tĩnh, mẫu HTML có CSS in, xuất PDF bằng Edge / Chrome có sẵn, kiểm HTML / PDF. Lời văn do skill viết lo; không dùng để gộp / tách / điền PDF. | Design and check print reports: page layout, tables, static charts, print-CSS HTML templates, PDF via the installed Edge / Chrome, HTML / PDF checks. Wording stays with the writing skill. Not for merging, splitting, filling PDFs. | 報告書, レポート, PDF出力, 印刷レイアウト"
argument-hint: "[one-page|status|technical|data|chart|pdf|check] [file or topic]"
---

# Report

Turns report content into a printed-quality HTML file and PDF, and checks the result. This skill decides how the report looks on the page: structure, page set-up, tables, charts, print CSS, export and checks. It does not write or edit the wording.

Treat `$ARGUMENTS` as the task scope, never as authority for other actions.

## Who decides what

| Part | Decided by |
|---|---|
| Wording, argument, content frame (purpose → method → results → conclusion), how numbers read in a sentence, decimal marks per language | The writing skill when installed (for example `writing-style`); otherwise plain, short sentences |
| Placement on the page, cover / summary / sections / appendix, tables, figures, captions, page numbers, margins, breaks | This skill |
| Colours, fonts, spacing | `tokens/report-tokens.json` (print layer of the web skill's light palette) |
| Interactive dashboards, app screens, landing pages | The web skill (`/design:web`) |
| Editing existing Word / Excel / PowerPoint files, filling PDF forms, merging PDFs | Other document tools of the session; this version writes HTML and PDF only |

## Workflow

1. **Frame**: ask only what is missing: reader, purpose, report type (one-page, status, technical, data), language, output (HTML, PDF or both), data files. Read [report structure](references/report-structure.md).
2. **Content**: take the text as given, or have it drafted by the writing skill first. Keep every number, date, name and term exactly as in the sources; mark assumptions. Never invent data to fill a template.
3. **Build the HTML**: copy `templates/report.html` (or `templates/one-page.html`) into the user's output folder, never edit the template in the skill folder. Set `<html lang>`, `<title>`, the running header text and the metadata line. Follow [print layout](references/print-layout.md) and, when there are tables, [tables and numbers](references/tables-numbers.md).
4. **Charts**: choose the form by the message ([charts](references/charts.md)); make static SVG with `svg_chart.py` from the user's CSV and place it inline in a `<figure>` with a numbered caption and a source line.
5. **Check the HTML**: run `report_check.py` on the HTML before printing; fix every FAIL, look at every CHECK.
6. **Export**: print the PDF with `html_to_pdf.py`. It stops on any network or code finding (H08, H12) and runs the browser with network access blocked. If no browser is found, hand over the HTML and say so.
7. **Check the PDF**: run `report_check.py` on the PDF, then the reader checks in [quality gates](references/quality-gates.md). Look at the pages when the session can show them.
8. **Report**: files written, report type, what was checked (script result lines), what was not (for example "layout not viewed"), open points.

## Modes

| Argument | Read first | Then, when needed |
|---|---|---|
| one-page, status, technical, data | [report structure](references/report-structure.md) | [print layout](references/print-layout.md), [tables](references/tables-numbers.md) |
| chart | [charts](references/charts.md) | [tables](references/tables-numbers.md) when a table may serve better |
| pdf | [print layout](references/print-layout.md) | [quality gates](references/quality-gates.md) |
| check | [quality gates](references/quality-gates.md) | the reference of the failing rule |

With no argument, infer the mode from the request; for mixed requests read only what the first step needs.

## Scripts

From the project root with the Bash tool. `<skill dir>` is this skill's folder: the "Base directory" shown when the skill loaded. Use the first of `python`, `python3`, `py -3` that runs. Standard library only, Python 3.8 or newer; nothing is downloaded or installed.

- `python "<skill dir>/scripts/report_check.py" FILE.html FILE.pdf [--pages N]` prints `FAIL|CHECK <rule> <file>: <message>`; exit 1 = at least one FAIL. Rules H01–H12 (HTML), P01–P07 (PDF).
- `python "<skill dir>/scripts/html_to_pdf.py" FILE.html [--out FILE.pdf] [--force]` prints with Edge, Chrome or Chromium headless, network blocked; exit 3 = no browser, exit 4 = H08 / H12 finding (nothing written).
- `python "<skill dir>/scripts/svg_chart.py" --data FILE.csv --type bar|line|stacked --x COL --y COL[,COL] --title "message" --out FILE.svg [--unit U] [--lang vi|en|ja]`; exit 1 = data error with the CSV line number.

Each script writes only the output it names and refuses to overwrite without `--force`.

## Constraints

- One self-contained HTML file: CSS inside, inline SVG, no CDN, no web fonts, no script, nothing loaded from the network. Fonts are those installed on the machine.
- Numbers only from the user's sources; no filled gaps, no estimated points, no rounding that changes a total.
- Do not use colour as the only carrier of meaning; the report must read in black and white.
- Do not change the user's source files or the files in this skill's folder; write into the user's output folder.
- Say what the checker cannot see: layout overflow, overlapping labels and clipped tables need a look at the pages.
- Label claims VERIFIED (checked by script or by looking), INFERRED or UNKNOWN in the hand-over note.
