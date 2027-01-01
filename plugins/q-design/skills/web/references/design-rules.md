# Design rules

New in 1.2.0. Short numbered rules for quick lookup; each names its source. They add to the starter rules and never override the target's approved design. Source marks: **[K]** = known from the cited guideline, not re-opened on 2026-11-11; **[S]** = confirmed through search-result summaries on 2026-11-11; **[O]** = OBSERVED in the reference demos (see [source findings](source-findings.md)). Numbers labelled PROPOSED are our choice.

Priority when rules compete: accessibility and touch → state feedback → layout → typography and colour → motion.

## Spacing and layout

| ID | Rule | Source |
|---|---|---|
| R-SP1 | Add large steps 40 / 64 / 96 px (`--q-space-40/64/96`) for gaps between sections; the starter scale stops at 48 | Refactoring UI [K]; Carbon 2x grid [K] |
| R-SP2 | Space inside a group is smaller than space between groups | Refactoring UI [K]; proximity principle, NN/g [K] |
| R-SP3 | Running text 45–75 characters per line (`max-width: 65ch`), never above 80; Japanese at most about 40 full-width characters | Refactoring UI [K]; WCAG 1.4.8 (AAA) [K] |
| R-SP4 | Concentric corners: inner radius = outer radius − padding | Apple HIG [K] |
| R-SP5 | Large gaps and paddings scale with the viewport, e.g. `clamp(12px, 1.1vw, 20px)` / `clamp(16px, 1.4vw, 24px)` | Ledge [O] |
| R-SP6 | Components adapt to their container (container query), not to the viewport; needed for dashboards with a collapsible sidebar | web.dev, MDN [K] |
| R-SP7 | Extra width becomes another column or region, never longer lines or stretched cards; at 1920 and 2560 content uses the frame of [layout](layout-responsive.md) | PROPOSED, 4.1.0 |

## Typography

| ID | Rule | Source |
|---|---|---|
| R-TY1 | The larger the text, the tighter the line height; large headings get less letter spacing, small uppercase labels more | Refactoring UI [K] |
| R-TY2 | Fluid type uses `clamp()` with `rem` bounds, never bare `vw`, so the user's font setting still applies | web.dev [K]; WCAG 1.4.4 [K] |
| R-TY3 | Inputs on mobile ≥ 16 px so iOS does not zoom | Vercel Web Interface Guidelines [S] |
| R-TY4 | `text-wrap: balance` for headings, `pretty` for paragraphs | web.dev [K] |
| R-TY5 | Running text has its own line height: 1.65, Vietnamese and Japanese 1.7 (`--q-leading-prose`); interface text stays 1.5 | PROPOSED; WCAG 1.4.8 (AAA) [K] asks at least 1.5 |
| R-TY6 | Paragraphs are separated by a gap of 0.75–1em, larger than the space between lines; never by `<br>` or empty paragraphs | PROPOSED; [typography](typography.md) § Running text |

## Colour

| ID | Rule | Source |
|---|---|---|
| R-CO1 | No grey text on coloured backgrounds; use a lower-contrast tone of the background hue | Refactoring UI [K]; Impeccable [S] |
| R-CO2 | Greys lean slightly towards the main hue; avoid large areas of pure `#000` / `#fff` | Refactoring UI [K]; Material dark theme [K] |
| R-CO3 | One accent-coloured emphasis per visual region | Apple HIG [K]; Material 3 [K] |
| R-CO4 | Hover / pressed colours derive from the base (`color-mix()` or an 8–10 step ramp), not hand-picked per state | Refactoring UI [K] |
| R-CO5 | Web UI always has light and dark from one token set, a visible three-position switch (auto, light, dark) and the colour lock; not for slides or print | Owner decision, 4.1.0; [themes](light-dark-themes.md) |

## Hierarchy

| ID | Rule | Source |
|---|---|---|
| R-HI1 | Build hierarchy with weight and colour before size; emphasise one thing by quieting the others | Refactoring UI [K] |
| R-HI2 | In a KPI card the value is loud, the label quiet | Refactoring UI [K] |

## States and feedback

| ID | Rule | Source |
|---|---|---|
| R-ST1 | Feedback within 100 ms; waits over 1 s show an indicator; over 10 s show progress and allow cancel | NN/g response-time limits [K] |
| R-ST2 | Spinner / skeleton: show after 150–300 ms delay; once shown keep it ≥ 300–500 ms so it does not flicker | Vercel WIG [K] |
| R-ST3 | Reversible actions run at once with Undo; destructive actions ask first | Vercel WIG [K]; [risk actions](risk-actions.md) |
| R-ST4 | Hover only adds; hover effects sit inside `@media (hover: hover)` | MDN [K] |
| R-ST5 | Targets ≥ 24×24 (WCAG 2.5.8 AA); 44×44 pt on iOS; 48×48 dp on Android; ≥ 8 px apart | WCAG 2.2 [K]; Apple HIG [K]; Material 3 [K]; Vercel WIG [S] |

## Forms

| ID | Rule | Source |
|---|---|---|
| R-FO1 | Validate on leaving a field, not on every key; the error sits next to the field and says how to fix it | NN/g [K] |
| R-FO2 | Do not pre-disable Submit; let it run and show the errors | Vercel WIG [S] |
| R-FO3 | Set `autocomplete`, `inputmode`, `type` correctly; never block paste | Vercel WIG [K]; web.dev [K] |
| R-FO4 | Never ask again for information already entered in the same flow | WCAG 2.2 3.3.7 [K] |

## Data display

| ID | Rule | Source |
|---|---|---|
| R-DA1 | Numbers right-aligned, text left-aligned, headers aligned with their data | Carbon data table [K] |
| R-DA2 | Row height steps 32 / 40 / 48 px; mouse screens 32–40, touch ≥ 44 | Carbon [K] |
| R-DA3 | Choose the chart by task (table in [charts](../patterns/charts.md)); bars start at 0; at most 5–6 series colours | Carbon data-viz [K]; Material [K] |

## Navigation

| ID | Rule | Source |
|---|---|---|
| R-NA1 | Filter / tab / page state lives in the URL; Back / Forward restore scroll position | Vercel WIG [K] |

## Motion

| ID | Rule | Source |
|---|---|---|
| R-MO1 | Enter: ease-out. Exit: ease-in and shorter than the entrance. Move within the screen: ease-in-out. No bounce / elastic in business UI (two measured exceptions: E-SW-1, E-STAMP-1) | Material 3 [K]; Carbon [S]; Emil Kowalski [S] |
| R-MO2 | Most animations 100–500 ms; large changes such as opening a modal or drawer 200–300 ms (ours: 280). One named exception: the new-row flash E-ROW-3, 1.8 s, because it must be noticed. Loops and clocks that follow the user are not state changes | NN/g [S] |
| R-MO3 | Never animate from `scale(0)`; start at 0.9–0.98 with opacity. Popovers set `transform-origin` towards their trigger | Emil Kowalski [S] |
| R-MO4 | Interactions stay interruptible: prefer `transition` (reverses itself) over `@keyframes` | Vercel WIG [K] |
| R-MO5 | Never `transition: all`; list the properties | Vercel WIG [K] |

Reference scales for comparison (not adopted): Carbon 70 / 110 / 150 / 240 / 400 / 700 ms [S]; Material 3 50–600 ms in 50 ms steps [S]; the five demos 150–450 ms [O]. The starter 120 / 180 / 280 / 420 ms sits inside this common range and stays.
