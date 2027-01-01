# Effects: components

Section 2 of the [effects catalog](effects-catalog.md): effects per component. Short names (E-out, E-inout, E-over, RM, Cost) are defined there. **F** = 120 ms, **C** = 180 ms, **D** = 280 ms, **L** = 420 ms: the shared scale, set by tokens in `tokens/effects.css`. The Basis column names the measurement; where our time differs, the measured value stays in the catalog § 1.

## 2. Component effects

| ID | Class | Component | Effect and purpose | Timing | How (CSS) | RM | Cost | Basis |
|---|---|---|---|---|---|---|---|---|
| E-BTN-1 | `.q-fx-btn-hover` | Button | Hover changes fill: "this is clickable" | F | transition `background-color`, `border-color`, `color`; inside `@media (hover: hover)` | keep (no movement) | Mid, small | M-23 |
| E-BTN-2 | `.q-fx-btn-press` | Button | Press sinks slightly | at once | `translateY(1px)`; alternative `scale(.98)` | drop transform | Low | starter rule; PROPOSED |
| E-BTN-3 | `.q-fx-btn-busy` | Button | Pending: spinner replaces icon, width stays | spinner 1 s loop | `aria-busy`; rotate with `transform` | static spinner + text | Low | starter rule |
| E-BTN-4 | `.q-fx-btn-sheen` | Primary button | One light sweep on hover | L E-out, once | gradient pseudo-element, `translateX`; parent `overflow: hidden` | none | Low | PROPOSED |
| E-INP-1 | `.q-fx-input-focus` | Input | Focus ring appears smoothly | F | `outline-offset` / `box-shadow` on the ring only; two layers (surface gap + accent) | instant | Mid, small | M-12 |
| E-INP-2 | `.q-fx-field-error` (+ `.is-open`) | Input | Error message opens; never shakes | C E-out | `grid-template-rows: 0fr → 1fr` + opacity | instant | Mid (local layout) | starter rule "no shake" |
| E-SW-1 | `.q-fx-switch` | Switch | Knob slides with slight overshoot | knob D E-over; track C | `transform: translateX` on knob; 44 px touch area on coarse pointers | jump | Low | M-19; the only E-over use besides E-STAMP-1 |
| E-CARD-1 | `.q-fx-card-lift` | Actionable card | Hover lifts ≤ 2 px, stronger shadow | C E-out | `translateY(-2px)`; stronger shadow pre-drawn on a pseudo-element, animate only its `opacity` | no lift, keep border change | Low | starter rule; shadow shape M-03 |
| E-CARD-3 | `.q-fx-card-edge` | Glass card | Light top edge | static | `inset 0 1px 0` light + `inset 0 0 0 1px` | — | Low | M-03, M-04 |
| E-ROW-1 | `.q-fx-row-hover` | Table row | Hover tints the row | F | `background-color`; no transform | keep | Mid, per row | M-22 |
| E-ROW-2 | `.q-fx-row-actions` | Table row | Row actions show on hover and `:focus-within`; always visible on touch | F | `opacity` | instant | Low | PROPOSED; "hover is never the only path" |
| E-ROW-3 | `.q-fx-row-new` | New row | Background flashes once, then settles | 1.8 s ease-out, once: the named exception in R-MO2, it must be noticed | keyframe `background-color` | none; keep a "New" label | Mid | M-20 |
| E-SB-1 | `.q-fx-sidebar-rail` | Sidebar | Collapse to rail | D E-out (source UNKNOWN) | one grid column changes width; labels fade C | jump | High (layout), one element only | M-09 |
| E-SB-2 | `.q-fx-drawer` | Mobile sidebar | Drawer slides in over a scrim | panel D E-out; scrim D | `transform: translateX`; native `dialog` | instant | Low | M-11 |
| E-SB-3 | `.q-fx-nav-pill` | Current nav item | Indicator slides between items | D E-out | one indicator element, `transform: translateY` | jump | Low | PROPOSED, optional |
| E-TAB-1 | `.q-fx-tab-indicator` | Tabs / segmented | Indicator slides | C E-out | `transform: translateX` + `scaleX` | jump | Low | optional; not required by the starter |
| E-MOD-1 | `dialog.q-fx-modal` | Modal | Rises in | D E-out from `opacity 0, translateY(14px) scale(.98)` | keyframe or `@starting-style` | instant | Low | M-10 |
| E-MOD-2 | `dialog.q-fx-modal` (same class) | Modal | Fades out on close without a JS state machine | C ease-in | `@starting-style` + `transition-behavior: allow-discrete` on `display` and `overlay`; without support it closes at once | instant | Low | PROPOSED (browser support: [motion system](motion-system.md)) |
| E-MOD-3 | `dialog.q-fx-modal::backdrop` | Modal backdrop | Fades in; optional 4–8 px blur | D | `::backdrop` transition `background-color`; blur desktop only, off by default | instant | Low; High with blur | M-11 |
| E-POP-1 | `.q-fx-popover` | Dropdown / popover | Opens from its trigger | in C E-out; out F | `opacity` + `scale(.96 → 1)`; `transform-origin` at the trigger side | instant | Low | PROPOSED |
| E-TIP-1 | `.q-fx-tooltip` (`.is-shown`, `.is-warm`) | Tooltip | Fades in; the next tooltip shows without delay | first delay 400 ms; fade F | `opacity` | instant | Low | M-22 |
| E-TST-1 | `.q-fx-toast` | Toast | Slides in from the edge; timer pauses on hover / focus | in D E-out; out C | `transform` + `opacity` | instant | Low | starter rule |
| E-CH-1 | `.q-fx-chart-line` | Line chart | Draws in once | L E-out | `clip-path: inset()` | none | Mid | starter `q-chart-reveal` |
| E-CH-2 | `.q-fx-bar` (each bar) | Bar chart | Bars grow from the base, staggered | L E-out; step 40 ms, ≤ 6 bars | `scaleY`, `transform-origin: bottom` | none | Low | M-07 |
| E-CH-3 | `.q-fx-live-bar` | Live bars | Height updates smoothly | L E-out | transition `transform` (`scaleY`) | jump | Low | M-07 |
| E-CH-4 | `.q-fx-gauge` | Gauge / progress ring | Stroke colour / length changes | L | `stroke`, `stroke-dashoffset` | jump | Mid | M-16 |
| E-LIVE-1 | `.q-fx-live-ping` (`.is-paused`) | Live dot | Ring spreads out | 1.7 s ease-out loop | pseudo-element `scale(1 → 3.2)`, `opacity(.6 → 0)` | no ring; dot + "Live" text stay | Low; stop when hidden | M-14, M-20 |
| E-SK-1 | `.q-fx-skeleton` | Skeleton | Light band drifts | 1.4 s linear loop | gradient pseudo-element, `translateX` | static fill | Low | PROPOSED |
| E-STAMP-1 | `.q-fx-stamp` | Status stamp (e.g. "Paid") | Drops in once | L `cubic-bezier(.3,1.6,.5,1)` | `scale(2.2 → 1)` + opacity | instant | Low | M-08; rare meaningful events only |
| E-HDR-1 | `.q-fx-header-scrolled` (`.is-scrolled`) | Sticky topbar | Border / shadow appears once scrolled | C | sentinel + IntersectionObserver toggles a class; or `animation-timeline: scroll()` where supported | no effect | Low | PROPOSED |

Not in the catalog (they break starter rules): light that follows the pointer over a card or a glass edge (E-CARD-2, removed in 4.1.0; the ID is not reused), shaking an invalid field, KPI count-up by default, staggering a whole table, 3D card tilt, parallax, scroll reveal per card.
