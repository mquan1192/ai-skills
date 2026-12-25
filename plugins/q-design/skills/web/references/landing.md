# Landing and marketing pages

New in 1.2.0. Read when the [design contract](project-design-contract.md) says **page type: landing**. Page type `app` (default) keeps every existing rule; `landing` relaxes only the rules listed in § 6. New page without an approved design: run the direction pass of [design philosophy](design-philosophy.md) first.

**Limit:** the five reference demos are dashboards, so the study has no landing measurements. Every value here is PROPOSED, built from public guidance and from the tokens measured on the demos (easing, glass, shadows). Source marks: [K] known, not re-opened 2026-11-11; [S] confirmed through search summaries on 2026-11-11; INFERRED = our deduction.

Patterns: [hero](../patterns/hero.md), [marketing sections](../patterns/marketing-sections.md), [pricing](../patterns/pricing.md). Tokens: `tokens/landing.css` (loaded after the app tokens; never changes them). Sample: `examples/landing.html` + `examples/landing.css`. Effects L-FX-1 … 14: [effects landing](effects-landing.md).

## 1. How a landing page differs

| Aspect | App page (existing rules) | Landing page |
|---|---|---|
| Goal | scan, compare, act on records | one conversion action for the whole page |
| Density | high; controls 32–44 px | low; one idea per section; CTA 48–56 px |
| Width | content up to 1760–2360 | text 640–720; content 1280, 1440 at 1920, 1680 at 2560; only backgrounds run full width |
| Type | 12–36 px | hero heading 36–80 px (optional 96 px on 2K) |
| Motion | feedback on actions; no mass entrances | plus scroll reveal, once per element |
| Performance focus | INP | LCP and CLS first; INP keeps its threshold |

Three things decide quality: (1) the first screen holds the message and the CTA at every viewport, low laptops included; (2) the hero's LCP element shows at once, untouched by effects; (3) every scroll effect runs in CSS and the content reads fine without JS and with reduced motion.

## 2. Default section order (software product)

Navigation → Hero → partner logos → 3–5 key features → proof (quotes, figures) → pricing → FAQ → final CTA band → footer.

Basis: hero → value → 3–5 features → CTA → footer, with the CTA at the hero and at the end (UI-UX-Pro-Max, idea only [S]). Users spend about 57 % of viewing time on the first screen and 74 % on the first two (NN/g eyetracking, 2018 [S]) → message + CTA on screen 1, proof on screen 2.

Section rules for every section:

| ID | Rule | Source |
|---|---|---|
| L-SEC-1 | Section head follows one shape: h2 + lead ≤ 60ch; no label above the heading (AP-28). One idea per section | Refactoring UI [K] |
| L-SEC-2 | Vertical padding `--q-section-pad` = `clamp(3rem, 2rem + 4vw, 6.5rem)` (48 px on phones, 104 px from 1800) | PROPOSED; R-SP1 |
| L-SEC-3 | Alternate "heavy" sections (grids, pricing) with "light" ones (one quote, one figure). Change background to separate groups; at most 2–3 background tones on the page | Refactoring UI [K] |

Section-specific rules (L-NAV, L-HERO, L-FEAT, L-CTA, L-PROOF, L-PRICE, L-FAQ, L-FOOT) live in the pattern files.

## 3. Type and spacing tokens (`tokens/landing.css`)

Landing-only tokens, separate from the app scale 12–36 px. Bounds in `rem` (R-TY2).

| Token | Value | At 360 | At 1440 | Notes |
|---|---|---|---|---|
| `--q-size-hero` | `clamp(2.25rem, 1.35rem + 4vw, 5rem)` | 36 px | 79 px | line-height 1.0–1.1, vi / ja 1.3; letter-spacing −0.02 to −0.04em; `text-wrap: balance`; max about 18ch |
| `--q-size-hero-ultra` | cap 6rem instead of 5rem | — | — | off by default; enable with `html[data-q-hero-ultra]`, only for ≥ 2200 |
| `--q-size-section` | `clamp(1.75rem, 1.25rem + 2vw, 3rem)` | 28 px | 48 px | h2; line-height 1.15 |
| `--q-size-lead` | `clamp(1.125rem, 1.02rem + 0.35vw, 1.375rem)` | 18 px | 21 px | lead text, max 60ch |
| body | 1rem–1.125rem | 16 px | 18 px | max 65ch (R-SP3); paragraphs `--q-leading-prose` |
| `--q-section-pad` | `clamp(3rem, 2rem + 4vw, 6.5rem)` | 48 px | 90 px | L-SEC-2 |
| `--q-gutter` | `clamp(1rem, 4vw, 3rem)` | 16 px | 48 px | side margins |
| `--q-max-landing` | 1280px; 1440px from 1600; 1680px from 2200 | — | — | only backgrounds, full-bleed images and the hero visual go beyond |
| `--q-cta-height` | 48–56 px | — | — | primary CTA (LC6) |

