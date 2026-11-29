# Effects catalog

Optional effects layer, new in 1.2.0. Every effect is opt-in: load `tokens/effects.css` after `tokens/design-tokens.css`, then use only the `.q-fx-*` classes of `examples/effects.css` that the target needs. The approved target design wins over every value here ([design contract](project-design-contract.md)). Glass tiers: [glass](glass.md). Budget: [performance](performance.md). Motion rules: [motion system](motion-system.md).

Labels: **OBSERVED** = value read from the Research package evidence of the five reference demos (path under `Q-WebDesign-Research/`; `…/` = `evidence/continuation-20261111/`); **PROPOSED** = our recommendation; **UNKNOWN** = not measured. Hover, focus and pressed values of the reference demos were not captured, so every hover / focus / pressed value below is PROPOSED (see `LIMITATIONS.md`).

Short names: **E-out** = `--q-ease-out-quint` (`cubic-bezier(.22,1,.36,1)`, OBSERVED on Cirrel, Fernly, Prism); **E-inout** = `--q-ease-in-out` (`cubic-bezier(.65,0,.35,1)`, OBSERVED on Cirrel); **E-over** = `--q-ease-overshoot` (`cubic-bezier(.34,1.56,.64,1)`, OBSERVED on Ledge, allowed only for E-SW-1). Durations default to the starter scale 120 / 180 / 280 / 420 ms (PROPOSED). **RM** = behaviour under `prefers-reduced-motion: reduce`. **Cost**: Low = compositor only; Mid = small repaint; High = layout or large blur.

## 1. Measured source effects (evidence first)

| ID | Source | Effect | Value (OBSERVED) | Evidence |
|---|---|---|---|---|
| M-01 | Cirrel | Strong glass, dark (sidebar, tiles, buttons) | `blur(30px) saturate(1.5) brightness(.5)`; bg alpha .50–.56 | `evidence/cirrel/route-000.json` |
| M-02 | Cirrel | Strong glass, light | `blur(30px) saturate(2)`; button bg alpha .44 | `evidence/continuation-20261111/cirrel/appearance-before-reload.json` |
| M-03 / M-04 | Cirrel | Glass edge light + wide negative-spread shadow | inset 1px ring + inset top highlight + 1–2px contact shadow + wide shadow with negative spread | as M-01 / M-02 |
| M-05 | Cirrel | Controlled backdrop behind glass | 140° linear wall gradient + radial "orbs" + grain image (not reused) | as M-01 |
| M-06 | Cirrel | Circular theme reveal | WAAPI `clip-path` 450 ms E-inout + view-transition group 250 ms | `…/cirrel/theme-system.json` |
| M-07 | Cirrel | Live bars + breathing dot | `scaleY` 900 ms E-out; opacity .1→.45, 2 s loop | `…/cirrel/sidebar-reversal-light.json` |
| M-08 | Cirrel | Stamp drops in | 500 ms `cubic-bezier(.3,1.6,.5,1)`, `rotate(-12deg) scale(2.2)` → `scale(1)`, opacity 0 → .82 (declaration only; trigger not exercised) | `evidence/cirrel/route-000.json` |
| M-09 | Cirrel | Sidebar collapse | 256 → 84 px; duration UNKNOWN | `…/cirrel/sidebar-collapse-light-trace.json` |
| M-10 | Fernly | Dialog entrance | 350 ms E-out from `opacity 0, translateY(14px) scale(.98)` | `…/fernly/project-form-light-trace.json` |
| M-11 | Fernly | Drawer, scrim, arrow | panel transform 450 ms E-out; scrim opacity 300 ms; arrow transform 300 ms | `…/fernly/accent-forest.json` |
| M-12 | Fernly | Two-layer focus ring | gap ring 3 px in surface colour + 5 px accent ring | as M-11 |
| M-13 | Prism | Light header glass | `blur(10px)`; bg alpha .70 | `…/prism/access-recheck.json` |
| M-14 | Prism | Ping dot | scale 1 → 3.2, opacity .85 → 0, 1.6–1.8 s `cubic-bezier(.2,.6,.3,1)` loop | as M-13 |
| M-15 | Prism | Theme switch | WAAPI 380 ms `cubic-bezier(.4,0,.2,1)` + view-transition group 250 ms | as M-13 |
| M-16 | Prism | Card / legend fade; gauge stroke | opacity 250 ms; `stroke` 400 ms | as M-13 |
| M-17 | Prism | Card glow element | 360×360 round element; behaviour not recorded (INFERRED pointer spotlight) | `…/prism/dark-1920.json` |
| M-18 | Ledge | Topbar glass | `blur(16px) saturate(1.3)`; bg alpha .82 | `…/ledge/access-recheck.json` |
| M-19 | Ledge | Switch with slight overshoot | knob transform 350 ms E-over; track 250 ms | as M-18 |
| M-20 | Ledge | New-row flash; beacon | `newrow` 2.4 s ease-out (colour not recorded); beacon scale 1 → 3.2, opacity .6 → 0, 1.8 s loop | as M-18 |
| M-21 | Coffer | Topbar + tabbar glass | `blur(14px) saturate(1.3)`; bg alpha .86 | `…/coffer/access-recheck.json` |
| M-22 | Coffer, Ledge | Row hover; tooltip | row `background-color` 150 ms; tooltip opacity 150 ms | as M-21, M-18 |
| M-23 | Fernly, Ledge, Coffer | Control colour / background / border | mostly 200 ms | files above |

