# Responsive dashboard composition

PROPOSED. Source directions: Cirrel depth/navigation; Fernly task dashboard hierarchy; Prism analytics; Ledge stock; Coffer receivables. See references/source-findings.md for actual coverage.

Purpose: scanning → comparison → action. Anatomy, in the order of what needs action first: page title/time range, alerts, 3–4 comparable KPIs, the list of cases that are late, failed or waiting, then the primary chart, secondary goal/context and the full table. On a phone that list stands before every chart; on a wide screen it may stand beside the first one. A chart comes first only when the page is about the trend or has no such list. Keep metrics from different periods labeled rather than presenting them as directly comparable.

Themes: light, dark and the three-position switch in the top bar (R-CO5). Canvas separates surface groups. Data regions favor opaque cards; glass can be used on one summary panel. Chart series have semantic colors and text legend. Shadows do not carry hierarchy alone.

Responsive: 4 KPI columns at wide widths, 2 below 1200 and on phones when the cards are short, 1 below 340 px. Main plot and context use 2fr/1fr, then stack. From 1600 px the context becomes a 380 px side panel beside plot and table; from 2200 px plot, panel and table share one row ([layout](../references/layout-responsive.md)). A wide KPI card puts its note beside the figure (container query), not a mini chart (AP-32). Table scrolls internally. No fixed 900px dashboard height; natural document scrolling and a stable sidebar.

States: initial skeleton reserves card heights, loaded, empty after filter, recoverable error. Header actions stay near the title on mobile, wrap instead of overlapping. Pending filters disable only the relevant controls.

Motion: chart reveal once per entry, tiny actionable-card hover, no entrance on every update. Header/KPI values are immediately readable under reduced motion. Do not stagger a large table.

Accessibility: h1 plus section h2, chart summary/table, named navigation and filter region. Tab order matches reading order. Live changes use a restrained status region, not an aria-live dashboard wrapper.

Implementation: examples/dashboard.html is an independent no-backend showcase. It is a technical reference rather than an app architecture; the search and the filter over its seven rows only show how the two work. Replace its sample data and handlers with host components only after mapping existing contracts.

Content (PROPOSED, after the generation rules of the OpenUI dashboard library; see references/source-findings.md):

- Every headline number and view near the top tells the reader something the others there do not: no count beside its own share and no second chart of the same numbers, unless the request asks for both. Detail further down may break them down again.
- A last period still in progress looks like a fall beside complete ones. Say so once, next to the plot ("Nov to date"), draw that part dashed, and compare it only with the same days of the earlier period. Never show a projected number the data does not hold.
- Card and section titles name what is shown in a few plain words: not a question, not the request restated, not a generic heading ("Overview", "Key insights", "Trends", "Breakdown"). On a live dashboard the title names the measure, because the numbers change; a finding as the title belongs to a chart in a report (skill `chart`).
- Data that is missing says why, in words, where the eye looks for it: "stocktake" in the empty slot of the plot, "no figure yet" on the card. An asterisk, a tooltip or a note inside a closed table does not count. Data older than its own period ("today" from last month) says so at the top of the page, not only in your reply.
- A plot lets the reader read a value without tapping: a scale or numbers at the bars ([charts](charts.md)).
- Category labels read as people write them ("Health & beauty", not "health_beauty"); acronyms the reader uses stay.
- Add a filter only when something follows it, and not for a list of a dozen rows or fewer. Every number that covers the period changes with the period filter; otherwise the filter changes only its own label. A filter nothing reads is left out. All dashboard-wide filters sit in one bar.
- When a period filter controls the view, the filter states the time range: titles, subtitles and hints do not repeat a fixed period ("Last 30 days"), which goes stale on the next change. Without such a filter the time range stays next to each KPI ([UX writing](../references/ux-writing.md)).
- Previous-period values are the same measure in the same unit for the period before. When they are not available, leave the comparison out: never repeat the current values or invent a change.
- A limit of zero (critical bugs, failed checks) is a KPI where down is good, not a progress-to-target bar.
- A dashboard left open shows old numbers: live data gets a refresh interval, and freshness is shown as [charts](charts.md) says.
- A dashboard only shows data: no form and no write action inside it.

Reference: the main dashboard screen of each demo. Confidence: dashboard anatomy observed; cross-site canonical composition proposed.

Effects: glass tiers per [glass](../references/glass.md) (frosted chrome, at most one clear tile), E-HDR-1 scrolled header, E-PG-1 view fade — see [effects catalog](../references/effects-catalog.md). Optional.
