# Glass: three tiers, layering, fallbacks

New in 1.2.0. Tokens in `tokens/effects.css`; classes `.q-glass--solid`, `.q-glass--frosted`, `.q-glass--clear` in `examples/effects.css`. All tier values are PROPOSED, chosen inside the ranges measured on the reference demos (OBSERVED, [effects catalog](effects-catalog.md) § 1). The target's approved design wins.

## 1. Tiers

| Tier | Use on | Background | Backdrop filter | Edge and shadow | Tokens | Basis |
|---|---|---|---|---|---|---|
| `solid` | Tables, long forms, dense data, every fallback | opaque (starter `--q-glass` .90 / .94 or `--q-surface`) | none | 1 px border + level-1 shadow | `--q-glass-solid-bg` | starter rule |
| `frosted` | Sticky topbar, tab bar, sidebar over a flat canvas, mobile bottom bar | alpha .80–.86 | `blur(14–16px) saturate(1.3)` | 1 px bottom border; no shadow needed | `--q-glass-frosted-bg`, `--q-glass-frosted-blur` (16px) | M-13, M-18, M-21 |
| `clear` | Sidebar, summary tile, modal, command palette, toast — only over a controlled backdrop | light .44–.60; dark .50–.56 | light `blur(24–30px) saturate(1.8–2)`; dark `blur(24–30px) saturate(1.5)`, optional `brightness(.5–.7)` | inset 1 px light ring + top highlight (`--q-glass-edge`) + wide negative-spread shadow (`--q-glass-shadow`) | `--q-glass-clear-bg`, `--q-glass-clear-blur` (30px desktop), `--q-glass-clear-filter` | M-01 … M-04 |

Default choice: `frosted` for navigation chrome, `clear` only for one floating surface or one tile per view, `solid` for everything that holds data. The 1.2.0 demo follows this (topbar / sidebar frosted; modal and one tile clear).

## 2. Layering rules

1. Order: controlled backdrop (static gradient + at most 2–3 soft "orbs" + grain ≤ 3 % opacity, `aria-hidden`) → glass surface → content. Never reuse a source demo's image or texture.
2. Glass belongs to navigation and controls, not to content. Data stays on solid surfaces.
3. No glass inside glass. A child that must stand out gets a semi-opaque solid fill, no second blur.
4. Never set `opacity` < 1 on a glass parent. Never animate the blur radius; fade a glass surface with its own `opacity` / `transform`.
5. `backdrop-filter` creates a stacking context and becomes the containing block for `position: fixed` children. Put the blur on a pseudo-element or a dedicated child so fixed descendants and nested surfaces keep working.
6. Optional: extend the blurred layer past the visible edge and cut it back with `mask-image`, so content near the edge also tints the glass.
7. Concentric corners: inner radius = outer radius − padding.

## 3. Fallbacks (all five required)

| Situation | Handling |
|---|---|
| No `backdrop-filter` support | Write the `solid` background first; put glass inside `@supports ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px)))` and declare both properties |
| `prefers-reduced-transparency: reduce` | Back to `solid` |
| `prefers-contrast: more` | Back to `solid`, stronger border |
| `forced-colors: active` | System colours, no blur, no shadow |
| Small screen / weak device | One tier down: `clear` → `frosted`, `frosted` → `solid` ([performance](performance.md) § 3) |

Browser support, checked against MDN browser-compat-data, 2026-12-22: `backdrop-filter` needs the `-webkit-` prefix in Safari before version 18; `prefers-reduced-transparency` works in Chrome and Edge from 118, is behind a flag in Firefox and missing in Safari, so offer a solid setting inside the app too.

Not part of this skill: "liquid" refraction that bends the page behind the edge (SVG displacement is Chromium only; WebGL is heavy). It lives in `/q-design:liquid-glass`, used only when the user asks for it.

## 4. Contrast check

Text on glass must pass [contrast gate](contrast-gate.md) in composite mode over the brightest and darkest points of the real backdrop, in both themes, for each tier used. Example composite entry for a clear tier (illustrative values, use the target's own):

```json
{"id":"glass-clear-text","surface":"surface","alpha":0.56,"backdrops":["#04070D","#1B2A44"],"foregrounds":["text","muted"],"minimum":4.5}
```

A PASS covers the modelled pairs only; blur and saturation change the real backdrop, so also look at the rendered page. If a tier fails, raise its alpha or move to the next opaque tier; do not lower the threshold.
