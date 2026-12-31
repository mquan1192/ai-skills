# Print layout, HTML and PDF output

The HTML file is the master. It is one self-contained file: CSS in a `<style>` element, charts as inline SVG, no web fonts, no CDN, no script. The PDF is printed from it by a browser already on the machine.

## Page set-up (`@page`)

- Size `A4` (portrait) by default; `A4 landscape` for the one-page type and for wide tables. Use `letter` only when the reader asks.
- Margins from the tokens: 20 mm top, 18 mm sides, 22 mm bottom. Keep at least 15 mm on every side so office printers do not clip.
- Running header and page numbers go in page-margin boxes: `@top-left { content: "Short title"; }`, `@bottom-right { content: counter(page) " / " counter(pages); }`. `@page :first` removes the header from page 1. These boxes print in current Edge / Chrome; older browsers drop them silently, so check the PDF. They do not take the font of `body`: the template sets `font-family` in `@page` through `--page-font`; keep that line.
- The browser's own header and footer (file path, date) are switched off by `q design html-to-pdf`.

## Breaks

| Rule | Where |
|---|---|
| `break-after: avoid` | `h1`–`h3`: a heading never ends a page |
| `break-inside: avoid` | `tr`, `figure`, summary box, any short block that must stay whole |
| `orphans: 3; widows: 3` | `p`, `li` |
| `break-before: page` | Appendix, a new major part of a long report |
| `thead { display: table-header-group; }` | Repeats the table header on every page (checked) |
| `tfoot { display: table-row-group; }` | Prints the total once, after the last row. Without it the grand total stands at the foot of every page (checked) |

Add the old `page-break-*` names next to `break-*` when the file may also be printed by an older engine. A table row taller than a page still splits: shorten it.

## Fonts and languages

- Set `<html lang="vi|en|ja">`; the PDF takes its language from it, and the browser picks fonts and line breaking by it. Mark mixed passages with `lang` on the element.
- Use font stacks that end in a generic family. Latin and Vietnamese: `"Liberation Sans", "Segoe UI", "Noto Sans", "Helvetica Neue", Arial, sans-serif`. Japanese: `"Yu Gothic UI", "Yu Gothic", "Hiragino Sans", "Noto Sans JP", "Noto Sans CJK JP", "IPAexGothic", "IPAPGothic", "IPAGothic", sans-serif`. Liberation Sans stands first because on many Linux systems "Segoe UI" gives Inter, whose equal-width digits become codes that some PDF readers cannot read (P11). The IPA fonts are the ones many Linux containers have. The deck and the charts use the same two stacks. The templates choose the stack by the `lang` attribute, so a `<span lang="ja">` in a Vietnamese report gets the Japanese fonts.
- **Japanese**: `line-break: strict` keeps small kana and closing marks off the start of a line. `text-autospace: normal` puts a thin gap between Latin letters or digits and kanji; the browser default is off, so the template sets it: never type those spaces by hand. `word-break: auto-phrase` breaks headings between phrases; it needs `lang="ja"` and only Chromium has it, others ignore it. No `font-feature-settings: "palt"` on body text; on large headings only.
- **Vietnamese**: headings have a line height of 1.35 in the templates, because stacked tone marks (Ẩ, Ộ) touch the line above at 1.2.
- The browser embeds the subset of each font it uses; it falls back per character when a font lacks a glyph. A character no installed font has prints as an empty box: `q design report-check` reports it (P07). After printing on Linux read the font names on its `INFO` line: a Japanese page drawn with a Chinese font (WenQuanYi, Noto Sans SC) has wrong glyph shapes (P09).
- Body 10.5 pt, small text and captions 9 pt (never below 8 pt), line height about 1.45, line length about 160 mm on A4 portrait.
- Headings: clearly more space above than below (the template uses 8 mm / 2 mm for `h2`), so a heading reads as the start of its section. Keep this ratio when changing the template.

## Colour and black-and-white printing

Status, series and highlights must also differ by text, position, dash pattern or label, not by colour alone. Keep fills light behind text. Thin rules (0.5 pt) print; hairlines below 0.25 pt may vanish.

## Images

Raster images: at least 200 px per printed inch, so 1,260 px for the 160 mm text width (P10); screenshots at 2× device scale. Put the image in a `<figure>`: the template keeps it inside the text width. A wider element makes the browser shrink every page.

## HTML to PDF

```bash
q design html-to-pdf report.html --out report.pdf
q design report-check report.html report.pdf
```

- `html-to-pdf` finds Edge, then Chrome, then Chromium (or `--browser PATH`, or `REPORT_BROWSER`), first stops on any H08 / H12 finding (exit 4), then runs it headless with a throw-away profile and network access blocked (host lookup and proxy), and writes the PDF through a temporary file. It never downloads or installs anything and never overwrites without `--force`. Exit 3 = no browser: say so and hand over the HTML.
- Linux containers: the command looks for `microsoft-edge`, `google-chrome` and `chromium` on PATH. A Playwright browser is not on PATH: pass `--browser <path>`. Chromium refuses to start as root with its sandbox on. The kit never adds `--no-sandbox` by itself: run as a normal user, or use a browser command the environment already set up for root.
- The PDF is tagged and carries the document title and language when the HTML has them.

## Limits of the browser path

- Printed page numbers in a contents list or cross-references ("see page 7") are not possible: Chromium has no `target-counter()`. Write section numbers instead. The PDF gets a bookmark tree from `h1`–`h6`; keep heading levels in order (H03).
- No footnotes at the page foot (`float: footnote`); use endnotes or notes under the table.
- No CMYK, no PDF/A, no PDF/UA claim. For those, a dedicated print engine is needed; the user installs it, the skill does not.
- P08 finds text that starts outside its page or clip box; overlapping labels and tables cut by a wrapper still need a look at the pages. When an image of the pages can be made (a PDF tool of the session, or a screenshot of the HTML), check page 1, one table page and the last page.
