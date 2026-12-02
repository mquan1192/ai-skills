# Charts and chart entrance

Purpose: compare a trend with an explicit baseline. Anatomy: title, unit/timeframe, chart region, axes, labeled series, summary and data alternative. For live charts expose freshness and pause where motion/updates distract. A moving line alone is not a live-data guarantee.

Themes: map series to chart tokens independently for dark/light. Essential graphical objects must remain distinguishable from adjacent surfaces; also use dash, shape or direct labels. Gridlines can be quieter than essential series. Recompute canvas chart colors on theme change; CSS-colored SVG updates naturally.

Responsive: reserve aspect-ratio/min-height, reduce tick density by width, retain units and do not stretch labels with a scaled parent transform. Important hover values need focus/touch access or the data alternative. Keep tooltip positioning inside the viewport.

States: loading with reserved geometry, no observations, series hidden/selected, range changed, paused/live, error. Range selection must update title/summary/table consistently. Test stale callbacks and rapid range changes in an async application.

Motion: example q-chart-reveal animates a clipping region for 420ms; no rescaling of axis labels. Data remains available throughout. Reduced motion removes clip and animation. For large charts update only changed data; do not replay entrance every tick. Source chart runtime durations are UNKNOWN where only an entrance screenshot was available.

## Choose the chart by task (PROPOSED, after Carbon / Material guidance)

| Task | Chart | Notes |
|---|---|---|
| Compare values across categories | bar / column | start the axis at 0; sort by value unless the order means something |
| Trend over time | line | ≤ 5–6 series; label lines directly where possible |
| Part of a whole, ≤ 5 parts | stacked bar or donut | more parts → bar chart sorted by share |
| Distribution | histogram / box plot | state bin size |
| Relationship of two measures | scatter | label outliers, not every point |
| Progress to a target | bullet bar or gauge | show the target value as text |
| Single key value | KPI card with sparkline | value, unit, timeframe, baseline |
| Exact lookup | table | charts are not for reading exact numbers |

Implementation: dashboard SVG is independent. It includes a summary, title and details data table. For a production chart use the host chart library with resize/cleanup hooks; do not add a second chart package for this visual style.

Reference: chart screens of the Prism and Cirrel demos ([source findings](../references/source-findings.md)); observed charts, proposed implementation. Do not claim a specific rendering library from the screenshot.

Effects: E-CH-1 line reveal, E-CH-2 bar growth, E-CH-3 live bars, E-CH-4 gauge, E-LIVE-1 live ping — see [effects components](../references/effects-components.md). Optional.
