# Charts in a printed report

Charts in a report are static: they must read on paper, in black and white, without hover. For interactive dashboards use the web skill instead.

## Choose the form by the message

| Message | Form | Avoid |
|---|---|---|
| Change over time | Line (many points) or bar (few periods) | Pie, area for many series |
| Compare categories | Bar, sorted by value when the order has no meaning | 3D, radial bars |
| Parts of one whole (2–5 parts) | Stacked bar or a table | Pie with more than 6 slices |
| Composition over time | Stacked bar | Stacked line |
| Against a target | Bar or line with a labelled target line | Gauges |
| A plan over dates | Gantt (`/q-design:chart`) | A table of dates when the overlap matters |
| Exact values matter | A table, not a chart | — |

## Rules

1. **Title states the message** ("Test hours rose each month"); the caption below says what is plotted, the unit and the period, with the figure number.
2. **Bars start at zero.** Lines may start elsewhere when the change is the message; then the axis labels make the start clear.
3. **Label directly**: values on single-series bars, series names at the end of lines. A legend only when direct labels do not fit (grouped or stacked bars), placed above the plot in series order.
4. **Colour**: the first series in the accent colour; other series from the chart palette in the tokens, at most 6. When one series is the point, show it in the accent colour and the rest in grey. Never rely on red / green alone; lines also differ by dash pattern.
5. **Text size** in the printed chart at least 8 pt; no rotated labels: shorten them in a copy of the file or let the bars run to the right (`--horizontal`).
6. **Source** under every chart, in the caption or with `--source`: the system, table or survey as the reader knows it, and its period; no file name. Derived values (shares, differences) are said to be derived.
7. **Numbers only from the data**: no filled gaps, no smoothing, no estimated points. A gap stays a gap and the note says so.
8. **Accessible SVG**: `role="img"`, a `<title>`, and a `<desc>` with the plotted values (or the same values in a table in the appendix).

## `q design svg-chart`

Makes bar, grouped bar, line and stacked-bar charts as static SVG from a CSV file, with the colours, fonts and sizes of `tokens/report-tokens.json`:

```bash
q design svg-chart --data hours.csv --type line --x Month --y "Design,Test" \
  --title "Test hours rose each month" --unit hours --lang en --out fig1.svg
```

- `--type bar|line|stacked`; `--y` takes one to six columns.
- Stops with the CSV line number on an empty or non-numeric cell; `--allow-gaps` keeps empty cells as gaps. `--decimal-comma` reads `1234,5`; a thousands separator is read too, and a `NOTE` says how a number such as `1.240` was understood: check it. On the chart numbers follow `--lang` (vi `1.234,5`; ja, en `1,234.5`); `<desc>` keeps the values of the file.
- Large values: bring the column to one large unit in a copy of the file so labels stay short ([tables and numbers](tables-numbers.md) § Large units and dates).
- `--source "Source: Table 1, January report"` draws the source under the chart. Without it nothing is drawn: put the source in the caption. File and columns are in the metadata of the SVG; missing values are always named.
- Size: `--width-mm 160 --height-mm 90` fits A4 portrait text width.
- Never overwrites without `--force`.

Put the SVG inline in the HTML (copy the `<svg>` element into a `<figure>` with a `<figcaption>`), so the report stays one file. Pie, Gantt, before / after and target charts: `q design chart` (skill `/q-design:chart`). For forms neither command draws (scatter, maps, small multiples): say so and offer the nearest form or a table.
