# Motion system

All starter durations/easings in tokens/motion.json are PROPOSED. Measured values of the reference demos are listed in [effects catalog](effects-catalog.md) § 1. A CSS declaration gives configured timing; it does not prove frame delivery or end-to-end latency. WAAPI recordings may include CSS animations/transitions but do not identify all JavaScript animation frameworks.

Ready-made optional effects per component, with timing, reduced-motion behaviour and cost: [effects catalog](effects-catalog.md). Measured easings are available as optional tokens in `tokens/effects.css` (`--q-ease-out-quint`, `--q-ease-in-out`, `--q-ease-overshoot`); they are not mixed into motion.json.

## Rules

- R-MO1: enter with ease-out; exit with ease-in, shorter than the entrance; movement within the screen with ease-in-out. No bounce / elastic in business UI.
- R-MO2: one-off state changes 100–500 ms; large ones such as a modal or drawer 200–300 ms. We use the scale 120 / 180 / 280 / 420 ms through tokens. One named exception: the new-row flash E-ROW-3, `--q-duration-highlight` 1.8 s, because it must be noticed. Nothing else is longer.
- R-MO3: never animate from `scale(0)`; start at 0.9–0.98 with opacity; popovers set `transform-origin` towards their trigger.
- R-MO4: interactions stay interruptible; prefer `transition` (reverses from the current value) over `@keyframes`.
- R-MO5: never `transition: all`; list the properties.
- A clock that follows the user (press and hold, time to undo) and a waiting loop are not state changes: R-MO2 does not limit them. Examples: [effects actions](effects-actions.md), [effects status](effects-status.md).
- Overshoot easing is allowed in exactly two measured cases: the switch knob (E-SW-1, `--q-ease-overshoot`) and a rare status stamp (E-STAMP-1). Nowhere else.

Sources and details: [design rules](design-rules.md) § Motion.

## Choose the smallest mechanism
CSS transitions for one state change; CSS keyframes for a repeatable entrance; WAAPI for cancellable sequences needing runtime control. Use a library already present if a coordinated timeline, path morph or scroll scene cannot be expressed clearly otherwise. Never claim GSAP without direct evidence.

Proposed presets: feedback 120ms; ordinary control 180ms; disclosure, dialog and drawer 280ms; chart, gauge, reveal, sheen and hero zoom 420ms; short child stagger 40ms with at most 6 children and a 200ms cap. Exit may use the faster feedback duration. Prefer transform/opacity ([performance](performance.md) § 2). Do not animate height:auto with a guessed max-height; use a measured/interruptible height, `grid-template-rows: 0fr → 1fr`, or an existing accordion primitive. Layout resize such as a desktop rail is a deliberate exception: animate one shell column, keep text widths stable and profile the affected subtree.

## Lifecycle
Trigger → initial → intermediate → final → interruption → reversal → cleanup. Use a single state source, cancel/reverse existing work, and ignore stale completion callbacks after unmount. Preserve visible progress when reversing; transitions naturally interpolate from the current computed value. Keep entering/leaving layers inert at the appropriate time. Do not delay a required focus change until an arbitrary timeout.

Sidebar: toggle aria-expanded, interpolate shell width once, fade labels without changing their accessible names. Mobile drawer: overlay opacity + panel translation, focus managed by native dialog/project primitive. Card hover: ≤2px translation only for actionable cards, inside `@media (hover: hover)`; primary focus ring persists. Button press: 1px movement, disabled/pending state prevents duplicate submission through host behavior.

Chart entrance is decorative: its data and description are available immediately. Use a clip reveal without rescaling labels; update values without replaying the whole entrance. Avoid counting financial totals from zero if it obscures the real value. Skeleton opacity should be static under reduced motion.

## Dialog close without a JS state machine (E-MOD-2)

Where supported, a native `dialog` can fade out on close with CSS only: give the closed state the exit values, the `[open]` state the rest values, an `@starting-style` block with the entry values, and `transition-behavior: allow-discrete` on `display` and `overlay` alongside `opacity` / `transform`. Without support the dialog closes at once, which stays acceptable.

Support, checked against MDN browser-compat-data, 2026-12-22:
- `@starting-style`: Chrome 117, Firefox 129, Safari 17.5.
- `transition-behavior`: Chrome 117, Safari 17.4, Firefox 129 in part. A transition of `display` runs in Chrome 117 and later; Safari ran it from 18 but turned it off for `dialog` and popovers in 27; Firefox does not run it. So outside Chromium the entrance animates and the close does not.
- `overlay` is Chromium only: elsewhere the dialog leaves the top layer at once while it fades, so sticky bars may cover it for that moment.

Under reduced motion it closes at once everywhere. Focus return must not wait for the exit.

## Recommended limits by element type

Recommended limits from one vendor's guidance (motion-design-skill, MIT); they are inputs, not measured facts of our demos. Our proposed presets above stay the default; use this table to check a value that falls outside them.

| Element | Duration (ms) |
|---|---|
| Tooltip, micro feedback | 80–120 |
| Button, toggle | 120–180 |
| Icon change | 150–250 |
| Card enter / exit | 200–350 |
| Modal, dialog | 300–400 |
| Page transition | 400–600 |

- Exit is about 65–75 % of the entrance duration (enter 30–50 % longer). Longer travel may take longer: about 1.3x at 200 px against 100 px.
- Hover feedback starts in under 100 ms; press feedback in under 150 ms.
- Stagger: 20–40 ms per child for small items, 50–100 ms for larger ones; the whole sequence under 500 ms (our preset above is stricter: 6 children, 200 ms).
- With three or more animated elements, at most one third move at the same time; start the next when the first has nearly settled.
- Medical, financial and enterprise screens use low motion density: few moving elements, calm 200–400 ms values, no loops. The vendor suggests up to 600 ms for healthcare; we keep to 400 ms.
- The vendor puts a modal at 300–400 ms. R-MO2 wins: ours is 280 ms (`--q-duration-modal`).

## Reduced motion
Use @media(prefers-reduced-motion:reduce) to remove transforms, loops, reveal clips, smooth scroll and delays while preserving final visibility. JS matchMedia must also disable JS timelines/counters. Test mid-animation preference changes. No functionality may depend solely on animationend or transitionend firing.

## Measure
Capture getAnimations().effect.getComputedTiming()/getKeyframes(), computed transition properties, and rAF samples around a real user action. Compare before/after screenshots and test rapid reversal. Keep theme, route, viewport and timestamp with each measurement. Declare unknown duration/easing where unavailable; proposed defaults must have separate fields.

## Optional theme reveal

A later source measurement captured Cirrel using a 450ms circular clip-path Animation together with a browser View Transition. That is one measured source effect; it does not establish a JS framework or the rest of its motion timings. The independent [theme-reveal.js](../examples/theme-reveal.js) and [companion CSS](../examples/theme-reveal.css) provide an optional pattern with caller-supplied timing, feature fallback, supersession and reduced-motion handling. They are not imported by the starter. Theme changes should stay immediate unless the target approves the effect. Test pointer origin, rapid toggles, reduced-motion changes and final preference separately from a visual reveal. Page transitions (E-PG-1 … 3) follow the same rule: enhancement only, instant fallback.
