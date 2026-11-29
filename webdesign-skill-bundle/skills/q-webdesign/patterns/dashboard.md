# Responsive dashboard composition

PROPOSED. Source directions: Cirrel depth/navigation; Fernly task dashboard hierarchy; Prism analytics; Ledge stock; Coffer receivables. See references/source-findings.md for actual coverage.

Purpose: scanning → comparison → action. Anatomy: page title/time range, 3–4 comparable KPIs, primary chart, secondary goal/context, operational table. Keep metrics from different periods labeled rather than presenting them as directly comparable.

Themes: canvas separates surface groups. Data regions favor opaque cards; glass can be used on one summary panel. Chart series have semantic colors and text legend. Shadows do not carry hierarchy alone.

Responsive: 4 KPI columns at wide widths, 2 at intermediate, 1 at mobile as content warrants. Main plot and context use 2fr/1fr then stack. Table scrolls internally. No fixed 900px dashboard height; natural document scrolling and a stable sidebar.

States: initial skeleton reserves card heights, loaded, empty after filter, recoverable error. Header actions stay near the title on mobile, wrap instead of overlapping. Pending filters disable only the relevant controls.

Motion: chart reveal once per entry, tiny actionable-card hover, no entrance on every update. Header/KPI values are immediately readable under reduced motion. Do not stagger a large table.

Accessibility: h1 plus section h2, chart summary/table, named navigation and filter region. Tab order matches reading order. Live changes use a restrained status region, not an aria-live dashboard wrapper.

Implementation: examples/dashboard.html is an independent no-backend showcase. It is a technical reference rather than an app architecture. Replace its sample data and handlers with host components only after mapping existing contracts.

Reference images: Research pack preflight-1440.png for each site and Cirrel route-000.png. Confidence: dashboard anatomy observed; cross-site canonical composition proposed.

Effects: glass tiers per [glass](../references/glass.md) (frosted chrome, at most one clear tile), E-HDR-1 scrolled header, E-PG-1 view fade — see [effects catalog](../references/effects-catalog.md). Optional.
