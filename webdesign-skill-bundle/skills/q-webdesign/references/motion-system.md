# Motion system

All starter durations/easings in tokens/motion.json are PROPOSED. Measured source values belong to the Research pack's MOTION_CATALOG.md with evidence identifiers. A CSS declaration gives configured timing; it does not prove frame delivery or end-to-end latency. WAAPI recordings may include CSS animations/transitions but do not identify all JavaScript animation frameworks.

Ready-made optional effects per component, with timing, reduced-motion behaviour and cost: [effects catalog](effects-catalog.md). Measured easings are available as optional tokens in `tokens/effects.css` (`--q-ease-out-quint`, `--q-ease-in-out`, `--q-ease-overshoot`); they are not mixed into motion.json.

## Rules

- R-MO1: enter with ease-out; exit with ease-in, shorter than the entrance; movement within the screen with ease-in-out. No bounce / elastic in business UI.
- R-MO2: most animations 100–500 ms; large changes such as a modal 200–300 ms.
- R-MO3: never animate from `scale(0)`; start at 0.9–0.98 with opacity; popovers set `transform-origin` towards their trigger.
- R-MO4: interactions stay interruptible; prefer `transition` (reverses from the current value) over `@keyframes`.
- R-MO5: never `transition: all`; list the properties.
- Overshoot easing is allowed in exactly two measured cases: the switch knob (E-SW-1, `--q-ease-overshoot`) and a rare status stamp (E-STAMP-1). Nowhere else.

Sources and details: [design rules](design-rules.md) § Motion.

## Choose the smallest mechanism
CSS transitions for one state change; CSS keyframes for a repeatable entrance; WAAPI for cancellable sequences needing runtime control. Use a library already present if a coordinated timeline, path morph or scroll scene cannot be expressed clearly otherwise. Never claim GSAP without direct evidence.

Proposed presets: feedback 120ms; ordinary control 180ms; disclosure/dialog 280ms; chart reveal 420ms; short child stagger 40ms with at most 6 children and a 200ms cap. Exit may use the faster feedback duration. Prefer transform/opacity ([performance](performance.md) § 2). Do not animate height:auto with a guessed max-height; use a measured/interruptible height, `grid-template-rows: 0fr → 1fr`, or an existing accordion primitive. Layout resize such as a desktop rail is a deliberate exception: animate one shell column, keep text widths stable and profile the affected subtree.

## Lifecycle
Trigger → initial → intermediate → final → interruption → reversal → cleanup. Use a single state source, cancel/reverse existing work, and ignore stale completion callbacks after unmount. Preserve visible progress when reversing; transitions naturally interpolate from the current computed value. Keep entering/leaving layers inert at the appropriate time. Do not delay a required focus change until an arbitrary timeout.

Sidebar: toggle aria-expanded, interpolate shell width once, fade labels without changing their accessible names. Mobile drawer: overlay opacity + panel translation, focus managed by native dialog/project primitive. Card hover: ≤2px translation only for actionable cards, inside `@media (hover: hover)`; primary focus ring persists. Button press: 1px movement, disabled/pending state prevents duplicate submission through host behavior.

Chart entrance is decorative: its data and description are available immediately. Use a clip reveal without rescaling labels; update values without replaying the whole entrance. Avoid counting financial totals from zero if it obscures the real value. Skeleton opacity should be static under reduced motion.

## Dialog close without a JS state machine (E-MOD-2)

Where supported, a native `dialog` can fade out on close with CSS only: give the closed state the exit values, the `[open]` state the rest values, an `@starting-style` block with the entry values, and `transition-behavior: allow-discrete` on `display` and `overlay` alongside `opacity` / `transform`. Browser support as reported (not re-verified 2026-11-11): Chrome 117, Safari 17.5, Firefox 129. Without support the dialog closes at once, which is the 1.1.0 behaviour and stays acceptable. Under reduced motion it closes at once everywhere. Focus return must not wait for the exit.

## Reduced motion
Use @media(prefers-reduced-motion:reduce) to remove transforms, loops, reveal clips, smooth scroll and delays while preserving final visibility. JS matchMedia must also disable JS timelines/counters. Test mid-animation preference changes. No functionality may depend solely on animationend or transitionend firing.

## Measure
Capture getAnimations().effect.getComputedTiming()/getKeyframes(), computed transition properties, and rAF samples around a real user action. Compare before/after screenshots and test rapid reversal. Keep theme, route, viewport and timestamp with each measurement. Declare unknown duration/easing where unavailable; proposed defaults must have separate fields.

## Optional theme reveal

A later source measurement captured Cirrel using a 450ms circular clip-path Animation together with a browser View Transition. That is one measured source effect; it does not establish a JS framework or the rest of its motion timings. The independent [theme-reveal.js](../examples/theme-reveal.js) and [companion CSS](../examples/theme-reveal.css) provide an optional pattern with caller-supplied timing, feature fallback, supersession and reduced-motion handling. They are not imported by the starter. Theme changes should stay immediate unless the target approves the effect. Test pointer origin, rapid toggles, reduced-motion changes and final preference separately from a visual reveal. Page transitions (E-PG-1 … 3) follow the same rule: enhancement only, instant fallback.
