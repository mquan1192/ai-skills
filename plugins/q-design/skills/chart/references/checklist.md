# Checklist before handing over a chart

## Numbers
- [ ] Three values spot-checked against the source cells (first, last, largest).
- [ ] No value that is not in the file: no filled gap, no estimate, no rounding into a new figure. Derived values (pie %, Gantt days) are named in the note.
- [ ] Totals, axis range and unit match the file (`--unit`).

## Note and title
- [ ] The source note is visible (file › sheet · columns · date), or the report's own source text via `--source`.
- [ ] The title is the message (a finding), short, with no inference stated as fact. Status words follow the report.

## Readability
- [ ] Fonts: Segoe UI (Latin, Vietnamese), Yu Gothic UI (Japanese). No □ boxes, Vietnamese tone marks intact.
- [ ] Text readable at the target size (a report page 16 cm wide, a full slide, an Excel cell area 15 cm).
- [ ] Colours: the palette of the script, as few as the message allows; the target line is dashed. The chart reads in black and white (lines also differ by dash pattern). Red against green is never the only difference between two series or two states: add a direct label or a dash pattern.
- [ ] The form was chosen from the question first (see `chart-types.md`), not from the look.
- [ ] One accent colour marks the message; the rest is neutral. A stat tile shows only number, label, unit and change.
- [ ] No 3-D, no shadows, no second value axis. A legend only with more than one series (bar and stacked), or a name at the end of each line.
- [ ] Long labels: shorten them, or use horizontal bars in the Excel chart.

## Excel output
- [ ] The opened file has sheet `Chart` (chart and note) and sheet `Data` (the used columns); axes visible; title, axes and legend in Segoe UI / Yu Gothic UI.
- [ ] The user's source workbook is untouched.

## Report back
- Paths, type and why, columns used, gaps and derived values, and what is NOT VERIFIED. Examples: layout not viewed; Excel chart not made because `openpyxl` is missing and an SVG was written instead.
