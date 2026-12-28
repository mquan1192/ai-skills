# Research provenance, current 2.0

Where the ideas and numbers of this skill come from, and what they do not prove. Read it to qualify a claim, never as a feature specification. The core skill works offline and needs no source access. The raw study material (screenshots, traces, recordings) is not published with this skill.

## Contents

1. Reference demos
2. Measured roles are not starter defaults
3. Motion confidence
4. Coverage and rights
5. Idea sources

## 1. Reference demos

A public browser study on 11 November 2026 looked at five dashboard demos. Direct evidence and the limits that remain:

| Demo | Direct evidence | Remaining limits |
|---|---|---|
| Cirrel | 147 distinct URL states over two rounds; light / dark dashboard at 5 widths; sidebar 256→84 px; search, create and product form, 7-day chart; circular theme reveal 450 ms | reload persistence blocked; live OS change under System did not update the root in the sampled case; exact sidebar timing / reversal and full accessibility UNKNOWN |
| Fernly | all 7 main destinations including Analytics; 5 widths, light; Appearance has four accents; new-project dialog 350 ms | official Dark support not confirmed; reload persistence blocked; full keyboard / performance UNKNOWN |
| Prism | light / dark at 5 widths; pause / resume state and 7-day range through the visible label; computed font stack | System support not confirmed; chart duration and reload persistence UNKNOWN |
| Ledge | 9 distinct sampled URLs; light / dark Stock at 5 widths, form, filter, sort; System responds to OS emulation | source empty state unverified; no submit, write or validation test; full accessibility UNKNOWN |
| Coffer | 7 sampled URLs including Clients and the invoice editor; light / dark Clients at 5 widths, new-client dialog, Cancel / Escape, sort | no client or invoice write; modal timing and reload persistence UNKNOWN |

The measured effect values (glass, easings, shadows, timings) are listed with their demo in [effects catalog](effects-catalog.md) § 1. One hover trace exists and it captured a background transition, not a hover effect, so every hover, focus and pressed value in this skill is PROPOSED.

## 2. Measured roles are not starter defaults

The demos use their own colours, blur and fonts (one geometric sans, one friendly grotesque, one neutral UI sans plus mono, one compact sans with good numerals). These are CSS measurements, not a font rendering audit and not a licence to package fonts.

All starter token files are independent PROPOSED values. Do not replace them with demo or SampleApp values without the target project's approval. The optional [SampleApp worked example](worked-sample-app.md) is one worked example; its reported VERIFIED claims have not been verified against any source revision.

## 3. Motion confidence

The theme choice of one demo produced a WAAPI clip-path circular reveal of 450 ms with `cubic-bezier(.65,0,.35,1)`, plus a separate browser view-transition group of 250 ms. One dialog enters in 350 ms with `cubic-bezier(.22,1,.36,1)`. Background live-bar (900 ms) and pulse (2000 ms) animations can run during another trace: do not call them sidebar or hover durations. Sidebar geometry is measured; exact timing and real mid-flight reversal are UNKNOWN because the traces were sparse and locators waited automatically. No claim about a specific animation library.

## 4. Coverage and rights

207 application samples and 45 key-route theme / viewport cases; no whole-page overflow at those sampled points. Not every route or state was tested at every size. A public screenshot or CSS role does not establish accessibility. No vendor bundle, font or texture is included. The demos are cited as reference only; their pages remain under their own licence (demo pages: demo.codeandchill.store/cirrel, /fernly, /prism, /ledge, /coffer; licence: codeandchill.store/license).

## 5. Idea sources

Ideas only, no text copied. Unless a row says otherwise, the sources were consulted through search-result summaries on 2026-11-11 or from prior knowledge and rewritten in this skill's own words. Before copying any passage verbatim, read the source's LICENSE or NOTICE file and add the attribution to `THIRD-PARTY-NOTICES.md`.

| Source | Licence (as reported) | Idea used | Where |
|---|---|---|---|
| UI-UX-Pro-Max (github.com/nextlevelbuilder/ui-ux-pro-max-skill) | MIT | prioritized rule groups; style / palette / font-pair catalogue; master + per-page design file; chart choice by task | design-rules.md, style-directions.md, DESIGN-CONTRACT.template.md, patterns/charts.md |
| Impeccable (github.com/pbakaus/impeccable) | Apache 2.0 | list of "generated-UI" anti-patterns; polish / harden passes; UX-writing reference; heuristic critique; automated CSS / HTML detector | anti-patterns.md, quality-gates.md, ux-writing.md, ui-audit-workflow.md, `q design ui-lint` |
| frontend-design (github.com/anthropics/claude-plugins-official); taste-skill (github.com/Leonxlnx/taste-skill) | Apache 2.0; MIT (LICENSE files read 2026-12-22) | plan and self-critique before code; looks that generated pages share | design-philosophy.md, style-directions.md |
| OpenUI (github.com/thesysdev/openui) | MIT (LICENSE read 2026-12-25) | dashboard content rules; chart choice for ranking, rate, volume, count per period and steps; series-colour rules; layered token fallback; rewritten, no value adopted | patterns/dashboard.md, patterns/charts.md, light-dark-themes.md |
| Refactoring UI; Apple HIG; Material 3; Carbon; NN/g; Vercel Web Interface Guidelines; WCAG 2.2; web.dev; MDN; Emil Kowalski; Josh W. Comeau | public guidance | individual rules, each cited by ID | design-rules.md, glass.md, performance.md, screens-devices.md |
| Device sizes (YesViz, StatCounter, Samsung Developers forum) | public pages | viewport sizes, desktop share, Samsung Internet forced dark mode | screens-devices.md |
| lucian-uxui-prompt; lucian-uxui (github.com/Seokwoooo) | MIT (LICENSE files read 2026-12-28) | behaviour of small interactions chosen from the catalogue summaries; what an effect must undo on removal; rewritten, no code or value adopted, elements not run | effects-actions.md, effects-status.md, implementation-workflow.md |
| Fonts (Urbanist, Plus Jakarta Sans, Geist, Manrope and others) | SIL OFL 1.1 as known, not re-verified | font-pair suggestions; no font files packaged | style-directions.md |
| Landing addendum: NN/g (first-screen viewing time, carousels, illusion of completeness), Baymard (plan comparison), web.dev / Chrome (LCP image rules), Web Almanac 2025 (lazy-loaded LCP share, secondary), WCAG 2.2.2 / 2.3.3 | public guidance | landing rules L-*, L-LCP-*, L-FX-*; all values PROPOSED, no landing measurements exist | landing.md, patterns/hero.md, marketing-sections.md, pricing.md |
