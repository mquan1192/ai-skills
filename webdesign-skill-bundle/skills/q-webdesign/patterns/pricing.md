# Pricing

PROPOSED, new in 1.2.0, page type `landing` only ([landing](../references/landing.md)).

Purpose: let visitors compare plans side by side and pick one. Anatomy: billing-period switch, 2–4 plan cards, one highlighted plan with its reason, one CTA per plan, detailed comparison table below.

| ID | Rule | Source |
|---|---|---|
| L-PRICE-1 | 2–4 plans (usually 3) side by side. Highlight one and say why ("fits teams of 5–20"), not just "Popular" | Baymard: plan pages are for side-by-side comparison [S]; rest is common practice [S, secondary] |
| L-PRICE-2 | The monthly / yearly switch is a real named control (radio group or switch) and states the saving; prices use `tabular-nums` with currency, unit and period | [typography](../references/typography.md), [forms](forms.md) |
| L-PRICE-3 | One CTA per plan. Detailed comparison table below; on mobile plans stack vertically and the comparison table scrolls horizontally inside its own labelled region | [tables](tables.md) |

States: monthly / yearly (prices and saving text change together, announced politely; focus stays on the switch), highlighted plan, plan unavailable (reason in words), currency / locale via `Intl.NumberFormat`, loading of a regional price (reserved width, no layout shift).

Accessibility: each plan card has a heading; the highlight is words plus style, not colour alone; CTA labels name the plan ("Start Team plan"); the comparison table has caption, `th scope` and check marks with text alternatives.

Honesty (LC8, L-PROOF-2): no fake discounts, crossed-out prices that never applied, or countdown timers. Show taxes and billing terms where the target requires.

Responsive: cards side by side from the wide tier; 2 + 1 or stacked at intermediate; stacked at mobile with the highlighted plan first only if DOM order matches. Card heights equal within the group; long feature lists collapse into the comparison table rather than stretching cards.

Effects: L-FX-11 card hover (lift ≤ 2 px), E-SW-1 `.q-fx-switch` for the billing switch; prices swap instantly (no count animation) — see [effects catalog](../references/effects-catalog.md). Optional.

Implementation: pricing section of `examples/landing.html`.