On 2K do not scale everything with `vw`: widen the frame to 1680 and use it for more columns (R-SP7), and let backgrounds and decoration run full width (INFERRED: scaling the whole page makes headings oversized for normal viewing distance). Hero heading at most 3 lines on desktop and 4 at 360; long words use `overflow-wrap: anywhere`. Fonts: at most 2 families and 4 `woff2` files; preload exactly the heading font file; `font-display: swap` with a `size-adjust`-tuned fallback ([style directions](style-directions.md)).

## 4. LCP-safe hero

| ID | Rule | Source |
|---|---|---|
| L-LCP-1 | Identify the hero's LCP element before designing effects: usually the hero image or the h1 | web.dev [K] |
| L-LCP-2 | The hero image is an `<img>` in the HTML, not a CSS background and not injected by JS. If a CSS background is unavoidable, add `<link rel="preload" as="image">` with `imagesrcset` / `imagesizes` | Chrome / web.dev [S] |
| L-LCP-3 | LCP image: `fetchpriority="high"`, never `loading="lazy"`. Images below the first screen are lazy | Chrome / web.dev [S]; about 16 % of pages lazy-load their LCP image (Web Almanac 2025, secondary source) |
| L-LCP-4 | `width` / `height` or `aspect-ratio` on every image and video | [performance](performance.md) |
| L-LCP-5 | `srcset` + `sizes` matching the real layout (e.g. `100vw` on mobile, `50vw` in a two-column hero); AVIF / WebP via `<picture>` | [K] |
| L-LCP-6 | The LCP element never starts at `opacity: 0`, is never clipped or blurred. Movement only via `transform` (L-FX-14) or on surrounding decoration | [K]: transparent elements do not count as painted |
| L-LCP-7 | Text hero: preload the heading font; text shows at once in the fallback font | [K] |
| L-LCP-8 | Video hero: the `poster` is the LCP image (L-LCP-3). Video `muted`, `playsinline`, `loop`, loaded after first paint; pause button; stops off-screen | `playsinline` for iOS [S, secondary]; pause: WCAG 2.2.2 [K] |
| L-LCP-9 | Mobile and reduced motion: no autoplay video, poster only | [S, secondary] |
| L-LCP-10 | Glass, drifting backgrounds and third-party scripts start after the first screen has painted | PROPOSED |

## 5. Screens

Hero quality depends on viewport **height** more than app pages do; low laptops are the hardest case. Per-device landing rules, height media queries and the 9-viewport landing matrix: [screens landing](screens-landing.md). Landing budget for effects, images and fonts: [performance](performance.md) § 5.

## 6. Relaxations for `landing` (LC1–LC8)

Existing rules stay the default. Apply the right-hand column only when the contract says page type = `landing`.

| # | Rule kept for `app` | For `landing` |
|---|---|---|
| LC1 | Do not animate every card; charts reveal once; no entrance on each update | Scroll reveal allowed: once per element, within the landing budget. Still no staggered table rows |
| LC2 | Max width 1760 (2360 in ultra); largest heading 36 px | Own tokens: `--q-max-landing` 1280–1680, `--q-size-hero` up to 80 px |
| LC3 | No glass behind text; at most one decorative region per view | Unchanged. Hero glass = navigation + one panel; the heading sits on the backdrop, not on glass |
| LC4 | Number count-up off by default | Still off by default; L-FX-10 optional for marketing figures |
| LC5 | Card hover lift ≤ 2 px | Unchanged |
| LC6 | Controls 44 px | Landing CTA 48–56 px (`--q-cta-height`) |
| LC7 | One main task per screen | Same idea: one conversion action per landing page |
| LC8 | Never fake success, urgency, reviews or live data | Unchanged; applies directly to proof and pricing (L-PROOF-2) |

Anything not in this table keeps the app rule.
