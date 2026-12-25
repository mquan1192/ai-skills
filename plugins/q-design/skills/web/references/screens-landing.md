# Screens: landing pages

Section 8 of [screens and devices](screens-devices.md): confidence labels (calc, reported, known, INFERRED) are defined there.

## 8. Landing pages

A landing hero depends on viewport **height**; low laptops are the hardest case. Usable heights below are estimates after browser chrome (INFERRED) and need measuring on real devices. All rules PROPOSED.

| Screen | CSS viewport | Usable height (est.) | Landing rule |
|---|---|---|---|
| 2K at 100 % | 2560 × 1440 | about 1300 | content ≤ 1680, backgrounds full width; bento in one row of 12 columns; hero `min(90svh, 56rem)` so it is not a 1300 px empty screen; heading cap 80 px (optional 96 via `html[data-q-hero-ultra]`); full-bleed images need a 2560-wide source |
| 1080p at 100 % | 1920 × 1080 | about 950 | reference desktop; content ≤ 1440; section heading beside its lead, FAQ heading beside the questions; hero about 800–860 px so the next section shows |
| FHD laptop at 125 % | 1536 × 864 | about 730 | heading + lead + CTA within about 600 px; `@media (max-height: 800px)`: less hero padding, heading one step smaller, visual beside the text instead of below |
| FHD laptop at 150 % | 1280 × 720 | about 590 | lowest desktop case: check L-HERO-2 here first |
| iPhone 17 / 17 Pro | 402 × 874 | about 700–760 | hero in `svh`, never `vh`; heading 36–40 px, ≤ 3–4 lines; full-width CTA 48–52 px inside the first screen; sticky bottom CTA with safe area; video → poster |
| iPhone 17 Pro Max | 440 × 956 | about 780–840 | as above; still one column, not a tablet |
| Galaxy S25 / S26 | 360 × 780 | about 620–680 | narrowest: heading ≤ 4 lines, 2–3 logos per row, pricing stacked; heading 36 px |
| Galaxy Ultra | 412 × 891 | about 730–790 | as iPhone |
| Phone landscape | about 874 × 402 | about 320–360 | lower navigation bar; hero not forced to full height; no sticky bottom CTA |

Height media queries: `@media (max-height: 800px)` for low laptops and `@media (max-height: 500px) and (orientation: landscape)` for phones on their side; both only reduce padding and type steps, never hide the CTA.

Platform notes:
- Samsung Internet forced dark mode ([screens and devices](screens-devices.md) § 6): gradients, text over images and glass in the hero can be recoloured badly. Ship a real dark theme, declare `color-scheme`, keep text as real text, test on a device.
- Galaxy A and mid-range Android: mobile column of [performance](performance.md) § 5 (INFERRED).
- Touch: nothing hidden behind hover (feature descriptions, prices); CTA and card hover only add.
- DPR 1 on 2K / 1080p: thin borders and light text over gradients read worse than on high-DPR screens; check the hero heading with the contrast gate in composite mode at the brightest and darkest backdrop points (INFERRED).

**Landing matrix (9):** the core 7 of [screens and devices](screens-devices.md) § 7 plus 1536×864 and 1280×720. Per viewport: heading + CTA in the first screen; the next section's edge shows; no horizontal scroll; the LCP element is the expected one.
