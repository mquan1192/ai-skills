# Quality gates before hand-over

Run the checker on the HTML before printing and on the PDF after, then read the list below. Report what was checked and what was not.

```bash
python "<skill dir>/scripts/report_check.py" report.html report.pdf [--pages N]
```

Output: one line per finding, `FAIL <rule> <file>: <message>` or `CHECK <rule> …`, then `report_check: <file>: n FAIL, m CHECK`. Exit 1 = at least one FAIL. `html_to_pdf.py` runs H08 and H12 itself and prints nothing while one of them fails (exit 4). A FAIL is fixed before hand-over; a CHECK is looked at and either fixed or explained in the hand-over note.

| Rule | Level | Meaning | Usual fix |
|---|---|---|---|
| H01 | FAIL | No `lang` on `<html>` | `<html lang="vi">` |
| H02 | FAIL | No document title | `<title>` = report title |
| H03 | FAIL / CHECK | Heading level skipped / several `h1` | Use levels in order; one `h1` |
| H04 | FAIL | Table without `thead` / `th` | Header row in `<thead>` |
| H05 | FAIL / CHECK | Merged cells in body / in header | Repeat values, split the table |
| H06 | FAIL | Image without `alt`, SVG without `title` | Add a text alternative |
| H07 | CHECK | Figure without caption, table without caption | Numbered caption |
| H08 | FAIL | Resource from the network: URL attributes (`src`, `href` except links, each `srcset` item, `xlink:href`, ...), meta refresh, CSS `url()` / `image-set()` / `@import`; `http(s)`, `//host`, UNC network paths, `file://host` | Inline it; local fonts only |
| H09 | FAIL / CHECK | No `@page` / no break rule | Use the template CSS |
| H10 | CHECK | Font stack without generic family | End with `sans-serif` |
| H11 | CHECK | Numeric column not right aligned | `class="num"` |
| H12 | FAIL | Code or embedded document: `<script>`, `on…` attribute, `javascript:` URL, `<iframe>`, `<object>`, `<embed>` | Remove it; render values into the HTML |
| P01 | FAIL / CHECK | Not a PDF / encrypted | Print again; encrypted files cannot be checked |
| P02 | FAIL / CHECK | No pages / page count differs from `--pages` | Check breaks, one-page length |
| P03 | CHECK | No document language | Set `<html lang>`, print again |
| P04 | CHECK | No document title | Set `<title>`, print again |
| P05 | FAIL / CHECK | Font not embedded / standard font used | Print from the browser path |
| P06 | CHECK | Not tagged | Print from the browser path |
| P07 | FAIL | Missing glyphs (empty boxes) | Use a font stack with the script's characters |

## Reader checks (the script cannot see these)

1. Page 1 alone tells the reader the result and what is asked.
2. Every number in the text matches its table or chart; totals add up; units and periods are stated.
3. No table or figure is cut at the page edge; no heading sits alone at a page foot; no label overlaps another.
4. Charts read in black and white; no meaning carried by colour alone.
5. Captions numbered in order; every table and figure is mentioned in the text.
6. Dates, decimal marks and terms are the same across the report.
7. Header text, file name and metadata contain nothing the reader must not see (internal paths, names, draft notes).

When pages cannot be viewed (no PDF viewer or image tool in the session), say "layout not viewed" in the hand-over note.