What the numbers say: three demos share E-out; four of five keep glass on the top bar / tab bar only (alpha .70–.86, blur 10–16 px); only Cirrel uses strong glass, and only over a backdrop designed for it. Shadows follow one shape: a 1–2 px contact layer plus a wide layer with negative spread; in dark themes two demos drop card shadows for a 1 px border.

## 2. Component effects

| ID | Class | Component | Effect and purpose | Timing | How (CSS) | RM | Cost | Basis |
|---|---|---|---|---|---|---|---|---|
| E-BTN-1 | `.q-fx-btn-hover` | Button | Hover changes fill: "this is clickable" | 120–200 ms | transition `background-color`, `border-color`, `color`; inside `@media (hover: hover)` | keep (no movement) | Mid, small | M-23 |
| E-BTN-2 | `.q-fx-btn-press` | Button | Press sinks slightly | 120 ms | `translateY(1px)`; alternative `scale(.98)` | drop transform | Low | starter rule; PROPOSED |
| E-BTN-3 | `.q-fx-btn-busy` | Button | Pending: spinner replaces icon, width stays | spinner 1 s loop | `aria-busy`; rotate with `transform` | static spinner + text | Low | starter rule |
| E-BTN-4 | `.q-fx-btn-sheen` | Primary button | One light sweep on hover | 600–900 ms E-out, once | gradient pseudo-element, `translateX`; parent `overflow: hidden` | none | Low | PROPOSED |
| E-INP-1 | `.q-fx-input-focus` | Input | Focus ring appears smoothly | 120 ms | `outline-offset` / `box-shadow` on the ring only; two layers (surface gap + accent) | instant | Mid, small | M-12 |
| E-INP-2 | `.q-fx-field-error` (+ `.is-open`) | Input | Error message opens; never shakes | 180 ms E-out | `grid-template-rows: 0fr → 1fr` + opacity | instant | Mid (local layout) | starter rule "no shake" |
| E-SW-1 | `.q-fx-switch` | Switch | Knob slides with slight overshoot | knob 350 ms E-over; track 250 ms | `transform: translateX` on knob | jump | Low | M-19; the only E-over use besides E-STAMP-1 |
| E-CARD-1 | `.q-fx-card-lift` | Actionable card | Hover lifts ≤ 2 px, stronger shadow | 180 ms E-out | `translateY(-2px)`; stronger shadow pre-drawn on a pseudo-element, animate only its `opacity` | no lift, keep border change | Low | starter rule; shadow shape M-03 |
| E-CARD-2 | `.q-fx-spotlight` | Card / tile | Light spot follows the pointer | follows pointer; fades out 250 ms | `radial-gradient` at `--mx` / `--my`; one listener on the grid; only `(hover: hover) and (pointer: fine)` | none | Mid | M-17; pointermove rule in performance.md |
| E-CARD-3 | `.q-fx-card-edge` | Glass card | Light top edge | static | `inset 0 1px 0` light + `inset 0 0 0 1px` | — | Low | M-03, M-04 |
| E-ROW-1 | `.q-fx-row-hover` | Table row | Hover tints the row | 120–150 ms | `background-color`; no transform | keep | Mid, per row | M-22 |
| E-ROW-2 | `.q-fx-row-actions` | Table row | Row actions show on hover and `:focus-within`; always visible on touch | 120 ms | `opacity` | instant | Low | PROPOSED; "hover is never the only path" |
| E-ROW-3 | `.q-fx-row-new` | New row | Background flashes once, then settles | 1.2–2.4 s ease-out, once | keyframe `background-color` | none; keep a "New" label | Mid | M-20 |
| E-SB-1 | `.q-fx-sidebar-rail` | Sidebar | Collapse to rail | 280 ms E-out (PROPOSED; source UNKNOWN) | one grid column changes width; labels fade 180 ms | jump | High (layout), one element only | M-09 |
| E-SB-2 | `.q-fx-drawer` | Mobile sidebar | Drawer slides in over a scrim | panel 450 ms E-out; scrim 300 ms | `transform: translateX`; native `dialog` | instant | Low | M-11 |
| E-SB-3 | `.q-fx-nav-pill` | Current nav item | Indicator slides between items | 280 ms E-out | one indicator element, `transform: translateY` | jump | Low | PROPOSED, optional |
| E-TAB-1 | `.q-fx-tab-indicator` | Tabs / segmented | Indicator slides | 180–280 ms E-out | `transform: translateX` + `scaleX` | jump | Low | optional; not required by the starter |
| E-MOD-1 | `dialog.q-fx-modal` | Modal | Rises in | 350 ms E-out from `opacity 0, translateY(14px) scale(.98)` | keyframe or `@starting-style` | instant | Low | M-10 |
| E-MOD-2 | `dialog.q-fx-modal` (same class) | Modal | Fades out on close without a JS state machine | 150–200 ms ease-in | `@starting-style` + `transition-behavior: allow-discrete` on `display` and `overlay`; without support it closes at once | instant | Low | PROPOSED (browser support: [motion system](motion-system.md)) |
| E-MOD-3 | `dialog.q-fx-modal::backdrop` | Modal backdrop | Fades in; optional 4–8 px blur | 300 ms | `::backdrop` transition `background-color`; blur desktop only, off by default | instant | Low; High with blur | M-11 |
| E-POP-1 | `.q-fx-popover` | Dropdown / popover | Opens from its trigger | in 150–180 ms E-out; out 100–120 ms | `opacity` + `scale(.96 → 1)`; `transform-origin` at the trigger side | instant | Low | PROPOSED |
| E-TIP-1 | `.q-fx-tooltip` (`.is-shown`, `.is-warm`) | Tooltip | Fades in; the next tooltip shows without delay | first delay 300–500 ms; fade 150 ms | `opacity` | instant | Low | M-22 |
| E-TST-1 | `.q-fx-toast` | Toast | Slides in from the edge; timer pauses on hover / focus | in 280 ms E-out; out 180 ms | `transform` + `opacity` | instant | Low | starter rule |
| E-CH-1 | `.q-fx-chart-line` | Line chart | Draws in once | 420 ms E-out | `clip-path: inset()` | none | Mid | starter `q-chart-reveal` |
| E-CH-2 | `.q-fx-bar` (each bar) | Bar chart | Bars grow from the base, staggered | 420 ms E-out; step 30–40 ms, ≤ 6 bars | `scaleY`, `transform-origin: bottom` | none | Low | M-07 |
| E-CH-3 | `.q-fx-live-bar` | Live bars | Height updates smoothly | 900 ms E-out | transition `transform` (`scaleY`) | jump | Low | M-07 |
| E-CH-4 | `.q-fx-gauge` | Gauge / progress ring | Stroke colour / length changes | 400 ms | `stroke`, `stroke-dashoffset` | jump | Mid | M-16 |
| E-LIVE-1 | `.q-fx-live-ping` (`.is-paused`) | Live dot | Ring spreads out | 1.6–1.8 s ease-out loop | pseudo-element `scale(1 → 3.2)`, `opacity(.6 → 0)` | no ring; dot + "Live" text stay | Low; stop when hidden | M-14, M-20 |
| E-SK-1 | `.q-fx-skeleton` | Skeleton | Light band drifts | 1.2–1.6 s linear loop | gradient pseudo-element, `translateX` | static fill | Low | PROPOSED |
| E-STAMP-1 | `.q-fx-stamp` | Status stamp (e.g. "Paid") | Drops in once | 500 ms `cubic-bezier(.3,1.6,.5,1)` | `scale(2.2 → 1)` + opacity | instant | Low | M-08; rare meaningful events only |
| E-HDR-1 | `.q-fx-header-scrolled` (`.is-scrolled`) | Sticky topbar | Border / shadow appears once scrolled | 180 ms | sentinel + IntersectionObserver toggles a class; or `animation-timeline: scroll()` where supported | no effect | Low | PROPOSED |

