# Quality gates

## Tiers
Each gate carries an ID and a tier: **T1 must** (blocks hand-over, never waived) · **T2 waivable** (blocks unless the report lists `Waived: <ID>: <reason>`, reason ≥ 10 characters, accepted by the reviewer) · **T3 advice** (never blocks; fix or explain). A waived T1 gate counts as FAIL. IDs are never reused.

## Required for the affected scope
- W1 Functional (T1): existing action, validation, sort/filter and navigation contracts remain correct. Never delete handlers to pass a test.
- W2 Visual (T2): before/after same viewport/content (`q design shot PAGE.html --before old.png`); consistent spacing/radius/type, clear hierarchy; both themes (R-CO5); no clipped controls or unreadable layers; no item of [anti-patterns](anti-patterns.md) unless the target design chose it.
- W3 Interaction (T1): hover, focus-visible, pressed, disabled, selected, expanded, pending, error/empty as applicable. Escape and focus return for overlays; rapid motion reversal without stale state. Hover effects only inside `@media (hover: hover)`. ja / vi UI: `lang` set; Enter never submits during IME composition ([typography](typography.md)).
- W4 Responsive (T2): core matrix 2560×1440, 1920×1080, 1440×900, 1280×800, 768×1024, 390×844, 360×780 as relevant; extended set before release ([screens and devices](screens-devices.md) § 7). `q design render-check PAGE.html` renders 375 / 768 / 1280 px (FAIL R01 overflow, R02 script or resource error, R03 not finished or empty; `CHECK R01` = width not measured, say so; exit 3 = "layout not rendered"); `--full` adds text at 150 % (R07) and Firefox. To look: `q design shot PAGE.html --width 390`. No whole-page horizontal overflow; table overflow intentional and reachable.
- W5 Theme (T2, waived only by the owner): light and dark, three-position switch, colour lock ([themes](light-dark-themes.md)); choice survives reload; auto works; blocked storage recovers; user work kept.
- W6 Motion (T1): durations within the [limits by element type](motion-system.md), exit shorter than entrance, stagger < 500 ms, ≤ 1/3 of elements moving; no functional dependency on transitionend; reduced motion removes movement and reveals final content; no persistent resource/listener leak.
- W7 Accessibility (T1): semantic labels, focus, contrast (each text colour measured as a pair with its background), target sizes, table/chart alternatives. `render-check` measures the shown text in both themes (R04) and finds controls without a name (R05); `--full` hints at Tab order, reach and focus (R06). CHECK = look, then fix or explain. Use the [test table](accessibility.md). Automated axe is useful if available; record tool/version/scope. Manual keyboard and screen-reader checks are distinct.
- W8 Engineering (T1; ui-lint findings keep their own level): appropriate build/lint/typecheck/tests; no new runtime console errors or broken local resources. Keep the repository's checks. Run `q design ui-lint` on the changed CSS and HTML / JSX in one call and report its findings (QL01–QL31); QL22 (R-TY3) needs both to see input sizes inherited from a parent class.

## Effects gate (when glass or effects from the catalog are used)
1. E1 (T2): Each effect has a purpose, its catalog ID and its reduced-motion behaviour ([effects catalog](effects-catalog.md)).
2. E2 (T1): Glass: all five fallbacks present (no support, reduced transparency, more contrast, forced colors, small/weak device) ([glass](glass.md) § 3); no glass in glass; data on solid surfaces.
3. E3 (T1): Composite contrast receipt for every glass tier used × both themes.
4. E4 (T2): Within the limits of [performance](performance.md) § 3 (blurred surfaces, radius, area, loops, stagger); only allowed properties animated (§ 2).
5. E5 (T2): Trace per [performance](performance.md) § 4 for modal open, sidebar collapse and scrolling under glass, or state that it did not run.
6. E6 (T2): Checked at the core viewport matrix × 2 themes × reduced motion.

