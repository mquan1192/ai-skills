# Marketing sections: features, proof, FAQ, CTA band, footer

PROPOSED, new in 1.2.0, page type `landing` only ([landing](../references/landing.md)). Section head, padding and background rhythm: L-SEC-1 … 3 in landing.md § 2.

## Features

| ID | Rule | Source |
|---|---|---|
| L-FEAT-1 | 3–5 key features; each: benefit heading + 1–2 lines + a visual. Alternating rows (text / visual swap sides) or a bento grid with cells of different sizes | UI-UX-Pro-Max, idea only [S] |
| L-FEAT-2 | Avoid a grid of 3 or 6 identical cards (icon + title + two lines) | Impeccable anti-pattern, idea only [S] |

Bento cells use container queries so they reflow inside their grid. Hover (L-FX-11 = `.q-fx-card-lift` + `.q-fx-spotlight`) only adds; the description is never hidden behind hover.

## Proof

| ID | Rule | Source |
|---|---|---|
| L-PROOF-1 | Logo row right under the hero: 5–7 logos, one colour, equal optical height. Quotes carry name, role, photo. Figures carry unit and source | INFERRED, common practice |
| L-PROOF-2 | Real data only: no fake reviews, fake counters or fake scarcity timers | [risk actions](../references/risk-actions.md) (LC8) |
| L-PROOF-3 | Any logo / quote strip that moves for more than 5 s can be paused | WCAG 2.2.2 (level A) [K] |

Logo marquee (L-FX-8 `.q-fx-marquee`, `.is-paused`): duplicate set `aria-hidden`, pauses on hover / focus, visible pause button, static wrapping grid under reduced motion. Quote carousel (L-FX-12 `.q-fx-quotes`): horizontal scroll-snap, previous / next buttons, never autoplays. Figures may count up once (L-FX-10 `.q-fx-count`, off by default; the real value is in the DOM).

## Primary CTA (all sections)

| ID | Rule | Source |
|---|---|---|
| L-CTA-1 | One primary action for the whole page with one label (verb + value). Repeat it after large sections and in the final band | UI-UX-Pro-Max, idea only [S] |
| L-CTA-2 | Primary button 48–56 px high (`--q-cta-height`); text ≥ 16 px; label contrast ≥ 4.5:1 and button fill ≥ 3:1 against the section background | WCAG 1.4.3, 1.4.11 [K] |
| L-CTA-3 | Mobile may add a sticky bottom CTA bar with `env(safe-area-inset-bottom)`, hidden while the hero CTA is in view and in landscape | PROPOSED |

CTA hover (L-FX-6 `.q-fx-cta` + `.q-fx-cta-arrow`): colour change + arrow moves 2–4 px; colour only under reduced motion.

## FAQ

L-FAQ-1: 5–8 questions; native `<details>` / `<summary>`; answers are in the HTML, not loaded later. Opening may use the E-INP-2 grid technique; instant under reduced motion.

## Footer

L-FOOT-1: grouped link columns, legal information, language, contact; 2 columns on mobile. No glass, no effects.

Effects: L-FX-1 `.q-fx-reveal` / `.q-fx-reveal-group` (once per element, never the first screen), L-FX-3 `.q-fx-parallax` (≤ 2 decorative layers, none on mobile), L-FX-8, L-FX-9 `.q-fx-pin` (≤ 1 per page, none on mobile), L-FX-10, L-FX-11, L-FX-12 — see [effects catalog](../references/effects-catalog.md) § 5. Optional.
