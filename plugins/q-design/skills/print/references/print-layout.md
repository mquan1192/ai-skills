# Print layout, HTML and PDF output

The HTML file is the master. It is one self-contained file: CSS in a `<style>` element, charts as inline SVG, no web fonts, no CDN, no script. The PDF is printed from it by a browser already on the machine.

## Page set-up (`@page`)

- Size `A4` (portrait) by default; `A4 landscape` for the one-page type and for wide tables. Use `letter` only when the reader asks.
- Margins from the tokens: 20 mm top, 18 mm sides, 22 mm bottom. Keep at least 15 mm on every side so office printers do not clip.
- Running header and page numbers go in page-margin boxes: `@top-left { content: "Short title"; }`, `@bottom-right { content: counter(page) " / " counter(pages); }`. `@page :first` removes the header from page 1. These boxes print in current Edge / Chrome (checked with Edge 155); older browsers drop them silently, so check the PDF.
- The browser's own header and footer (file path, date) are switched off by `html_to_pdf.py`.

## Breaks

| Rule | Where |
|---|---|
| `break-after: avoid` | `h1`–`h3`: a heading never ends a page |
| `break-inside: avoid` | `tr`, `figure`, summary box, any short block that must stay whole |
| `orphans: 3; widows: 3` | `p`, `li` |
| `break-before: page` | Appendix, a new major part of a long report |
| `thead { display: table-header-group; }` | Repeats the table header on every page (checked) |

Add the old `page-break-*` names next to `break-*` when the file may also be printed by an older engine. A table row taller than a page still splits: shorten it.

## Fonts and languages

- Set `<html lang="vi|en|ja">`; the PDF takes its language from it, and the browser picks fonts and line breaking by it. Mark mixed passages with `lang` on the element.
- Use font stacks that end in a generic family. Latin and Vietnamese: `"Segoe UI", "Noto Sans", "Helvetica Neue", Arial, sans-serif`. Japanese: `"Yu Gothic UI", "Yu Gothic", "Hiragino Sans", "Noto Sans CJK JP", sans-serif`. Use the Japanese stack for the whole document when the document language is Japanese (`:lang(ja)`).
- The browser embeds the subset of each font it uses; it falls back per character when a font lacks a glyph. A character no installed font has prints as an empty box: `report_check.py` reports it (P07).
- Body 10.5 pt, small text and captions 9 pt (never below 8 pt), line height about 1.45, line length about 160 mm on A4 portrait.
- Headings: clearly more space above than below (the template uses 8 mm / 2 mm for `h2`), so a heading reads as the start of its section. Keep this ratio when changing the template.

## Colour and black-and-white printing

Status, series and highlights must also differ by text, position, dash pattern or label, not by colour alone. Keep fills light behind text. Thin rules (0.5 pt) print; hairlines below 0.25 pt may vanish.

## HTML to PDF

```bash
python "<skill dir>/scripts/html_to_pdf.py" report.html --out report.pdf
python "<skill dir>/scripts/report_check.py" report.html report.pdf
```

- `html_to_pdf.py` finds Edge, then Chrome, then Chromium (or `--browser PATH`, or `REPORT_BROWSER`), first stops on any H08 / H12 finding (exit 4), then runs it headless with a throw-away profile and network access blocked (host lookup and proxy), and writes the PDF through a temporary file. It never downloads or installs anything and never overwrites without `--force`. Exit 3 = no browser: say so and hand over the HTML.
- The PDF is tagged and carries the document title and language when the HTML has them.

## Limits of the browser path

- No page numbers inside a contents list or cross-references ("see page 7"): Chromium does not support `target-counter()`. Write section numbers instead.
- No footnotes at the page foot (`float: footnote`); use endnotes or notes under the table.
- No CMYK, no PDF/A, no PDF/UA claim. For those, a dedicated print engine is needed; the user installs it, the skill does not.
- Layout problems (text overflow, a table wider than the page, overlapping labels) are not visible to the checker; look at the pages. When an image of the pages can be made (a PDF tool of the session, or a screenshot of the HTML), check page 1, one table page and the last page.
