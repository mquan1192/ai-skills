# Tables and numbers

## When to use a table

A table when the reader looks up exact values or compares many values across two dimensions; a chart when the shape (trend, ranking, share) is the message; a sentence for one to three numbers. Do not show the same numbers as both a table and a chart unless the chart is the message and the table is in the appendix.

## Table rules

1. **Header row in `<thead>` with `<th scope="col">`**; it repeats on every printed page. Row headers in the first column use `<th scope="row">` when the rows are named things.
2. **No merged or split cells in the body**, no empty cells used for layout, no blank spacer rows. Repeat the value or restructure the table instead. A grouped header (one cell over several columns) is allowed only in `<thead>` and only when it helps.
3. **Caption above the table**: number, what it shows, period, unit when all cells share it ("Table 2. Hours by work type, Q1 (hours)").
4. **Units in the column header**, not in each cell: `Cost (EUR)`, `Share (%)`.
5. **Numbers right aligned** (`class="num"`; the fonts of the template have digits of equal width, so add no `tabular-nums`: P11); text left aligned; headers aligned like their column.
6. **Same number of decimals in a column**; choose the fewest that still show the difference that matters.
7. **Order rows by meaning**: time order, the order of a process, or by size when the ranking is the message. Totals last, in `<tfoot>`, visibly set apart; the template prints them once, at the end of the table.
8. **Light rules only**: one line under the header, thin lines between rows or none, no vertical lines unless the columns are dense numbers.
9. **Status columns** carry a word ("On plan", "Late"); colour or a symbol may support the word, never replace it ("✓ On plan", not "✓"; H14).
10. **One free column**: in a table with a column of sentences (description, note) put `class="text"` on the cells and the header of that column (on each, when there are two). It gets the free width; every other column is as wide as its longest value and never wraps. Without the class the browser spreads the width: labels break and rows grow to 4 lines (H20). Do not add widths or `<br>`.
11. **Long tables** (more than about 25 rows) go to the appendix or are split by a meaningful group; keep a short summary table in the body. The template sets tighter rows from 26 rows on and narrower gaps from 6 columns on.
12. **Source line** under every table that does not come from the report's own method section.

## Numbers

- Decimal mark and thousands separator follow the document language (for example Vietnamese `1.234,5`, English and Japanese `1,234.5`). The writing skill decides this when it is installed; inside one report it never changes.
- Dates in one format per report; ISO `2026-01-15` in tables when readers use several languages.
- Percentages: say of what. Percentage points ("pp") for differences between two percentages.
- Round only for display, never in the data; totals are computed from the unrounded values, and a note says when displayed parts do not add up to the displayed total.
- Negative values with a minus sign (or parentheses in finance), not with colour alone.
- Missing value: an explicit mark ("–" or "n/a") explained in a note, never a zero.

## Large units and dates

| | Vietnamese | Japanese | English |
|---|---|---|---|
| Number | `1.234.567,8` | `1,234,567.8` | `1,234,567.8` |
| Large units | nghìn (10³), triệu (10⁶), tỷ (10⁹) | 万 (10⁴), 億 (10⁸) | thousand, million, billion |
| Date in text | 22/12/2026 | 2026年12月22日 | 22 December 2026 (UK), December 22, 2026 (US) |

- One 億 is 100 million, not a billion: 10億 = 1 tỷ = 1 billion.
- Never relabel a 千円 (thousand yen) or 百万円 (million yen) column as 万円 without converting the values.
- One large unit per table or chart, named in the header or in `--unit`. Convert in a copy of the data file and note it (`values ÷ 1,000,000`). Axis labels have at most 4 digits.

## HTML pattern

```html
<table>
  <caption>Table 1. Hours by work type, Q1 (hours)</caption>
  <thead><tr><th scope="col">Work type</th><th scope="col" class="text">What was done</th><th scope="col" class="num">January</th></tr></thead>
  <tbody><tr><td>Design</td><td class="text">Screens of the order form, with one round of review</td><td class="num">42.0</td></tr></tbody>
  <tfoot><tr><td>Total</td><td class="text"></td><td class="num">42.0</td></tr></tfoot>
</table>
<p class="source">Source: …</p>
```

`q design report-check` checks rules 1, 2, 3 (caption present), 5, 9 and 10 (H04, H05, H07, H11, H14, H20); the others need a reader.
