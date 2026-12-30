# Effects catalog

Optional effects layer, new in 1.2.0. Every effect is opt-in: load `tokens/effects.css` after `tokens/design-tokens.css`, then use only the `.q-fx-*` classes of `examples/effects.css` that the target needs. The approved target design wins over every value here ([design contract](project-design-contract.md)). Glass tiers: [glass](glass.md). Budget: [performance](performance.md). Motion rules: [motion system](motion-system.md).

Labels: **OBSERVED** = value measured on the five reference demos (the study material is not published, see [source findings](source-findings.md)); **PROPOSED** = our recommendation; **UNKNOWN** = not measured. Hover, focus and pressed values of the reference demos were not captured, so every hover / focus / pressed value below is PROPOSED (see `LIMITATIONS.md`).

Short names: **E-out** = `--q-ease-out-quint` (`cubic-bezier(.22,1,.36,1)`, OBSERVED on Cirrel, Fernly, Prism); **E-inout** = `--q-ease-in-out` (`cubic-bezier(.65,0,.35,1)`, OBSERVED on Cirrel); **E-over** = `--q-ease-overshoot` (`cubic-bezier(.34,1.56,.64,1)`, OBSERVED on Ledge, allowed only for E-SW-1). Every state change uses a step of the starter scale 120 / 180 / 280 / 420 ms (PROPOSED) through tokens; loops, clocks and the one highlight of R-MO2 have tokens of their own in `tokens/effects.css`. **RM** = behaviour under `prefers-reduced-motion: reduce`. **Cost**: Low = compositor only; Mid = small repaint; High = layout or large blur.

This file holds the measured values (§ 1), page and theme transitions (§ 3) and how to use an effect (§ 4). Component effects (§ 2) are in [effects components](effects-components.md); landing effects (§ 5) are in [effects landing](effects-landing.md). Action and form effects (§ 6) are in [effects actions](effects-actions.md); status and assistant effects (§ 7) are in [effects status](effects-status.md). See them: `examples/effects-demo.html` (§ 2–3), `examples/micro-demo.html` (§ 6–7).

## 1. Measured effects of the reference demos

The last column is the time we chose; it follows R-MO2, not the measurement.

