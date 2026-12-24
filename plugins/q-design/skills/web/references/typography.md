# Typography

Starter defaults are PROPOSED: system-ui, -apple-system, Segoe UI, sans-serif. No external font download is required. Cirrel's Urbanist is a measured source finding; do not bundle its font files. If adopting a brand font, use a licensed source and font-display:swap with sensible metric-compatible fallback. Open-licence font pairs per direction: [style directions](style-directions.md).

Scale: 12px caption, 14px compact/table, 16px body, 20px card heading, 28px page heading, 36px display. Line height: interface text 1.5 (`--q-leading-body`), running text 1.65 (`--q-leading-prose`), headings 1.15. Labels should remain legible at browser zoom. Use font-weight 400 body, 600 emphasis, 700 key values; avoid arbitrary per-widget differences.

## Minimum sizes
- 12px is the smallest text anywhere (badges, table headers, footers included). At DPR 1 — 1080p and 2K monitors at 100 % — thin 11px text is noticeably harder to read than on high-DPR screens (INFERRED).
- Inputs, selects and textareas on mobile are at least 16px so iOS Safari does not zoom on focus. Never use `user-scalable=no`.

## Fluid type
Use `clamp()` with `rem` bounds so the user's font-size setting still applies (WCAG 1.4.4); never size text with bare `vw`. Example page title: `clamp(1.625rem, 1.2rem + 1.2vw, 2.25rem)` (replaces a px-bounded clamp). Body text stays fixed at 1rem.

Root size on very wide screens: 16px by default. An 18px root on 2K at 100 % is optional and **off by default**; enable it with `[data-q-2k]` on `<html>` (`--q-root-2k`, e.g. `clamp(1rem, 0.625rem + 0.3125vw, 1.125rem)`). Dashboards usually need density, and many 2K users already run 125 % scaling.

## Running text
Two roles, two tokens. **Interface text** (labels, buttons, menus, table cells, one-line notes) keeps 1.5: it is scanned, and more height only makes the screen longer. **Running text** (two or more sentences read in order: articles, help, release notes, long answers, feature descriptions) uses `--q-leading-prose`: 1.65, and 1.7 for Vietnamese and Japanese. Ready to use: `examples/prose.css` (`.q-prose`), shown in three languages in `examples/article.html`. All PROPOSED.

| Element | Rule |
|---|---|
| Line | 45–75 characters (`max-width: 65ch`), never above 80, at every viewport; Japanese at most about 40 full-width characters |
| Paragraph `<p>` | One idea. Gap 0.75–1em, larger than the space between two lines (about 0.65em); `.q-prose` uses 1em. A gap or a first-line indent, never both |
| Heading | Space above clearly larger than below (about 1.5em and 0.5em), so it belongs to the text it opens |
| Quote `<blockquote>` | Only words someone really wrote or said, with the source in `<figcaption>`. Not for tips, key points or decoration. A few words stay inline in quotation marks |
| Line break `<br>` | Only where the break is part of the content: a postal address, verse. Never for spacing, never to shape a heading (`text-wrap: balance` does that) |
| List | Three or more parallel items; steps in order use `<ol>`. Items sit closer than paragraphs (0.35em). One or two items: a sentence |
| Rule line `<hr>` | A change of subject without a heading; not above a heading, not between paragraphs |

Larger text gets tighter line height (leads 1.5); large headings slightly negative letter-spacing, small uppercase labels slightly positive. `text-wrap: balance` for headings, `pretty` for paragraphs (enhancement only). Text must still fit when a reader sets line height 1.5, paragraph gap 2em, letter 0.12em and word 0.16em (WCAG 1.4.12): no fixed heights on text boxes.

## Numbers and content
Number cells and KPI displays use font-variant-numeric:tabular-nums. Reserve width or use a stable flex column when values update. Display currency, unit, time range and comparison baseline explicitly. Localize formatting with Intl.NumberFormat; do not truncate significant digits without showing an accessible full value.

