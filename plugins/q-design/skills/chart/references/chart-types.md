# Chart types

| Message of the chart | Type | Data shape (columns) | Command options |
|---|---|---|---|
| Compare amounts between groups | bar | label, value[, value…] | `--type bar --x label --y v1[,v2]` |
| Parts of a total per group | stacked | label, part1, part2… | `--type stacked --x label --y p1,p2,p3` |
| Change over time | line | time, value[, value…] | `--type line --x month --y v1,v2` |
| KPI against a target over time | kpi | time, value, target | `--type kpi --x week --y value --target target` |
| Before / after per group | compare | label, before, after | `--type compare --x team --y before,after` |
| Share of one whole | pie | label, value | `--type pie --x label --y value [--donut]` |
| Schedule / plan | gantt | task, start, end | `--type gantt --x task --start start --end end` |

Every type is an SVG. A chart type that is not in the table (scatter, map, histogram, second axis): say that this command does not draw it, and offer the nearest type or a table.

## Choosing

- **Form first, then style.** Name the question the reader asks, pick the form from the first column above, and only then touch colour or layout. Never change the form to make a picture look fuller. A form that does not fit the data shape (for example a pie of changes over time) is the wrong form, not a styling problem.
- One message per chart. Two messages mean two charts.
- Few categories (up to 7) on a bar or line. More: keep the top ones **only if the file already ranks them or the user asks**, and say what was left out.
- Bar-like charts start at zero. A line may start elsewhere when the change is the message.
- Pie: parts of one whole, at most 6 slices, no negative value, total above zero. More slices: use a bar chart; `--many-slices` only when the user insists. The command computes the percentages from the file and the note says so. `--donut` draws a ring with the total in the middle.
- Gantt: one bar per task on a calendar axis from the earliest start; the end date counts as a full day. Dates as `2026-04-01`, `20260401`, `2026/4/1` or `2026年4月1日`; `01/06/2026` is refused because day and month cannot be told apart. The height grows with the number of tasks, up to 240 mm: split a longer plan into phases.
- kpi: the target is a column of the file, drawn as a second, dashed line. No target column: ask; never type a target.
- **One accent per chart.** Colour the one series, bar or point that carries the message (`--highlight NAME`, the label or the column as written in the file); the rest is drawn in a neutral grey. More colours only when the series themselves are the message (a stacked chart or several lines), and then as few as the series count.
- **A stat tile holds the number only**: the value, its label, the unit and, if the file has it, the change against a stated reference. No chart, icon, explanation or second number inside the tile. Context goes in the note below it.
- Exact values matter more than the shape: use a table in the report instead.
- Percent against absolute: plot what the file holds. A percent the file does not hold is a derived value, allowed for pie only.

## Output

- Colours, fonts and the text size come from the report tokens of the `print` skill, so the chart matches a report made with it.
- A one-series bar chart shows the value above each bar, a line chart names each series at the end of its line, and a legend appears for bar and stacked charts with more than one series. More than 6 series is refused (exit 1): split the chart.
- The SVG carries a `<title>` and a `<desc>` with the plotted numbers, and ids of its own, so several charts can stand inline on one page.
- On a slide of the `deck` skill use the default size (`word`): the slide scales it to labels of about 15 px. `--size ppt` keeps the same label size on a picture twice as wide, so its text ends up too small there.
  Under a slide title that already says the message: `--hide-title`.
- Long names wrap between words. Bars whose names or values still do not fit run to the right (`NOTE`; `--horizontal` asks for it: bar, stacked, compare). Dates are thinned out, all points are drawn (`NOTE`). What still overlaps gets a `CHECK:` line.
- Bars to the right keep the order of the file: for a ranking, sort a copy of the file by value. With one series each bar has its value, so there is no scale; an empty cell says "no data" on its row.

## Data rules of the command

- The first row is the header. Blank rows are skipped. Category labels appear exactly as written in the file.
- **In the file** `1.240,5` and `1,240.5` are clear; for `1.240` or `1,240` a `NOTE` says what was assumed, whatever the other cells are (`--decimal-comma`: the comma is the decimal mark). **On the chart** numbers follow `--lang`; `<desc>` holds them as plain digits.
- Empty and text cells stop the command, all listed with their rows (`--allow-gaps` for empty cells only).
- Large numbers: divide the column into one large unit in a copy of the file, put it in `--unit` and write the whole note with `--source "Source: orders.csv · values ÷ 1,000,000"`. Units per language, and the 億 / tỷ trap: [tables and numbers](../../print/references/tables-numbers.md) § Large units and dates.
