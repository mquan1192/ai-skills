# Performance budget

Section 1 gives public field targets; sections 2–4 are PROPOSED starting budgets that a real trace must confirm before they count as met. No fabricated FPS, Web Vitals, CPU or bundle-size gains: record the measurement, tool and environment, or say the value is unmeasured.

## 1. Field targets (75th percentile of real users)

| Metric | Good | Poor | Effect-related rule |
|---|---|---|---|
| LCP | ≤ 2.5 s | > 4.0 s | Never fade the LCP element in from opacity 0; never blur over the LCP image |
| INP | ≤ 200 ms | > 500 ms | Visible feedback in the next frame; heavy work afterwards |
| CLS | ≤ 0.1 | > 0.25 | Hover and expansion never push surrounding content; reserve space for charts, images, fonts |

Source: web.dev Core Web Vitals thresholds (INP and CLS confirmed via search summaries on 2026-11-11; LCP from prior knowledge).

## 2. What may be animated

| Group | Properties | Rule |
|---|---|---|
| Always | `transform`, `opacity` | default for all movement |
| Small areas | `background-color`, `border-color`, `color`, `outline-offset`, `stroke`, `clip-path` | controls or one chart region only |
| Conditional | `grid-template-columns` / `rows`, `width` | one structural element at a time (sidebar, error region); confirm with a trace |
| No | `box-shadow`, `filter: blur()`, `backdrop-filter`, `height: auto`, `top` / `left`, `margin`, `border-radius` on large areas | use a pseudo-element + `opacity`, or `transform` |
| Never | `transition: all` | list the properties |

Transform / opacity are a good start, not a guarantee of compositor-only work. Check a trace when something looks janky.

### Off-screen rendering: `content-visibility`
Put `content-visibility: auto` on long, below-the-fold sections or repeated blocks (long feeds, report sections, big card lists) and pair it with `contain-intrinsic-size: auto <expected height>` so the scrollbar and layout do not jump (CLS). Never use it on the LCP block, on sticky or anchored targets, or on content that in-page search or screen-reader navigation must reach before it scrolls into view. Browsers without support render the content normally: the cost is speed only, so no polyfill is needed. Confirm the gain in a trace, do not assume it.

## 3. Glass, blur and layer limits (PROPOSED)

| Item | Desktop (mouse, ≥ 1024) | Mobile / touch |
|---|---|---|
| Surfaces with `backdrop-filter` visible at once | ≤ 3 | ≤ 2 (usually topbar + one floating layer) |
| Blur radius | ≤ 30 px for `clear`, 16 px for `frosted` | ≤ 16 px; default 12 px |
| Total blurred area | ≤ about 40 % of the viewport | ≤ about 25 %; never blur a long scrolling region |
| Default glass tier | as designed | one tier down (`clear` → `frosted`) |
| Infinite loops (ping, shimmer) | ≤ 3 elements; stop when off-screen or the tab is hidden | ≤ 2 |
| `will-change` | add just before an animation, remove after; never in shared CSS | same |
| Stagger | ≤ 6 elements, total ≤ 200 ms | same |

Basis: Cirrel uses 30 px on desktop, the other four demos 10–16 px (OBSERVED). Public articles suggest 8–16 px and small blurred areas but give no official measurement, so these limits are INFERRED starting points.

Other guardrails (kept from 1.1.0): avoid blur on every cell or on ancestors of fixed controls; always supply an opaque fallback; keep decorative backgrounds static under reduced motion. Use ResizeObserver for chart sizing and disconnect it on cleanup; batch DOM reads before writes. No document-wide `pointermove` state updates: a pointer effect (spotlight, magnetic button) binds to one region or one control and is disabled for coarse pointers and reduced motion. Reserve card / chart / skeleton dimensions; images carry width / height or `aspect-ratio`; font fallbacks limit metric shift.

## 4. How to check before acceptance

1. Chrome DevTools → Performance with CPU throttling 4× (mid-range) and 6× (low-end); record real actions: open a modal, collapse the sidebar, scroll under a glass topbar.
2. PROPOSED pass criteria: no long task > 50 ms caused by an effect; no repeated layout during an animation; no visible dropped frames at 4×.
3. Rendering panel → Paint flashing: hovering one card must not repaint the whole grid.
4. At least one real mid-range Android and one real iPhone. Emulation does not replace them.
5. 120 Hz screens: durations in ms stay the same, but the frame budget drops from 16.7 ms to 8.3 ms.

A smooth headless recording does not prove low-end mobile performance. Static lint (`scripts/ui_lint.py`, when present) finds risky declarations; it does not measure performance.

## 5. Landing pages (page type `landing`, PROPOSED)

| Item | Desktop | Mobile |
|---|---|---|
| Reveal elements running at once | ≤ 6 | ≤ 4; `opacity` + rise ≤ 16 px only |
| Parallax layers | ≤ 2 | 0 |
| Pinned scroll sections | ≤ 1 | 0 (stacked) |
| Blurred surfaces in the hero | ≤ 2 (navigation + one panel) | 1, `frosted` |
| Infinite loops | ≤ 2 (drifting backdrop, logo strip); stop off-screen | ≤ 1 |
| JS required for effects | 0: CSS first, IntersectionObserver as fallback, never a `scroll` listener | same |
| Hero LCP image | ≤ about 400 KB | ≤ about 200 KB |
| Fonts | ≤ 4 `woff2` files, preload 1 | same |
| Targets | LCP ≤ 2.5 s, CLS ≤ 0.1, INP ≤ 200 ms (p75) | same |

Image weight limits are common practice without an official source (INFERRED). Preference order CSS > Web Animations API > JS library follows the Vercel Web Interface Guidelines (search summary). Mid-range Android and Galaxy A phones use the mobile column: no parallax, no pinned section, reveal by `opacity` only, `frosted` glass (INFERRED).

LCP-safe hero rules L-LCP-1 … 10 (real `<img>`, `fetchpriority="high"`, never lazy, never from `opacity: 0`, poster-only video on mobile, late start for glass / backdrops / third-party scripts): [landing](landing.md) § 4. Check: identify the LCP element in DevTools and confirm no effect touches it; record a scroll trace at 4× CPU throttling (no long task caused by an effect).