Two neighbouring levels differ in at most two of size, weight and colour; changing all three at once is kept for the single most important element of the view.

Maintain h1→h2 hierarchy by meaning, not size. Supporting text uses --q-text-muted and passes its own contrast check. Table header text can be smaller (not below 12px) but must not rely on low opacity. Use real label elements; a placeholder is not a label. Truncation requires a way to reach the full content by keyboard/touch, not just a title attribute.

## CJK and Vietnamese UI text

Rules for screens in Japanese or Vietnamese; where one differs from the Latin rules above, this one wins. Ideas from unslop (CC BY 4.0, by its author) and modern-web-guidance (Apache-2.0), rewritten. All PROPOSED; browser versions checked against MDN browser-compat-data, 2026-12-22.

- Set `lang` on `<html>` (`ja`, `vi`, `en`) and on mixed passages. The browser picks glyph shapes, fonts and line breaking from it. Pair it with a Japanese font stack (see [report print layout](../../print/references/print-layout.md) § Fonts and languages) under `:lang(ja)`.
- Headings use weight 600–700; a 500 heading barely differs from 400 CJK body text. No italic for CJK: fonts have no true italic and the browser slants the glyphs. Use weight or colour.
- Running text 1.7 in both languages: Japanese glyphs fill the whole em box, Vietnamese tone marks stack above and below. Interface text at least 1.5, headings at least 1.25 (INFERRED: marks above capitals clip below that). `tokens/design-tokens.css` sets 1.7 for prose and 1.35 for headings, `tokens/landing.css` 1.3 for the hero heading.
- Letter spacing 0 for body and small text.
- Line breaking: `word-break: keep-all` is a Korean rule (words are separated by spaces). Do not use it on Japanese running text: it forbids breaks between characters and overflows. For Japanese use `line-break: strict` and `overflow-wrap: anywhere` for long URLs. `keep-all` only fits a short Japanese label that must not split. Add `text-wrap: balance` to short headings.
- Japanese mixed with Latin letters or digits: `text-autospace: normal` puts a thin gap between the scripts; never type spaces to get it. Chrome 140, Firefox 145, Safari 18.4; older browsers show no gap.
- Japanese headings: `word-break: auto-phrase` under `:lang(ja)` breaks lines between phrases instead of inside a word. Chromium only (119); other browsers ignore the line, so keep `text-wrap: balance` next to it.
- `font-feature-settings: "palt"` tightens kana spacing: large headings only, never body text.
- Enter must not submit while an IME composition is active. In a custom `keydown` handler for Enter, return early when `event.isComposing` is true or `event.keyCode === 229` (the second covers Safari, which reports the flag late), and call `preventDefault()` for the newline or implicit submit. Native form submission needs nothing. Keep a visible submit button.

Cross-check with the report skill: it sets `lang`, the same Japanese stack and line height about 1.45 for print on paper. Screen 1.7 against print 1.45 is a medium difference, not a conflict; no other number overlaps.

## Landing scale (page type `landing`)
Landing pages use their own tokens in `tokens/landing.css`, separate from the app scale: `--q-size-hero` `clamp(2.25rem, 1.35rem + 4vw, 5rem)` (36 px at 360, about 80 px at 1440; line-height 1.0–1.1, Vietnamese and Japanese 1.3, letter-spacing −0.02 to −0.04em, about 18ch wide, `text-wrap: balance`), optional `--q-size-hero-ultra` (6rem cap, off unless `html[data-q-hero-ultra]`), `--q-size-section` `clamp(1.75rem, 1.25rem + 2vw, 3rem)` for h2, `--q-size-lead` `clamp(1.125rem, 1.02rem + 0.35vw, 1.375rem)` for leads (≤ 60ch), body 1–1.125rem (≤ 65ch). Hero heading ≤ 3 lines on desktop, ≤ 4 at 360. Fonts: at most 2 families and 4 `woff2` files, preload only the heading file, `font-display: swap` with a `size-adjust`-tuned fallback. All PROPOSED; details in [landing](landing.md) § 3.
