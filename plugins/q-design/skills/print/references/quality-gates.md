# Quality gates before hand-over

Run the checker on the HTML before printing and on the PDF after, then read the list below. Report what was checked and what was not.

```bash
q design report-check report.html report.pdf [--pages N]
```

Output: one line per finding, `FAIL <rule> <file>: <message>`, `CHECK <rule> …` or `WAIVED <rule> …`, then `report_check: <file>: n FAIL, m CHECK`. For a PDF an `INFO` line gives the page count and the font names. Exit 1 = at least one FAIL. `q design html-to-pdf` runs H08 and H12 itself and prints nothing while one of them fails (exit 4).

Layout on screens: `q design render-check report.html`. FAIL R01 = wider than a phone or tablet screen: fix before the PDF. Exit 3 = no browser: write "layout not rendered".

## Tiers

| Tier | Name | Output | Before hand-over |
|---|---|---|---|
| 1 | Must | `FAIL` | Fix it. Never waived. |
| 2 | Waivable | `FAIL`, or `WAIVED` with a reason | Fix it, or waive it in the HTML head and repeat the reason in the hand-over note |
| 3 | Advice | `CHECK` | Look at it; fix it or explain it in the hand-over note |

Waiver: `<meta name="report-check-waive" content="H15: wide matrix needs a dense class; H14: legend explains the ticks">`. One `RULE: reason` pair per rule, separated by `;`; a reason has 10 characters or more. A waiver without a reason, or of a tier-1 rule, is `FAIL H17`. Rule numbers are never reused: a retired rule keeps its number.

| Rule | Tier | Meaning | Usual fix |
|---|---|---|---|
| H00 | 1 | File is not UTF-8 text | Save as UTF-8 |
| H01 | 1 | No `lang` on `<html>` | `<html lang="vi">` |
| H02 | 1 | No document title | `<title>` = report title |
| H03 | 1 / 3 | Heading level skipped / several `h1` | Use levels in order; one `h1` |
| H04 | 2 | Table without `thead` / `th` | Header row in `<thead>` |
| H05 | 2 / 3 | Merged cells in body / in header | Repeat values, split the table |
| H06 | 1 | Image without `alt`, SVG without `title` | Add a text alternative |
| H07 | 3 | Figure without caption, table without caption | Numbered caption |
| H08 | 1 | Resource from the network: URL attributes (`src`, `href` except links, each `srcset` item, `xlink:href`, ...), meta refresh, CSS `url()` / `image-set()` / `@import`; `http(s)`, `//host`, UNC network paths, `file://host` | Inline it; local fonts only |
| H09 | 2 / 3 | No `@page` / no break rule | Use the template CSS |
| H10 | 3 | Font stack without generic family | End with `sans-serif` |
| H11 | 3 | Numeric column not right aligned | `class="num"` |
| H12 | 1 | Code or embedded document: `<script>`, `on…` attribute, `javascript:` URL, `<iframe>`, `<object>`, `<embed>` | Remove it; render values into the HTML |
| H13 | 2 / 3 | Meta block: `report-type` unknown, a required part (`data-part`) missing or out of order, `report-date` not `YYYY-MM-DD` (FAIL); no meta block at all (CHECK) | Use the template head and `data-part` names of [report structure](report-structure.md) |
| H14 | 2 | A status symbol without a word (✓, ×, ●, ▲ …) | Add the word ("✓ Done"); or a legend + waiver |
| H15 | 2 | A `class` outside the template's closed set | Use a template class; or waive with reason |
| H16 | 2 | Inline `style` attribute outside SVG, or a second `<style>` block | Move it to a template class |
| H17 | 1 | Waiver without reason, or for a tier-1 rule | Give the reason; fix tier-1 rules |
| H18 | 1 | An id used more than once (two inlined SVGs, a copied block) | Give each element its own id and change `aria-labelledby` and `url(#…)` too |
| H19 | 3 | A total row (Total, Tổng, Tổng cộng, Cộng, 合計, 計) whose number is not the sum of its column. Not read: a column with `%`, a unit or a text; a total between the smallest and the largest value (an average); a table with cells over several rows, with "of which" rows (trong đó, うち) or an opening balance (tồn đầu kỳ, 繰越). A discount may stand without its minus sign | Correct the number, or say in the label what the row holds |
| H20 | 3 | A table of five columns or more with a column of sentences and no cell of class `text`: short values wrap, rows get high | `class="text"` on the cells and the header of that column |
| H21 | 1 | A sentence of the template is still there, word for word, also "Author or team" and the page header "Report title" | Write the real content, or remove the part |
| P01 | 1 / 3 | Not a PDF (FAIL) / encrypted (CHECK) | Print again; encrypted files cannot be checked |
| P02 | 1 / 3 | No pages / page count differs from `--pages` | Check breaks, one-page length |
| P03 | 3 | No document language | Set `<html lang>`, print again |
| P04 | 3 | No document title | Set `<title>`, print again |
| P05 | 1 / 3 | Font not embedded / standard font used | Print from the browser path |
| P06 | 3 | Not tagged | Print from the browser path |
| P07 | 1 | Missing glyphs (empty boxes) | Use a font stack with the script's characters |
| P08 | 1 | Text starts outside its page or its clip box: it overflowed and was cut (measured on the PDF) | Shorten the text or make the box larger, print again |
| P09 | 3 | The document language is Japanese and a Chinese or Korean font draws Japanese text: wrong glyph shapes | Keep the Japanese font stack of the template; install a Japanese font (Noto Sans CJK JP, IPAexGothic); give a passage in another language its own `lang` |
| P10 | 3 | An image below 200 px per printed inch looks soft | A larger image, or print it smaller |
| P11 | 3 | A font stores characters under private-use codes: some readers copy "SC-001" as nonsense (Inter with `tabular-nums`) | The font stack and the `.num` rule of the template; no `tabular-nums`; an icon font: a word next to the icon |

## Reader checks (the command cannot see these)

1. Page 1 alone tells the reader the result and what is asked.
2. Every number in the text matches its table or chart; totals add up; units and periods are stated.
3. No table or figure is cut by a wrapper or the page edge; no heading sits alone at a page foot; no label overlaps another.
4. Charts read in black and white; no meaning carried by colour alone; red against green is never the only difference (label directly or use a dash pattern).
5. Captions numbered in order; every table and figure is mentioned in the text.
6. Dates, decimal marks and terms are the same across the report.
7. Header text, file name and metadata contain nothing the reader must not see (internal paths, names, draft notes).
8. Blurred or squinted at, page 1 shows one or two things first: the result and what is asked. Heading levels differ in at most two of size, weight and colour.
9. Every heading sits closer to its own text than to the text above it.

When pages cannot be viewed (no PDF viewer or image tool in the session), say "layout not viewed" in the hand-over note.
