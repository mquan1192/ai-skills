# Navigation bar and hero (landing)

PROPOSED, new in 1.2.0, page type `landing` only ([landing](../references/landing.md)). No landing measurements exist; topbar height and glass values come from the dashboard demos (OBSERVED).

Purpose: say what the product does and offer the one conversion action on the first screen. Anatomy: navigation bar, heading, lead, primary CTA, optional quiet secondary CTA, product visual, the top edge of the next section.

## Navigation bar

| ID | Rule | Source |
|---|---|---|
| L-NAV-1 | Sticky, 64–72 px high on desktop / 56–64 px on mobile; 5–7 links + 1 CTA; transparent over the hero, `frosted` after scrolling (E-HDR-1, `.q-fx-header-scrolled`) | topbar 63–72 px and glass M-13 / M-18 / M-21 (OBSERVED on dashboards) |
| L-NAV-2 | Mobile menu is a full-screen `dialog`; anchor links use `scroll-padding-top` equal to the bar height; skip link present | starter rules |

## Hero

| ID | Rule | Source |
|---|---|---|
| L-HERO-1 | One heading (about 6–12 words), one lead of 1–2 lines, one primary CTA, at most one quiet secondary CTA | one emphasised action: Apple HIG, Material [K] |
| L-HERO-2 | Heading + CTA fit entirely in the first screen at every landing viewport, without scrolling | NN/g [S] |
| L-HERO-3 | Hero height ≤ about 85–90 % of the viewport so the next section's edge shows (`min(90svh, 56rem)`) | NN/g "illusion of completeness" [K] |
| L-HERO-4 | No auto-rotating carousel; pick one message and move the rest below | NN/g [S, secondary] |
| L-HERO-5 | The visual shows the real product (UI screenshot, demo), not generic decoration; no text baked into images | INFERRED from "no fabricated data"; Samsung forced dark mode |

Type: `--q-size-hero` heading (max 3 lines desktop, 4 at 360), `--q-size-lead` lead, CTA at `--q-cta-height`. Heights: use `svh` for the hero, never bare `100vh`; add a `@media (max-height: 800px)` step that reduces hero padding, drops the heading one step and moves the visual beside the text ([screens and devices](../references/screens-devices.md) § 8).

LCP: identify the LCP element first; follow L-LCP-1 … 10 in [landing](../references/landing.md) § 4 — `<img>` with `fetchpriority="high"`, never lazy, never starting at `opacity: 0`, poster-only video on mobile and reduced motion.

Glass (L-FX-4): `.q-glass--frosted` navigation + exactly one `.q-glass--clear` product panel over a `.q-wall` backdrop; the heading sits on the backdrop, never on glass. Mobile: one blurred surface, `frosted` only. Check heading contrast with [contrast gate](../references/contrast-gate.md) in composite mode at the brightest and darkest points of the backdrop.

States: no-JS (everything visible), reduced motion (no zoom, no drift, poster only), forced colors (solid surfaces), Samsung Internet dark mode on a real device, landscape phone (lower bar, hero not forced to full height, no sticky bottom CTA).

Effects: L-FX-4 hero glass, L-FX-5 `.q-fx-aurora` drifting backdrop, L-FX-14 `.q-fx-hero-zoom`, L-FX-6 `.q-fx-cta`, L-FX-7 `.q-fx-magnetic` (one button at most), E-HDR-1 — see [effects landing](../references/effects-landing.md) and [effects components](../references/effects-components.md). Optional.

Implementation: `examples/landing.html` + `examples/landing.css` (no video in the sample).
