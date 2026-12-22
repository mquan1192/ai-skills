# Design philosophy

## Decision order
Functional stability → hierarchy and clarity → consistency → theme quality → purposeful motion → responsive usability → accessibility → performance. Accessibility is a constraint at every step, not a final decoration.

First determine the job: scanning business health, comparing a trend, acting on a record, or entering information. Give each screen one dominant task. Status, timeframe, unit and comparison baseline belong next to a KPI; actions that change records belong beside the relevant record or selection.

## Direction pass (new screens only)

Before the code of a new screen or page without an approved design; skip it for a fix, an audit or a screen that follows an existing design. A [style direction](style-directions.md) the owner picked is the starting point of the plan, not the plan; show the plan to the owner unless the choice was delegated ([contract](project-design-contract.md)).

1. Name the subject, the user and the one job. Take shape, colour and words from that world, not from other products' pages.
2. Write a plan of at most 12 lines: 4–6 named colours, type roles, the layout in one sentence plus an ASCII sketch, one signature element.
3. Ask: would I draw the same plan for another product in this category? Change every part where the answer is yes, and say what changed. Check the plan against the [default looks](style-directions.md) (§ 3).
4. Only then write code. Spend boldness in one place; keep the rest quiet.

On a work screen the direction may set type, colour, density and one signature element, never the navigation or the controls: users must find those where they expect them. Colours of the plan still pass the [contrast gate](contrast-gate.md).

## Landing pages
A landing / marketing page follows the same decision order, but its job is one conversion: a visitor understands the offer and takes the primary action. That allows larger type, more space and scroll motion that would be noise in an app; it never allows fake proof, hidden content or effects that delay the first screen. Record the page type in the design contract and relax app rules only as listed in [landing](landing.md) § 6.

## Canonical proposal
Cirrel motivates bounded glass, depth and navigation continuity; Fernly motivates grouping and calm dashboard hierarchy; Prism motivates live-data controls and alternate representations; Ledge motivates inventory context; Coffer motivates clear business workflows. These are directions, not a percent-weighted style mixture. Precise measured findings and limits are in source-findings.md.

Use stable content surfaces, restrained blue emphasis, independent light/dark contrast, tabular numbers, consistent corners and a compact duration scale. Decoration belongs outside text regions. Glass is optional and tiered ([glass](glass.md)): `solid` for dense/long tables, forms, low-power devices or uncertain backdrops; `frosted` for navigation chrome; `clear` only for one floating surface over a controlled backdrop.

## Optional variants
- Calm workspace: muted surfaces, green or neutral accent, minimal shadows.
- Analytics console: darker high-density canvas, stable numeric cells, visible pause control for updates.
- Commerce desk: warm neutral surfaces, compact row actions, persistent filter state.
More directions and open-licence font pairs: [style directions](style-directions.md). A variant changes tokens, not the semantic meaning of success/warning/error. Keep the host product's brand unless a redesign is requested.

## Anti-patterns
A bright blank canvas without grouping; pure-black inversion; arbitrary radius per component; translucent text surfaces over bright moving objects; hover as the only action; KPI values animating width; nested CSS overrides; adding dependencies for a 180ms fade. Remove unnecessary effects before adding compensating layers. Full list with fixes: [anti-patterns](anti-patterns.md). Numbered rules: [design rules](design-rules.md).
