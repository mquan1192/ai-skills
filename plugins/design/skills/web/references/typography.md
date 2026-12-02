# Typography

Starter defaults are PROPOSED: system-ui, -apple-system, Segoe UI, sans-serif. No external font download is required. Cirrel's Urbanist is a measured source finding; do not bundle its font files. If adopting a brand font, use a licensed source and font-display:swap with sensible metric-compatible fallback. Open-licence font pairs per direction: [style directions](style-directions.md).

Scale: 12px caption, 14px compact/table, 16px body, 20px card heading, 28px page heading, 36px display; line height 1.5 body and 1.15 headings. Labels should remain legible at browser zoom. Use font-weight 400 body, 600 emphasis, 700 key values; avoid arbitrary per-widget differences.

## Minimum sizes
- 12px is the smallest text anywhere (badges, table headers, footers included). At DPR 1 — 1080p and 2K monitors at 100 % — thin 11px text is noticeably harder to read than on high-DPR screens (INFERRED).
- Inputs, selects and textareas on mobile are at least 16px so iOS Safari does not zoom on focus. Never use `user-scalable=no`.

## Fluid type
Use `clamp()` with `rem` bounds so the user's font-size setting still applies (WCAG 1.4.4); never size text with bare `vw`. Example page title: `clamp(1.625rem, 1.2rem + 1.2vw, 2.25rem)` (replaces a px-bounded clamp). Body text stays fixed at 1rem.

Root size on very wide screens: 16px by default. An 18px root on 2K at 100 % is optional and **off by default**; enable it with `[data-q-2k]` on `<html>` (`--q-root-2k`, e.g. `clamp(1rem, 0.625rem + 0.3125vw, 1.125rem)`). Dashboards usually need density, and many 2K users already run 125 % scaling.

## Line length and rhythm
Running text 45–75 characters per line (`max-width: 65ch`), never above 80, at every viewport width. Larger text gets tighter line height; large headings slightly negative letter-spacing, small uppercase labels slightly positive. `text-wrap: balance` for headings, `pretty` for paragraphs (enhancement only).

## Numbers and content
Number cells and KPI displays use font-variant-numeric:tabular-nums. Reserve width or use a stable flex column when values update. Display currency, unit, time range and comparison baseline explicitly. Localize formatting with Intl.NumberFormat; do not truncate significant digits without showing an accessible full value.

Maintain h1→h2 hierarchy by meaning, not size. Supporting text uses --q-text-muted and passes its own contrast check. Table header text can be smaller (not below 12px) but must not rely on low opacity. Use real label elements; a placeholder is not a label. Truncation requires a way to reach the full content by keyboard/touch, not just a title attribute.

## Landing scale (page type `landing`)
Landing pages use their own tokens in `tokens/landing.css`, separate from the app scale: `--q-size-hero` `clamp(2.25rem, 1.35rem + 4vw, 5rem)` (36 px at 360, about 80 px at 1440; line-height 1.0–1.1, letter-spacing −0.02 to −0.04em, about 18ch wide, `text-wrap: balance`), optional `--q-size-hero-ultra` (6rem cap, off unless `html[data-q-hero-ultra]`), `--q-size-section` `clamp(1.75rem, 1.25rem + 2vw, 3rem)` for h2, `--q-size-lead` `clamp(1.125rem, 1.02rem + 0.35vw, 1.375rem)` for leads (≤ 60ch), body 1–1.125rem (≤ 65ch). Hero heading ≤ 3 lines on desktop, ≤ 4 at 360. Fonts: at most 2 families and 4 `woff2` files, preload only the heading file, `font-display: swap` with a `size-adjust`-tuned fallback. All PROPOSED; details in [landing](landing.md) § 3.
