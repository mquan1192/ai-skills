# Chart types

| Message of the chart | Type | Data shape (columns) | Command options | Output |
|---|---|---|---|---|
| Compare amounts between groups | bar | label, value[, value…] | `--type bar --x label --y v1[,v2]` | SVG or Excel |
| Parts of a total per group | stacked | label, part1, part2… | `--type stacked --x label --y p1,p2,p3` | SVG or Excel |
| Change over time | line | time, value[, value…] | `--type line --x month --y v1,v2` | SVG or Excel |
| KPI against a target over time | kpi | time, value, target | `--type kpi --x week --y value --target target` | SVG or Excel |
| Before / after per group | compare | label, before, after | `--type compare --x team --y before,after` | SVG (vertical clustered bars) or Excel (horizontal) |
| Share of one whole | pie | label, value | `--type pie --x label --y value` | Excel only (needs `openpyxl`) |
| Schedule / plan | gantt | task, start, end | `--type gantt --x task --start start --end end` | Excel only (needs `openpyxl`) |

## Choosing

- **Form first, then style.** Name the question the reader asks, pick the form from the first column above, and only then touch colour or layout. Never change the form to make a picture look fuller. A form that does not fit the data shape (for example a pie of changes over time) is the wrong form, not a styling problem.
- One message per chart. Two messages mean two charts.
- Few categories (up to 7) on a bar or line. More: keep the top ones **only if the file already ranks them or the user asks**, and say what was left out.
- Bar-like charts start at zero. A line may start elsewhere when the change is the message.
- Pie: parts of one whole, at most 6 slices (more: bar, or `--many-slices` in Excel), no negative values. The percentages are computed from the file and the note says so.
- Gantt: dates as `YYYY-MM-DD`, end not before start. The axis counts days from the first start; the note says so.
- kpi: the target is a column of the file, drawn as a second, dashed line. No target column: ask; never type a target.
- **One accent per chart.** Colour the one series, bar or point that carries the message; draw everything else in a neutral grey. More colours only when the series themselves are the message (a stacked chart or several lines), and then as few as the series count.
- **A stat tile holds the number only**: the value, its label, the unit and, if the file has it, the change against a stated reference. No chart, icon, explanation or second number inside the tile. Context goes in the note below it.
- Exact values matter more than the shape: use a table in the report instead.
- Percent against absolute: plot what the file holds. A percent the file does not hold is a derived value, allowed for pie only.

## Output and machine

- **SVG** (default): standard library only. Colours, fonts and the text size come from the report tokens of the `print` skill, so the chart matches a report made with it. A one-series bar chart shows the value above each bar, a line chart names each series at the end of its line, and a legend appears for bar and stacked charts with more than one series. The SVG carries a `<title>` and a `<desc>` listing the plotted numbers, and at most 6 series are drawn.
- **Excel** (`--out x.xlsx`): a native chart, sheet `Chart` (chart and source note) and sheet `Data` (the used columns, copied), so the reader can check every value. Copy the chart into the user's workbook by hand; the script never edits the user's file. Needs `openpyxl` already installed. Without it the script writes the SVG instead (first line `FALLBACK`), or stops with exit 3 for pie and Gantt.
- `--horizontal` (long labels) applies to the Excel chart only.
- Reading an Excel data file (`.xlsx`) also needs `openpyxl`; without it, save the sheet as CSV UTF-8.

## Data rules in the script

- CSV: UTF-8 (BOM allowed) or Shift-JIS, first row is the header. Excel: first sheet unless `--sheet`; stored values are read, not formulas, so a workbook never saved by Excel may show empty cells: ask for a saved file or a CSV.
- Numbers use a point as the decimal mark. An empty or text cell stops the script with the row number (`--allow-gaps` for empty cells only). Blank rows are skipped.
- Category labels appear exactly as written in the file.
