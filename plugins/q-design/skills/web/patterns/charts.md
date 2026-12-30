# Charts and chart entrance

Purpose: compare a trend with an explicit baseline. Anatomy: title, unit/timeframe, chart region, axes, labeled series, summary and data alternative. For live charts expose freshness and pause where motion/updates distract. A moving line alone is not a live-data guarantee.

Themes: map series to chart tokens independently for dark/light. Essential graphical objects must remain distinguishable from adjacent surfaces; also use dash, shape or direct labels. Gridlines can be quieter than essential series. Recompute canvas chart colors on theme change; CSS-colored SVG updates naturally.

Responsive: reserve aspect-ratio/min-height, reduce tick density by width, retain units and do not stretch labels with a scaled parent transform. With `preserveAspectRatio="none"` the SVG holds only lines: ticks, dates and values are HTML on the same 0 to 1 scale. Three or four y ticks from 0 at round steps; first and last x label on a phone, all when they fit (container query); the unit above the axis, the last value at its point. Important hover values need focus/touch access or the data alternative. Keep tooltip positioning inside the viewport.

States: loading with reserved geometry, no observations, series hidden/selected, range changed, paused/live, error. Range selection must update title/summary/table consistently. Test stale callbacks and rapid range changes in an async application.

Motion: example q-chart-reveal animates a clipping region for 420ms; no rescaling of axis labels. Data remains available throughout. Reduced motion removes clip and animation. For large charts update only changed data; do not replay entrance every tick. Source chart runtime durations are UNKNOWN where only an entrance screenshot was available.

## Choose the chart by task (PROPOSED, after Carbon / Material guidance)

| Task | Chart | Notes |
|---|---|---|
| Compare values across categories | bar / column | start the axis at 0; sort by value unless the order means something |
| Ranking, or categories with long labels | horizontal bars | vertical columns for short labels and ordered buckets (histogram) |
| Trend over time | line | ≤ 5–6 series; label lines directly where possible |
| Rate or ratio over time | line | the default form for a rate |
| Volume over time | area | stack only parts of one whole; 100 % stacked for each part's share over time |
| Count per period (week, month) | columns | one column per period; mark an unfinished last period ([dashboard](dashboard.md)) |
| Value that changes in steps (price, limit, plan tier) | step line | the line holds its value until the next change |
| Part of a whole, ≤ 5 parts | stacked bar or donut | more parts → bar chart sorted by share |
| Distribution | histogram / box plot | state bin size |
| Relationship of two measures | scatter | label outliers, not every point |
| Progress to a target | bullet bar or gauge | show the target value as text |
| Single key value | KPI card with sparkline | value, unit, timeframe, baseline |
| Exact lookup | table | charts are not for reading exact numbers |

Rows on ranking, rate, volume, count per period and steps: after the OpenUI dashboard library ([source findings](../references/source-findings.md)).

## Series colour (PROPOSED, after the OpenUI dashboard library)

- Categorical colours are a fixed, ordered list of chart tokens. Assign them in the order of the series, never by rank or value, so a series keeps its colour when the data changes.
- The list is short (about 8 in the source; the limit of 5–6 lines per chart above still applies). A series past the end is drawn in the neutral "other" colour: never generate a new hue or repeat one.
- Check the order, not only the set: neighbouring slots stay distinguishable under colour-vision deficiency, in each theme on its own card surface. The dark theme has its own steps; do not reuse the light ones.
- Previous period, targets and "other" share one muted colour, so the current series stands out.
- Magnitude (heatmap, cohort grid) uses a single-hue ramp from light to dark. When all values are equal, use a middle step, not the darkest.
- Polarity around a midpoint (change, variance, correlation) uses a two-pole ramp with a neutral middle step.
- Text on a ramp cell takes the ink defined for that step. The step where the ink flips differs per theme, so it lives with the theme tokens, not in the chart code.
- No colour value of the source is adopted: choose values in the target's tokens and pass the [contrast gate](../references/contrast-gate.md).

Implementation: dashboard SVG is independent. It includes ticks, dates, unit, a summary, title and details data table; ticks, lines and table come from one data object, so they cannot differ. For a production chart use the host chart library with resize/cleanup hooks; do not add a second chart package for this visual style.

Reference: chart screens of the Prism and Cirrel demos ([source findings](../references/source-findings.md)); observed charts, proposed implementation. Do not claim a specific rendering library from the screenshot.

Effects: E-CH-1 line reveal, E-CH-2 bar growth, E-CH-3 live bars, E-CH-4 gauge, E-LIVE-1 live ping — see [effects components](../references/effects-components.md). Optional.