Not in the catalog (they break starter rules): shaking an invalid field, KPI count-up by default, staggering a whole table, 3D card tilt, parallax, scroll reveal per card.

## 3. Page and theme transitions

| ID | Class | Effect | Timing | How | Support (as reported, not re-verified) | RM |
|---|---|---|---|---|---|---|
| E-PG-1 | `.q-fx-page-fade` + `::view-transition-*` rules | SPA view cross-fade | 200–250 ms | `document.startViewTransition()`; without it, switch at once | same-document view transitions: Chrome 111, Safari 18, Firefox 144 | none |
| E-PG-2 | — (`@view-transition` rule) | Multi-page cross-fade | 200–250 ms | `@view-transition { navigation: auto }` | Chrome 126, Safari 18.2; Firefox not yet → enhancement only | none |
| E-PG-3 | `.q-fx-shared` with `--q-vt-name` | One shared element moves between views | 280–350 ms E-out | `view-transition-name` on 1–2 elements, never in bulk | as E-PG-1 | none |
| E-TH-1 | — | Instant theme switch (default) | 0 ms | starter behaviour | all | — |
| E-TH-2 | `examples/theme-reveal.js` | Circular theme reveal | 450 ms E-inout (M-06) or 380 ms `cubic-bezier(.4,0,.2,1)` (M-15) | existing optional script | as E-PG-1 | falls back to E-TH-1 |

