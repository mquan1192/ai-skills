# Effects: landing pages

Section 5 of the [effects catalog](effects-catalog.md). Short names (E-out, RM, Cost) are defined there; **C** = 180 ms, **D** = 280 ms, **L** = 420 ms (shared scale).

## 5. Landing effects (page type `landing` only)

All PROPOSED: no landing measurements exist. Allowed only where [landing](landing.md) § 6 (LC1–LC8) relaxes the app rules. Budget: [performance](performance.md) § 5.

Three conditions for every scroll effect:
1. Without JS, in print and under reduced motion all content is fully visible. The hidden start state is never in the base CSS; it applies only inside `@supports (animation-timeline: view())` or after JS has added `html.q-js-reveal`.
2. The first screen and the LCP element never take part in a reveal.
3. Each element reveals once; scrolling back up does not replay it.

| ID | Class | Effect | Timing | How (CSS) | RM | Cost | Basis / support (browser data checked 2026-12-22) |
|---|---|---|---|---|---|---|---|
| L-FX-1 | `.q-fx-reveal` (group `.q-fx-reveal-group`; JS fallback `html.q-js-reveal` + `.is-in`) | Fade + rise 16–24 px when entering the viewport, once | L E-out; step 40 ms, ≤ 4 per group | `animation-timeline: view()` inside `@supports`; otherwise IntersectionObserver adds `.is-in` | visible from the start | Low | scroll-driven animations: Chrome 115, Safari 26, Firefox 159 (Baseline newly available, 2026-10-27) → fallback always |
| L-FX-2 | `.q-fx-read-progress` | Reading progress bar | follows scroll | `animation-timeline: scroll(root)` + `scaleX` | hidden | Low | as L-FX-1 |
| L-FX-3 | `.q-fx-parallax` | Gentle background parallax | follows scroll; shift ≤ 40–80 px | `transform` on 1–2 decorative layers via scroll-driven animation; no `scroll` listener | off | Low without JS | WCAG 2.3.3 (AAA): parallax is non-essential motion that must be possible to switch off |
| L-FX-4 | `.q-glass--frosted` nav + one `.q-glass--clear` panel over `.q-wall` | Hero glass | static | heading never on glass | — | Mid; 2 blurred surfaces (mobile: 1, frosted) | [glass](glass.md); M-01 … M-05 |
| L-FX-5 | `.q-fx-aurora` | Slow drifting gradient backdrop | 32 s loop | pre-blurred colour shapes, animate `transform` only; never `filter: blur` or `background-position` on large areas; stops off-screen | still | Low–Mid | static wall + orbs on Cirrel (M-05) |
| L-FX-6 | `.q-fx-cta` (+ `.q-fx-cta-arrow`) | CTA hover | C E-out | fill change + arrow `translateX` 2–4 px; optional sheen (E-BTN-4) or glow pseudo-element + `opacity` | colour only | Low | arrow transform 300 ms on Fernly (M-11) |
| L-FX-7 | `.q-fx-magnetic` | CTA follows the pointer slightly | follows pointer, D | at most 1 button per page; only `(hover: hover) and (pointer: fine)` | off | Mid | `magnetic` class on Cirrel (behaviour INFERRED); [performance](performance.md) pointer rule |
| L-FX-8 | `.q-fx-marquee` (+ `.is-paused`, pause button) | Logo strip scrolls sideways | 36 s linear loop | `transform: translateX`; duplicate set `aria-hidden`; pauses on hover / focus | static wrapping grid | Low | L-PROOF-3, WCAG 2.2.2 |
| L-FX-9 | `.q-fx-pin` | One "story" section pinned while scrolling | follows scroll | `position: sticky` + scroll-driven; ≤ 1 per page; plain stacked blocks on mobile | stacked | Mid | PROPOSED; never hijack scrolling (no speed change, no page-wide snap) |
| L-FX-10 | `.q-fx-count` | Figure counts up | L E-out, once | real value in the DOM for screen readers; no per-tick announcements | final value | Low | off by default (LC4) |
| L-FX-11 | `.q-fx-card-lift` | Feature / bento card hover | C E-out | as E-CARD-1 | no lift | Low | as E-CARD-1 |
| L-FX-12 | `.q-fx-quotes` | Quote carousel | user-driven | horizontal CSS scroll-snap, previous / next buttons; never autoplays | — | Low | L-HERO-4 |
| L-FX-13 | `@view-transition { navigation: auto }` (as E-PG-2) | Cross-fade between marketing pages | D | CSS only | none | Low | Chrome 126, Safari 18.2, Firefox 162 (Baseline newly available, 2026-12-08); still an enhancement |
| L-FX-14 | `.q-fx-hero-zoom` | Hero image settles from a slight zoom on load | L E-out | `transform: scale(1.04 → 1)` only; never from `opacity: 0` | none | Low | LCP-safe ([landing](landing.md) § 4) |

Not in the catalog: scroll hijacking; hero heading revealed word by word from hidden (the heading is often the LCP element); autoplay background video on mobile; custom cursors; light that follows the pointer; 3D tilt following the mouse on whole cards.