| ID | Source | Effect | Value (OBSERVED) | Our time |
|---|---|---|---|---|
| M-01 | Cirrel | Strong glass, dark (sidebar, tiles, buttons) | `blur(30px) saturate(1.5) brightness(.5)`; bg alpha .50–.56 | — |
| M-02 | Cirrel | Strong glass, light | `blur(30px) saturate(2)`; button bg alpha .44 | — |
| M-03 / M-04 | Cirrel | Glass edge light + wide negative-spread shadow | inset 1px ring + inset top highlight + 1–2px contact shadow + wide shadow with negative spread | — |
| M-05 | Cirrel | Controlled backdrop behind glass | 140° linear wall gradient + radial "orbs" + grain image (not reused) | — |
| M-06 | Cirrel | Circular theme reveal | WAAPI `clip-path` 450 ms E-inout + view-transition group 250 ms | caller sets it (E-TH-2); group 280 ms |
| M-07 | Cirrel | Live bars + breathing dot | `scaleY` 900 ms E-out; opacity .1→.45, 2 s loop | 420 ms (E-CH-3) |
| M-08 | Cirrel | Stamp drops in | 500 ms `cubic-bezier(.3,1.6,.5,1)`, `rotate(-12deg) scale(2.2)` → `scale(1)`, opacity 0 → .82 (declaration only; trigger not exercised) | 420 ms (E-STAMP-1) |
| M-09 | Cirrel | Sidebar collapse | 256 → 84 px; duration UNKNOWN | 280 ms (E-SB-1) |
| M-10 | Fernly | Dialog entrance | 350 ms E-out from `opacity 0, translateY(14px) scale(.98)` | 280 ms (E-MOD-1) |
| M-11 | Fernly | Drawer, scrim, arrow | panel transform 450 ms E-out; scrim opacity 300 ms; arrow transform 300 ms | 280 ms all (E-SB-2, E-MOD-3) |
| M-12 | Fernly | Two-layer focus ring | gap ring 3 px in surface colour + 5 px accent ring | — |
| M-13 | Prism | Light header glass | `blur(10px)`; bg alpha .70 | — |
| M-14 | Prism | Ping dot | scale 1 → 3.2, opacity .85 → 0, 1.6–1.8 s `cubic-bezier(.2,.6,.3,1)` loop | 1.7 s loop (E-LIVE-1) |
| M-15 | Prism | Theme switch | WAAPI 380 ms `cubic-bezier(.4,0,.2,1)` + view-transition group 250 ms | instant (E-TH-1) |
| M-16 | Prism | Card / legend fade; gauge stroke | opacity 250 ms; `stroke` 400 ms | stroke 420 ms (E-CH-4) |
| M-17 | Prism | Card glow element | 360×360 round element; behaviour not recorded (INFERRED light under the pointer); a finding only, not used | — |
| M-18 | Ledge | Topbar glass | `blur(16px) saturate(1.3)`; bg alpha .82 | — |
| M-19 | Ledge | Switch with slight overshoot | knob transform 350 ms E-over; track 250 ms | knob 280, track 180 ms (E-SW-1) |
| M-20 | Ledge | New-row flash; beacon | `newrow` 2.4 s ease-out (colour not recorded); beacon scale 1 → 3.2, opacity .6 → 0, 1.8 s loop | flash 1.8 s, named exception (E-ROW-3) |
| M-21 | Coffer | Topbar + tabbar glass | `blur(14px) saturate(1.3)`; bg alpha .86 | — |
| M-22 | Coffer, Ledge | Row hover; tooltip | row `background-color` 150 ms; tooltip opacity 150 ms | 120 ms (E-ROW-1, E-TIP-1) |
| M-23 | Fernly, Ledge, Coffer | Control colour / background / border | mostly 200 ms | 120–180 ms |

What the numbers say: three demos share E-out; four of five keep glass on the top bar / tab bar only (alpha .70–.86, blur 10–16 px); only Cirrel uses strong glass, and only over a backdrop designed for it. Shadows follow one shape: a 1–2 px contact layer plus a wide layer with negative spread; in dark themes two demos drop card shadows for a 1 px border.

## 3. Page and theme transitions

| ID | Class | Effect | Timing | How | Support (checked against MDN browser-compat-data, 2026-12-22) | RM |
|---|---|---|---|---|---|---|
| E-PG-1 | `.q-fx-page-fade` + `::view-transition-*` rules | SPA view cross-fade | 280 ms | `document.startViewTransition()`; without it, switch at once | same-document view transitions: Chrome 111, Safari 18, Firefox 144 | none |
| E-PG-2 | — (`@view-transition` rule) | Multi-page cross-fade | 280 ms | `@view-transition { navigation: auto }` | Chrome 126, Safari 18.2, Firefox 162 (Baseline newly available, 2026-12-08); still an enhancement | none |
| E-PG-3 | `.q-fx-shared` with `--q-vt-name` | One shared element moves between views | 280 ms E-out | `view-transition-name` on 1–2 elements, never in bulk | as E-PG-1 | none |
| E-TH-1 | — | Instant theme switch (default) | 0 ms | starter behaviour | all | — |
| E-TH-2 | `examples/theme-reveal.js` | Circular theme reveal | 450 ms E-inout (M-06) or 380 ms `cubic-bezier(.4,0,.2,1)` (M-15) | existing optional script | as E-PG-1 | falls back to E-TH-1 |

## 4. Using an effect

1. Pick the effect by purpose (feedback, orientation, state change), not by looks. One expressive effect per view at most (sheen, stamp, ping).
2. Check the budget in [performance](performance.md) § 3 and the glass tier in [glass](glass.md).
3. Glass tiers use `.q-glass--solid|frosted|clear`; the controlled backdrop behind `clear` glass is `.q-wall`.
4. Keep the RM column: final content visible, no loop, no delay.
5. Pass the effects gate in [quality gates](quality-gates.md).
