# Research provenance, current 1.2.0

Public browser study on 11 November 2026 (times in UTC). The separate Research package contains site reports, mode measurements, screenshots, motion traces and short recordings. Core skill works offline without source access.

| Source | Direct evidence | Remaining limits |
|---|---|---|
| Cirrel | 147 distinct URL states across two rounds; light/dark dashboard at5 widths; sidebar256→84px; search/Create/product form,7D chart; measured circular theme reveal450ms | persistence reload403; live OS change under System did not update root in sampled case; exact sidebar timing/reversal and full a11y UNKNOWN |
| Fernly | all7 main destinations including Analytics;5 widths light; Appearance has Forest/Ocean/Plum/Ember accents; New project dialog350ms | official Dark support not confirmed; persistence reload403; full keyboard/performance UNKNOWN |
| Prism | Light/Dark at5 widths; Pause/Resume state and7D range through visible label; computed Geist stack | System support not confirmed; chart duration and reload persistence UNKNOWN |
| Ledge |9 distinct sampled URLs; Light/Dark Stock at5 widths, form/filter/sort; source empty unverified, System responds to OS emulation | no submit/stock-write/validation test; reload403; full a11y UNKNOWN |
| Coffer |7 sampled URLs incl Clients/invoice editor; Light/Dark Clients at5 widths, New client dialog/Cancel/Escape, Owed sort, System response | no client/invoice write; modal timing and persistence UNKNOWN |

## Measured roles, not starter defaults

Cirrel Light examples: --bg #e7ecf3, --ink #0b1220, --accent #007aff, --blur blur(30px) saturate(200%). Dark: --bg #04070d, --ink #f2f5fa, --accent #0a84ff, blur(30px) saturate(150%) brightness(.5). Urbanist computed stack. Fernly/Ledge use Plus Jakarta Sans stacks; Prism Geist/Geist Mono resources; Coffer Manrope. These are CSS measurements, not a font rendering audit or a licence to package fonts.

All starter token files remain independent **PROPOSED** values. They were byte-identical to 1.0.0 up to 1.1.0; 1.2.0 changes only the starter glass alpha and fixes the starter examples against the skill's own rules, and adds optional tokens in `tokens/effects.css`. Do not replace them with Cirrel or SampleApp values without target-project approval. The optional SampleApp snapshot is one worked example; its reported VERIFIED claims have not been verified against its source revision.

## Motion confidence

Cirrel theme choice produced a WAAPI clip-path circular reveal450ms with cubic-bezier(.65,0,.35,1); separate UA group250ms. Fernly dlg-in is350ms with configured cubic-bezier(.22,1,.36,1). Live-bar900ms and pulse2000ms can run in the background of another trace; do not call them sidebar/hover durations. Sidebar geometry is measured, exact timing and real mid-flight reversal are UNKNOWN because traces were sparse and locators auto-waited. No GSAP claim.

## Access, coverage and rights

207 new application samples and45 key-route theme/viewport cases; no whole-page overflow at those sampled points. Not every route/state was tested at every size. Five end-of-session reloads received Vercel403/Code21; no bypass attempted, persistence remains UNKNOWN. A public screenshot or CSS role does not establish full accessibility. No supplier bundle/font/texture implementation is included. Videos/images are private reference evidence, not an onward redistribution licence.

Sources: https://demo.codeandchill.store/cirrel/ ; https://demo.codeandchill.store/fernly/ ; https://demo.codeandchill.store/prism/ ; https://demo.codeandchill.store/ledge/ ; https://demo.codeandchill.store/coffer/ . Licence https://codeandchill.store/license . Claude format https://code.claude.com/docs/en/skills . No actual model invocation/global install.

## 1.2.0 additions: measured effects re-read from the Research package

No new browser session; values below were re-read from existing evidence JSON (paths relative to `Q-WebDesign-Research/`). Hover / focus / pressed styles were not captured on any site, so all such values in the skill are PROPOSED.

