# Quality gates

## Required for the affected scope
- Functional: existing action, validation, sort/filter and navigation contracts remain correct. Do not simulate passing tests by deleting handlers.
- Visual: before/after same viewport/content; consistent spacing/radius/type and clear hierarchy; both themes where supported; no clipped controls or unreadable layers; no item of [anti-patterns](anti-patterns.md) unless the target design chose it.
- Interaction: hover, focus-visible, pressed, disabled, selected, expanded, pending, error/empty as applicable. Escape and focus return for overlays; rapid motion reversal without stale state. Hover effects only inside `@media (hover: hover)`.
- Responsive: core matrix 2560×1440, 1920×1080, 1440×900, 1280×800, 768×1024, 390×844, 360×780 as relevant; extended set before release ([screens and devices](screens-devices.md) § 7). Record actual coverage. No whole-page horizontal overflow; table overflow intentional and reachable.
- Theme: explicit choice survives reload; system follows OS; invalid/blocked storage recovers; theme changes preserve user work.
- Motion: no functional dependency on transitionend; reduced motion removes movement and reveals final content; no persistent resource/listener leak.
- Accessibility: semantic labels, focus, contrast, target sizes, table/chart alternatives. Automated axe is useful if available; record tool/version/scope. Manual keyboard and screen-reader checks are distinct.
- Engineering: appropriate build/lint/typecheck/tests; no new runtime console errors or broken local resources. Respect existing repository checks. Run `python scripts/ui_lint.py` on changed CSS/HTML when present and report its findings. Run it with the CSS and the HTML / JSX in the same call; QL22 (R-TY3) needs both to see input sizes inherited from a parent class.

## Effects gate (when glass or effects from the catalog are used)
1. Each effect has a purpose, its catalog ID and its reduced-motion behaviour ([effects catalog](effects-catalog.md)).
2. Glass: all five fallbacks present (no support, reduced transparency, more contrast, forced colors, small/weak device) ([glass](glass.md) § 3); no glass in glass; data on solid surfaces.
3. Composite contrast receipt for every glass tier used × both themes.
4. Within the limits of [performance](performance.md) § 3 (blurred surfaces, radius, area, loops, stagger); only allowed properties animated (§ 2).
5. Trace per [performance](performance.md) § 4 for modal open, sidebar collapse and scrolling under glass, or state that it did not run.
6. Checked at the core viewport matrix × 2 themes × reduced motion.

## Landing gate (page type `landing`)
1. The hero's LCP element is identified in DevTools; no effect touches it (no `opacity: 0` start, no lazy loading, no blur or clip).
2. L-HERO-2 (heading + CTA in the first screen) and L-HERO-3 (next section's edge shows) pass at the 9-viewport landing matrix ([screens and devices](screens-devices.md) § 8) × 2 themes.
3. Content is fully visible with JS disabled, in print and under reduced motion; scroll effects meet the three conditions of [effects catalog](effects-catalog.md) § 5.
4. Within the landing budget ([performance](performance.md) § 5); scroll trace at 4× CPU throttling without long tasks caused by effects.
5. Composite contrast receipt for the hero heading and the glass panel.
6. Proof and pricing use real data only (L-PROOF-2); moving strips can be paused.

## Polish checklist (mode `polish`, last pass before hand-over)
- Alignment and spacing follow the scale; groups visible (R-SP2); concentric corners.
- Type: one scale, line lengths ≤ 75ch, no text < 12px, headings balanced.
- Colour: one accent emphasis per region; hover/pressed derived from the base; no grey on colour.
- States complete for every interactive element in both themes; focus ring never hidden by hover or sticky bars.
- Icons consistent (SVG, one stroke weight, named); no emoji icons.
- Copy follows [UX writing](ux-writing.md): verbs on buttons, helpful errors, three kinds of empty state.
- Motion: durations from the scale, easing per R-MO1, nothing animating without a purpose.
- Remove leftovers: unused classes, debug outlines, placeholder text.

## Harden checklist (mode `harden`, robustness)
- Long text: names, numbers, translations (+30–40 %), no clipping of buttons, tabs or table headers.
- Empty, loading, error, offline, permission-denied and partial-data states each have their own message and action.
- Extreme data: 0, negative, very large numbers, many rows, missing values, long words without spaces.
- Input: paste allowed, correct `type` / `inputmode` / `autocomplete`, mobile inputs ≥ 16px, errors keep values.
- Overflow: 320px width, 200% zoom, landscape phone, keyboard covering forms, safe areas.
- Preferences: reduced motion, reduced transparency, more contrast, forced colors, dark mode on Samsung Internet.
- Failure of optional features: no backdrop-filter, no view transitions, no container queries, blocked storage, JS error in an effect script.

## Report format
Outcome: PASS | PASS_WITH_LIMITATIONS | FAIL. List actual commands/tool versions, tested routes/themes/viewports and evidence paths. Separate automated assertions, manual observations, static review and simulated skill behavior. Include missing runtime/model/device/screen-reader validation. Never convert a screenshot comparison into a claim that every route or every accessibility criterion passed.

## Six behavior probes
1. New dashboard light/dark → choose tokens, composition, theme init and browser matrix.
2. Inconsistent UI audit → evidence-based prioritized findings; no unrequested rewrite.
3. Sidebar jank → inspect one shell transition, interruption and reduced motion before adding a library.
4. Dark-only fix → scoped role mapping, compare unchanged light baseline, preserve storage preference.
5. Mobile overflow → identify responsible descendant, contain table/nav locally, test focus and zoom.
6. Legacy component polish → preserve props/events/validation; small CSS/token diff, relevant functional check.
These probes are a human simulation rubric unless a model runtime actually executes them.

For an adopted design profile, record the target-approved source and parameter mapping. Recompute the actual mode/state pairs, include alpha/backdrop assumptions and report missing roles. Do not turn a source snapshot labeled VERIFIED into an independent source-file verification.