## Landing gate (page type `landing`)
1. L1 (T2): The hero's LCP element is identified in DevTools; no effect touches it (no `opacity: 0` start, no lazy loading, no blur or clip).
2. L2 (T2): L-HERO-2 (heading + CTA in the first screen) and L-HERO-3 (next section's edge shows) pass at the 9-viewport landing matrix ([screens landing](screens-landing.md)) × 2 themes.
3. L3 (T1): Content is fully visible with JS disabled, in print and under reduced motion; scroll effects meet the three conditions of [effects landing](effects-landing.md).
4. L4 (T2): Within the landing budget ([performance](performance.md) § 5); scroll trace at 4× CPU throttling without long tasks caused by effects.
5. L5 (T1): Composite contrast receipt for the hero heading and the glass panel.
6. L6 (T1): Proof and pricing use real data only (L-PROOF-2); moving strips can be paused.

## Polish checklist (mode `polish`, last pass before hand-over; T3)
- Alignment and spacing follow the scale; groups visible (R-SP2); concentric corners.
- Type: one scale, lines ≤ 75ch, no text < 12px, prose leading and paragraph gap (R-TY5, R-TY6).
- Colour: one accent emphasis per region; hover/pressed derived from the base; no grey on colour.
- States complete for every interactive element in both themes; focus ring never hidden by hover or sticky bars.
- Icons consistent (SVG, one stroke weight, named); no emoji icons.
- Copy follows [UX writing](ux-writing.md): verbs on buttons, helpful errors, three kinds of empty state.
- Motion: durations from the scale, easing per R-MO1, nothing animating without a purpose.
- Remove leftovers: unused classes, debug outlines, placeholder text.
- Product-swap test ([anti-patterns](anti-patterns.md) AP-T); clear the AP-19–AP-47 hits that apply.

## Harden checklist (mode `harden`, robustness; T3, T1 when the item breaks W1 or W7)
- Edge-case matrix per component ([components](components.md)).
- Long text: names, numbers, translations (+30–40 %), no clipping of buttons, tabs or table headers.
- Empty, loading, error, offline, permission-denied and partial-data states each have their own message and action.
- Extreme data: 0, negative, very large numbers, many rows, missing values, long words without spaces.
- Input: paste allowed, correct `type` / `inputmode` / `autocomplete`, mobile inputs ≥ 16px, errors keep values.
- Overflow: 320px width, 200% zoom, landscape phone, keyboard covering forms, safe areas.
- Preferences: reduced motion, reduced transparency, more contrast, forced colors, dark mode on Samsung Internet.
- Failure of optional features: no backdrop-filter, no view transitions, no container queries, blocked storage, JS error in an effect script.

## Report format
Outcome: PASS | PASS_WITH_LIMITATIONS | FAIL (an open T1 or unwaived T2 gate). List gate IDs with results and any `Waived:` lines. FULL QA only: one fresh-context reviewer ([UI audit](ui-audit-workflow.md)). List actual commands/tool versions, tested routes/themes/viewports and evidence paths. Keep automated, manual, static and simulated results apart. Name the runtime/device/screen-reader checks that did not run. A screenshot comparison never proves that every route or accessibility criterion passed.

## Six behavior probes
1. New dashboard light/dark → choose tokens, composition, theme init and browser matrix.
2. Inconsistent UI audit → evidence-based prioritized findings; no unrequested rewrite.
3. Sidebar jank → inspect one shell transition, interruption and reduced motion before adding a library.
4. Dark-only fix → scoped role mapping, compare unchanged light baseline, preserve storage preference.
5. Mobile overflow → identify responsible descendant, contain table/nav locally, test focus and zoom.
6. Legacy component polish → keep props/events/validation; small CSS/token diff, functional check.
These probes are a rubric for a person unless a model runtime executes them.

For an adopted design profile, record the target-approved source and parameter mapping. Recompute the actual mode/state pairs, include alpha/backdrop assumptions and report missing roles. Do not turn a source snapshot labeled VERIFIED into an independent source-file verification.
