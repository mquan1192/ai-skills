# Cards, KPIs and async states

Purpose: group a coherent unit and expose its main signal. Anatomy: heading, value/content, unit/timeframe, comparison/support, optional action. A card is not clickable merely because it has a hover shadow; use a real link/button for the action and avoid nested interactive targets.

KPI: tabular numbers, stable value region, explicit delta baseline and text direction (+/−/no change). A favorable metric depends on its meaning; falling overdue balance may be positive. Do not infer business semantics from the sign alone.

Themes: surface text/muted/border; status on a matched soft surface. The glass card uses a solid fallback and is reserved for a controlled backdrop. Radius/padding are consistent with siblings. Interactive state uses a small lift only for actionable cards, with the same feedback on focus-visible.

Responsive: min-width:0; wrap labels, don't shrink numbers to illegibility; allow the card to grow. Equalize height only within comparable card groups. A supporting chart cannot push the primary value out of view.

Motion: 180ms transform feedback, at most 2px translation; a stronger shadow, if any, is pre-drawn on a pseudo-element and only its opacity changes (never transition `box-shadow`). Hover lift sits inside `@media (hover: hover)`. KPI counting is optional and off by default. Values should be real immediately for assistive technology; do not announce each counter tick. Reduced motion removes lift/looping.

Loading: reserve final dimensions, set aria-busy on the content region, expose an accessible loading label, keep skeleton shapes hidden from AT. Empty: explain filter/data reason and a relevant next action. Error: persistent text with retry only when retry exists; never render fake success data. Disabled widgets explain unavailable context rather than using opacity alone.

Implementation: examples/patterns.css (.card, .glass-card, .kpi) and dashboard.html. Reference: Cirrel, Fernly and Prism dashboard screens ([source findings](../references/source-findings.md)); source async states not triggered are UNKNOWN. All defaults and fallback behavior here are PROPOSED.

Effects: E-CARD-1 lift (`.q-fx-card-lift`), E-CARD-2 spotlight, E-CARD-3 glass edge, E-SK-1 skeleton, E-STAMP-1 stamp — see [effects components](../references/effects-components.md). Optional.