| Source | Measured (OBSERVED) | Evidence |
|---|---|---|
| Cirrel | glass `blur(30px) saturate(150%) brightness(.5)` dark / `blur(30px) saturate(200%)` light; bg alpha .44–.56; inset edge highlight + negative-spread shadow; ease `cubic-bezier(.22,1,.36,1)`; sidebar 256 / rail 84 / max 1480 / gap 18 / radii 12·16·26·30; `stamp-in` 0.5s `cubic-bezier(.3,1.6,.5,1)` (declaration only) | `evidence/cirrel/route-000.json`, `evidence/continuation-20261111/cirrel/appearance-before-reload.json` |
| Fernly | ease `cubic-bezier(.22,1,.36,1)`; shadow `0 1px 2px …0a, 0 8px 24px -12px …1a`; sidebar transform 0.45s, scrim 0.3s, arrow 0.3s; two-layer focus ring 3px + 5px | `…/fernly/accent-forest.json`, `…/fernly/project-form-light-trace.json` |
| Prism | header glass `blur(10px)`, alpha .7; `ping` scale 1→3.2, opacity .85→0, 1.6–1.8s `cubic-bezier(.2,.6,.3,1)`; card / legend opacity 0.25s; gauge stroke 0.4s; theme WAAPI 380ms `cubic-bezier(.4,0,.2,1)` | `…/prism/access-recheck.json` |
| Ledge | topbar glass `blur(16px) saturate(1.3)`, alpha .82; switch knob 0.35s `cubic-bezier(.34,1.56,.64,1)`, track 0.25s; `beacon` 1.8s; `newrow` 2.4s; tooltip opacity 0.15s; fluid `--gap clamp(12px,1.1vw,20px)`, `--pad clamp(16px,1.4vw,24px)`; dark card shadow `none` | `…/ledge/access-recheck.json` |
| Coffer | topbar + tabbar glass `blur(14px) saturate(1.3)`, alpha .86; row background-color 0.15s; tooltip 0.15s; dark card shadow `none` | `…/coffer/access-recheck.json` |

Limits: one hover trace exists (Cirrel `button-hover-light-trace.json`) and it captured the background live-bar transition, not a hover effect. Computed `transition` values show `all` without durations; durations come from stylesheet rules and runtime records only. Cirrel counts are inflated because many files repeat one stylesheet.

## 1.2.0 idea sources (ideas only, no text copied)

Web pages could not be opened from the research machine (proxy 403); the sources below were consulted through search-result summaries on 2026-11-11 or from prior knowledge. No text was copied from them; ideas were rewritten in this skill's own words, so no licence obligations arise. Before copying any passage verbatim, read the project's LICENSE / NOTICE file first and add attribution here.

| Source | Licence (as reported) | Idea used | Where |
|---|---|---|---|
| UI-UX-Pro-Max (github.com/nextlevelbuilder/ui-ux-pro-max-skill) | MIT | prioritized rule groups; style / palette / font-pair catalogue; master + per-page design file; chart choice by task | design-rules.md, style-directions.md, DESIGN-CONTRACT.template.md, patterns/charts.md |
| Impeccable (github.com/pbakaus/impeccable) | Apache 2.0 | list of "generated-UI" anti-patterns; polish / harden passes; UX-writing reference; heuristic critique; automated CSS / HTML detector | anti-patterns.md, quality-gates.md, ux-writing.md, ui-audit-workflow.md, scripts/ui_lint.py |
| Refactoring UI; Apple HIG; Material 3; Carbon; NN/g; Vercel Web Interface Guidelines; WCAG 2.2; web.dev; MDN; Emil Kowalski; Josh W. Comeau | public guidance | individual rules, each cited by ID | design-rules.md, glass.md, performance.md, screens-devices.md |
| Device sizes (YesViz, StatCounter, Samsung Developers forum) | public pages | viewport sizes, desktop share, Samsung Internet forced dark mode | screens-devices.md |
| Fonts (Urbanist, Plus Jakarta Sans, Geist, Manrope and others) | SIL OFL 1.1 as known, not re-verified | font-pair suggestions; no font files packaged | style-directions.md |
| Landing addendum: NN/g (first-screen viewing time, carousels, illusion of completeness), Baymard (plan comparison), web.dev / Chrome (LCP image rules), Web Almanac 2025 (lazy-loaded LCP share, secondary), WCAG 2.2.2 / 2.3.3 | public guidance | landing rules L-*, L-LCP-*, L-FX-*; all values PROPOSED, no landing measurements exist in the Research package | landing.md, patterns/hero.md, marketing-sections.md, pricing.md |