## 4. Using an effect

1. Pick the effect by purpose (feedback, orientation, state change), not by looks. One expressive effect per view at most (sheen, spotlight, stamp, ping).
2. Check the budget in [performance](performance.md) § 3 and the glass tier in [glass](glass.md).
3. Glass tiers use `.q-glass--solid|frosted|clear`; the controlled backdrop behind `clear` glass is `.q-wall`.
4. Keep the RM column: final content visible, no loop, no delay.
5. Pass the effects gate in [quality gates](quality-gates.md).

## 5. Landing effects (page type `landing` only)

All PROPOSED: no landing measurements exist in the Research package. Allowed only where [landing](landing.md) § 6 (LC1–LC8) relaxes the app rules. Budget: [performance](performance.md) § 5.

Three conditions for every scroll effect:
1. Without JS, in print and under reduced motion all content is fully visible. The hidden start state is never in the base CSS; it applies only inside `@supports (animation-timeline: view())` or after JS has added `html.q-js-reveal`.
2. The first screen and the LCP element never take part in a reveal.
3. Each element reveals once; scrolling back up does not replay it.

| ID | Class | Effect | Timing | How (CSS) | RM | Cost | Basis / support (as reported) |
|---|---|---|---|---|---|---|---|
| L-FX-1 | `.q-fx-reveal` (group `.q-fx-reveal-group`; JS fallback `html.q-js-reveal` + `.is-in`) | Fade + rise 16–24 px when entering the viewport, once | 400–600 ms E-out; step 60–80 ms, ≤ 4 per group | `animation-timeline: view()` inside `@supports`; otherwise IntersectionObserver adds `.is-in` | visible from the start | Low | scroll-driven animations reported Baseline 10/2026 (Chrome 115, Safari 26, Firefox 159); Samsung Internet later → fallback always |
| L-FX-2 | `.q-fx-read-progress` | Reading progress bar | follows scroll | `animation-timeline: scroll(root)` + `scaleX` | hidden | Low | as L-FX-1 |
| L-FX-3 | `.q-fx-parallax` | Gentle background parallax | follows scroll; shift ≤ 40–80 px | `transform` on 1–2 decorative layers via scroll-driven animation; no `scroll` listener | off | Low without JS | WCAG 2.3.3 (AAA): parallax is non-essential motion that must be possible to switch off |
| L-FX-4 | `.q-glass--frosted` nav + one `.q-glass--clear` panel over `.q-wall` | Hero glass | static | heading never on glass | — | Mid; 2 blurred surfaces (mobile: 1, frosted) | [glass](glass.md); M-01 … M-05 |
| L-FX-5 | `.q-fx-aurora` | Slow drifting gradient backdrop | 20–40 s loop | pre-blurred colour shapes, animate `transform` only; never `filter: blur` or `background-position` on large areas; stops off-screen | still | Low–Mid | static wall + orbs on Cirrel (M-05) |
| L-FX-6 | `.q-fx-cta` (+ `.q-fx-cta-arrow`) | CTA hover | 180–300 ms E-out | fill change + arrow `translateX` 2–4 px; optional sheen (E-BTN-4) or glow pseudo-element + `opacity` | colour only | Low | arrow transform 300 ms on Fernly (M-11) |
| L-FX-7 | `.q-fx-magnetic` | CTA follows the pointer slightly | follows pointer | at most 1 button per page; only `(hover: hover) and (pointer: fine)` | off | Mid | `magnetic` class on Cirrel (behaviour INFERRED); [performance](performance.md) pointer rule |
| L-FX-8 | `.q-fx-marquee` (+ `.is-paused`, pause button) | Logo strip scrolls sideways | 30–40 s linear loop | `transform: translateX`; duplicate set `aria-hidden`; pauses on hover / focus | static wrapping grid | Low | L-PROOF-3, WCAG 2.2.2 |
| L-FX-9 | `.q-fx-pin` | One "story" section pinned while scrolling | follows scroll | `position: sticky` + scroll-driven; ≤ 1 per page; plain stacked blocks on mobile | stacked | Mid | PROPOSED; never hijack scrolling (no speed change, no page-wide snap) |
| L-FX-10 | `.q-fx-count` | Figure counts up | ≤ 1.2 s E-out, once | real value in the DOM for screen readers; no per-tick announcements | final value | Low | off by default (LC4) |
| L-FX-11 | `.q-fx-card-lift` + `.q-fx-spotlight` | Feature / bento card hover | 180 ms E-out | as E-CARD-1 + E-CARD-2 | no lift | Low–Mid | M-17 |
| L-FX-12 | `.q-fx-quotes` | Quote carousel | user-driven | horizontal CSS scroll-snap, previous / next buttons; never autoplays | — | Low | L-HERO-4 |
| L-FX-13 | `@view-transition { navigation: auto }` (as E-PG-2) | Cross-fade between marketing pages | 200–250 ms | CSS only | none | Low | Chrome 126, Safari 18.2; Firefox not yet → enhancement |
| L-FX-14 | `.q-fx-hero-zoom` | Hero image settles from a slight zoom on load | 600–800 ms E-out | `transform: scale(1.04 → 1)` only; never from `opacity: 0` | none | Low | LCP-safe ([landing](landing.md) § 4) |

Not in the catalog: scroll hijacking; hero heading revealed word by word from hidden (the heading is often the LCP element); autoplay background video on mobile; custom cursors; 3D tilt following the mouse on whole cards.
