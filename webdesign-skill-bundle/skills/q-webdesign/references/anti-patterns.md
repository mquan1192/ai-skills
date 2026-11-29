# Anti-patterns

New in 1.2.0. Signs that a UI was assembled from defaults instead of designed. Ideas collected from public reviews of design skills (UI-UX-Pro-Max, Impeccable; see [source findings](source-findings.md)) and our own rules; wording is ours. Use the list in audits ([UI audit](ui-audit-workflow.md)) and in the polish pass ([quality gates](quality-gates.md)). A target's approved design may deliberately use one of these; then it is not a defect.

| ID | Anti-pattern | Why it hurts | Do instead |
|---|---|---|---|
| AP-01 | Gradient-filled text for headings | Hard to read, low contrast at one end, looks generic | Solid text colour; put colour in one accent element |
| AP-02 | Purple-to-blue gradient as the default brand | The most common generated look; says nothing about the product | Start from the target's brand or a [style direction](style-directions.md) |
| AP-03 | A thick coloured stripe on one side of every card | Decoration that competes with real status colours | Use a status badge or icon only where status exists |
| AP-04 | Cards inside cards inside cards | Borders and shadows pile up; hierarchy gets lost | One surface level per group; use spacing and headings inside |
| AP-05 | Everything centred | Long lines and ragged edges are hard to scan | Left-align text and data; centre only short hero content |
| AP-06 | Perfectly equal spacing everywhere | Groups are not visible (R-SP2) | Smaller gaps inside groups, larger between them |
| AP-07 | Pure black or pure white surfaces | Harsh contrast, halation in dark mode | Tinted neutrals (R-CO2) |
| AP-08 | Grey text on a coloured surface | Looks dirty, often fails contrast (R-CO1) | A lighter / darker tone of the surface hue |
| AP-09 | Bounce or elastic easing on ordinary controls | Feels toy-like and slow | ease-out entrances, short ease-in exits (R-MO1) |
| AP-10 | Glass as the default surface | Low contrast over data, GPU cost | `solid` for data, `frosted` for chrome ([glass](glass.md)) |
| AP-11 | Dark-theme neon glow around everything | Noise; glow hides focus rings | One accent glow at most, never on focus or text |
| AP-12 | Emoji or Unicode symbols as icons | Rendering differs by OS and font; no accessible name | SVG icons with `aria-hidden` plus a visible or accessible label |
| AP-13 | Hover that shifts layout (borders appear, items grow) | Content jumps under the pointer (CLS) | Reserve the border; use `transform` / colour only |
| AP-14 | A different radius on every component | Looks unplanned | Three radii: control, card, dialog |
| AP-15 | Placeholder used as the label | Disappears while typing; low contrast | A visible `<label>` above the field |
| AP-16 | Every number counting up from zero | Delays the real value; noisy for screen readers | Show the final value at once; count-up off by default |
| AP-17 | Decorative blur or moving background behind dense data | Reduces legibility, costs frames | Static, opaque data surfaces |
| AP-18 | Disabled primary button without a reason | Users cannot learn what is missing (R-FO2) | Keep it enabled and show errors, or explain the reason |

## Landing signs (page type `landing`)

| ID | Anti-pattern | Why it hurts | Do instead |
|---|---|---|---|
| AP-L1 | Auto-rotating hero carousel | Users skip it; the main message hides | One message, the rest in sections below (L-HERO-4) |
| AP-L2 | Fake proof: invented reviews, counters, "only 2 left" timers | Breaks trust and the no-fabrication rule | Real data with source (L-PROOF-2) |
| AP-L3 | Feature grid of 3 or 6 identical cards | Nothing stands out; reads as filler | Alternating rows or a bento grid (L-FEAT-1) |
| AP-L4 | Gradient text in the hero heading | Low contrast at one end; often the LCP element | Solid heading colour (AP-01) |
| AP-L5 | Scroll hijacking (changed scroll speed, page-wide snap) | Disorienting, breaks keyboard and assistive tech | Native scrolling; at most one pinned section (L-FX-9) |
| AP-L6 | Full-height hero that shows nothing below it | Looks like the page ends there | Hero ≤ 85–90 % of the viewport (L-HERO-3) |
| AP-L7 | Hero heading or image fading in from `opacity: 0` | Delays LCP; blank first screen without JS | Show at once; `transform` only (L-LCP-6) |

Remove an anti-pattern before adding a compensating layer (extra shadow, extra border, extra blur).
