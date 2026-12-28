# Third-party notices — design plugin

The plugin is licensed under the Apache License 2.0 (`LICENSE` at the repository root, also placed in each plugin zip). Apart from the design-extract and playwright-cli rows (skill `extract`, wording adapted under their licences, licence texts next to the files) and the Liquid Glass UI row (skill `liquid-glass`, source files included with one small change named in its row, licence text below and next to the files), no text, code, font, image or stylesheet of a third-party work is copied into the plugin. The other works below supplied **ideas only**, rewritten in this plugin's own words, so no third-party licence text has to be reproduced. Before copying any passage verbatim, read that project's LICENSE / NOTICE and add the required notice here.

A `q …` command named below is implemented in `rust/crates/qdesign`.

| Source | Licence (as reported) | Idea used | Plugin files |
|---|---|---|---|
| UI-UX-Pro-Max (https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) | MIT | Prioritised rule groups; style / palette / font-pair catalogue; master + per-page design file; chart choice by task | `skills/web/references/design-rules.md`, `skills/web/references/style-directions.md`, `skills/web/examples/DESIGN-CONTRACT.template.md`, `skills/web/patterns/charts.md` |
| OpenUI (https://github.com/thesysdev/openui) | MIT, Copyright (c) 2011-2024 Thesys Inc. (LICENSE read 2026-12-25 in a zip of branch main, SHA-256 5197791c153770defa34a23818206ed7aaf2ea720e53ac93698e75e4b7be63b8) | Dashboard content rules; chart choice for ranking, rate, volume, count per period and stepped values; series-colour rules (ordered categorical list, muted "other", single-hue and two-pole ramps, ink per step); layered token fallback. Ideas only, rewritten: no code, colour value, component name, asset or language syntax of the project is included | `skills/web/patterns/dashboard.md`, `skills/web/patterns/charts.md`, `skills/web/references/light-dark-themes.md` |
| Impeccable (https://github.com/pbakaus/impeccable) | Apache 2.0 | List of generated-UI anti-patterns; polish / harden passes; UX-writing reference; heuristic critique; idea of an automated CSS / HTML detector; working screens take only type, colour, density and one signature element from the direction; light or dark chosen by the place of use (LICENSE read at commit 863e10a, 2026-12-22) | `skills/web/references/anti-patterns.md`, `skills/web/references/quality-gates.md`, `skills/web/references/ux-writing.md`, `skills/web/references/ui-audit-workflow.md`, `q design ui-lint`, `skills/web/references/design-philosophy.md`, `skills/web/references/style-directions.md` |
| Refactoring UI, Apple HIG, Material 3, Carbon, NN/g, Baymard, Vercel Web Interface Guidelines, WCAG 2.2, web.dev, MDN, Web Almanac | Public guidance | Individual rules, each cited by ID | `skills/web/references/design-rules.md`, `skills/web/references/glass.md`, `skills/web/references/performance.md`, `skills/web/references/screens-devices.md`, `skills/web/references/screens-landing.md`, `skills/web/references/landing.md` |
| Five public dashboard demo sites (named in `skills/web/references/source-findings.md`) | Commercial templates; see the licence page linked there | Measured CSS values (colours, easing curves, durations, blur) recorded as OBSERVED facts; no bundle, asset, font or screenshot of those sites is included | `skills/web/references/source-findings.md`, `skills/web/references/effects-catalog.md`, `skills/web/references/effects-components.md`, `skills/web/references/effects-landing.md` |
| UK Government Analysis Function and GOV.UK guidance on charts and tables; Australian Government Style Manual (tables) | Public guidance (licence not re-verified) | Direct labels, grey for context series, bar axes from zero, units in column headers, numbers right aligned, no merged cells | `skills/print/references/charts.md`, `skills/print/references/tables-numbers.md` |
| W3C CSS Fragmentation and Paged Media drafts | W3C document licence (not re-verified) | `break-*`, `orphans` / `widows`, page-margin boxes with page counters | `skills/print/references/print-layout.md`, `skills/print/templates/` |
| Practical Typography (Butterick), pyramid principle (Minto), A3 problem report, dashboard design (Few), IBCS | Copyrighted books and standards; ideas only | Text size and line length for print; conclusion first; fixed one-page order; consistent notation and honest scales | `skills/print/references/report-structure.md`, `skills/print/references/charts.md` |
| Okabe-Ito colour-blind-safe palette | Published colour values | Idea of a palette that also reads without colour vision; the plugin uses its own palette plus dash patterns | `skills/print/references/charts.md` |
| archify (https://github.com/tt-a1i/archify) | Apache 2.0 (v3.3.5; MIT for code received before the licence change) — read from LICENSE / NOTICE of the studied copy, 2026-12-07 | The model writes a JSON spec and one command validates, lays out and checks it; error codes that name the fix | `q design diagram`, `skills/diagram/SKILL.md` |
| diagram-design (https://github.com/cathrynlavery/diagram-design) | MIT (v2.6.194) — read from LICENSE of the studied copy, 2026-12-07 | Complexity budget of 9 nodes and 12 arrows per diagram; a geometry check after drawing; a "when not to draw" section | `skills/diagram/SKILL.md`, `q design diagram`, `skills/diagram/references/spec.md` |
| Fonts named in `skills/web/references/style-directions.md` (Urbanist, Plus Jakarta Sans, Geist, Manrope and others) | SIL OFL 1.1 as known, not re-verified | Font-pair suggestions only; no font file is packaged | `skills/web/references/style-directions.md` |
| hallmark (Hallmark contributors) | MIT — read from LICENSE of the studied copy, 2026-12-11 | Gate tiers (never waived / waived with a written reason / advice) and IDs that are never reused; fresh-context reviewer; redesign contract; static lint signs (literal colours outside tokens, `100vw`, no `:focus-visible`); stat tile content | `skills/print/references/quality-gates.md`, `skills/web/references/quality-gates.md`, `skills/web/references/ui-audit-workflow.md`, `q design ui-lint`, `skills/chart/references/chart-types.md` |
| unslop (Damir Sokolovsky, @heydamir) | CC BY 4.0 — read from LICENSE of the studied copy, 2026-12-11; see "Attribution" below | Sign → fix list by area; product-swap test; CJK type rules; one accent per chart, stat cards hold numbers only | `skills/web/references/anti-patterns.md`, `skills/web/references/typography.md`, `skills/chart/references/chart-types.md`, `skills/chart/references/checklist.md` |
| claude-report-skill (Marcin Dudek) | MIT — read from LICENSE of the studied copy, 2026-12-11 | Fixed part order per report type; a meta block; status symbols always with a word; a closed class set that the checker enforces | `skills/print/references/report-structure.md`, `skills/print/references/tables-numbers.md`, `skills/print/templates/`, `q design report-check` |
| skills collection of Wondel.ai (studied copy `skills-main`, 2026-12-15; book-summary skills) | MIT, Copyright (c) 2025 Wondel.ai sp. z o.o. — read from LICENSE of the studied copy, 2026-12-15; the summarised methods belong to the books' authors, so ideas only, no wording, examples or titles | Greyscale and blur eye tests; a named review pass (promise in one sentence, first look as a stranger, cut list before fix list, rarely seen screens); heading space above larger than below; neighbouring levels differ in at most two of size, weight, colour; overlay under text on images; red / green never the only difference (3.0.1) | `skills/web/references/ui-audit-workflow.md`, `skills/web/references/typography.md`, `skills/web/references/visual-language.md`, `skills/deck/references/slide-design.md`, `skills/print/references/quality-gates.md`, `skills/print/references/print-layout.md`, `skills/chart/references/checklist.md` |
| motion-design-skill (LottieFiles) | MIT — read from LICENSE of the studied copy, 2026-12-11 | Duration by element type, enter / exit ratio, stagger budget, one-third rule, motion density by domain | `skills/web/references/motion-system.md` |
| lucian-uxui-prompt (https://github.com/Seokwoooo/lucian-uxui-prompt) and lucian-uxui 1.2.0 (https://github.com/Seokwoooo/lucian-uxui), Copyright (c) 2026 Seokwoooo | MIT — read from LICENSE of the studied copies, 2026-12-28 (zips of branch main, SHA-256 a1a5a9bbe3fff2f9617f9815f02c9c7ecfe1d812f64168bb303278edddb994cd and df7000da3be9d96290f7f1dcb266893347d6e12b2df1879e40319ef6ca77fe6b) | Behaviour of small interactions (open and fold, copy, download and upload progress, undo after delete, reorder, stepper, password reveal, hold to confirm, autosave, steps of an assistant), chosen from the one-line summaries of the catalogue; list of what an effect must undo when its element is removed. Ideas only, rewritten: no code, class name, colour value, duration or easing of the projects is included, and the elements were not run | `skills/web/references/effects-actions.md`, `skills/web/references/effects-status.md`, `skills/web/references/implementation-workflow.md`, `skills/web/examples/micro-interactions.css`, `skills/web/examples/micro-interactions.js` |
| modern-web-guidance (Google Chrome) | Apache 2.0 — read from LICENSE of the studied copy, 2026-12-11 | Baseline support policy; `oklch()`, `light-dark()`, `:has()`, `content-visibility` with fallbacks; IME-safe Enter | `skills/web/references/light-dark-themes.md`, `skills/web/references/layout-responsive.md`, `skills/web/references/performance.md`, `skills/web/references/project-design-contract.md`, `skills/web/references/typography.md` |
| shadcn/ui (shadcn) | MIT — read from LICENSE.md of the studied copy, 2026-12-11 | Colour roles as background + text pairs; edge-case matrix per component | `skills/web/references/components.md`, `skills/web/references/contrast-gate.md` |
| ppt-master (Hugo He) | MIT — read from LICENSE of the studied copy, 2026-12-11 | Choose the chart form before styling | `skills/chart/references/chart-types.md`, `skills/chart/references/checklist.md` |
| anthropics/skills, skill `pptx` (https://github.com/anthropics/skills) | Apache 2.0 — read from `skills/pptx/LICENSE.txt` of the studied copy (zip of 2026-12-13), 2026-12-14 | One message per slide and the pyramid order; minutes per slide; palette with one dominant colour, dark / light "sandwich", one repeated motif; type sizes and spacing; the list of slide mistakes (lines under titles, edge stripes, text-only slides, overflow, leftover template text); look at every page after printing | `skills/deck/references/slide-design.md`, `skills/deck/references/checks.md`, `skills/deck/templates/deck.html`, `q design deck-check` |
| design-extract (Manavarya09, https://github.com/Manavarya09/design-extract), Copyright (c) 2024 Manavarya Singh | MIT — read from LICENSE of the studied copy (package version 13.4.1, zip of 08/12/2026); licence text kept in `skills/extract/references/LICENSE-design-extract.txt` | Wording adapted and changed from `skills/extract-design/SKILL.md` and `commands/extract.md`, `site.md`, `grade.md`, `theme-swap.md`: the steps to extract a design language and present it, the output list, the idea of a letter grade over 8 dimensions, the recolour by hue rotation in OKLCH, the site-wide / section / page-local coverage idea. Changed: package runner and global install removed, no crawl, no external API, no history file, three output files instead of eight, own rubric and thresholds. No code of the project is included | `skills/extract/references/workflow.md`, `skills/extract/references/tokens-format.md`, `skills/extract/references/grade-and-theme.md` |
| playwright-cli (Microsoft), Copyright (c) Microsoft Corporation | Apache 2.0 — read from LICENSE of the studied copy (package version 0.1.26, zip of 10/12/2026); notice and statement of changes in `skills/extract/references/NOTICE-playwright-cli.txt` | Command list of `skills/playwright-cli/SKILL.md` and the `eval` example of `references/element-attributes.md`, condensed and changed. Removed: allowed-tools line, attach to the real browser, persistent profile, cookies and stored state, run-code, request mocking, tracing, video, test generation, pull-request attachments, global install. Added: the allowed / never-used command tables and the Windows quoting notes. No code of the project is included | `skills/extract/references/workflow.md`, `skills/extract/references/playwright-notes.md` |
| Liquid Glass UI (https://github.com/bilalgursen/liquid-glass), Copyright (c) 2026 Bilal Abdullah Gürşen | MIT — read from LICENSE of the archive received 2026-12-16 (no commit number in the archive); licence text below and in `skills/liquid-glass/assets/react/liquid-glass/LICENSE` | **Code included, three lines changed on 2026-12-24 (`cursorLight` off in `glass-layer.tsx`, `glass-badge.tsx` and `glass-slide-to-confirm.tsx`: the rim light no longer follows the pointer)**: 11 source files (engine, page snapshot, layer, sweep, gather, wave model, wave renderer, `GlassActionButton`, `GlassBadge`, `GlassCard`, `GlassSlideToConfirm`). Component facts (props, install command, stack) restated in own words. Its site, demos, other components and sponsors' material are not included | `skills/liquid-glass/assets/react/liquid-glass/`, `skills/liquid-glass/references/react.md` |
| apple-design-skill (https://github.com/dickwu/apple-design-skill), Copyright (c) 2026 Peilin Wu | MIT — read from LICENSE and NOTICE.md of the archive received 2026-12-16; licence text below. Its `references/hig/` pages and `hig-lookup.md` are Apple's text, which its notice says the MIT License does not cover: **not used and not included** | Ideas, rewritten: glass on the floating control layer only, few glass surfaces per view, opaque look when the user reduces transparency, contrast of every text pair in both themes | `skills/liquid-glass/SKILL.md`, `skills/liquid-glass/references/css-svg.md` |
| frontend-design, a plugin of anthropics/claude-plugins-official (https://github.com/anthropics/claude-plugins-official) | Apache 2.0, read from `plugins/frontend-design/LICENSE`, 2026-12-22 | Short plan (named colours, type roles, one-sentence layout with a sketch) checked against the brief before code; list of looks that generated pages share. Ideas only, own wording | `skills/web/references/design-philosophy.md`, `skills/web/references/style-directions.md` |
| taste-skill (https://github.com/Leonxlnx/taste-skill), Copyright (c) 2026 Leonxlnx | MIT, read from LICENSE, 2026-12-22 | Routine arrows, accent italics, 01 / 02 markers and monospace labels as signs of a default look. Ideas only | `skills/web/references/style-directions.md` |
| MDN browser-compat-data (https://github.com/mdn/browser-compat-data) and web-features (https://github.com/web-platform-dx/web-features) | CC0 1.0; Apache 2.0 | Browser versions and Baseline dates, read 2026-12-22 (facts) | `skills/web/references/glass.md`, `skills/web/references/motion-system.md`, `skills/web/references/effects-catalog.md`, `skills/web/references/effects-landing.md`, `skills/web/references/typography.md` |
| Design Tokens Community Group, Format Module 2025.10 (https://github.com/design-tokens/community-group) | W3C Software and Document License | Shape of colour, dimension, font family and shadow tokens; own example | `skills/extract/references/tokens-format.md` |
| W3C WCAG 2.2 (https://github.com/w3c/wcag) | W3C Document License | Success criteria named by number, tests in own words | `skills/web/references/accessibility.md` |
| Mermaid documentation (https://github.com/mermaid-js/mermaid) | MIT | Syntax of `erDiagram`, `classDiagram`, `mindmap` and accessibility lines (facts) | `skills/diagram/SKILL.md`, `skills/diagram/references/spec.md` |
| MDN Web Docs (https://github.com/mdn/content) | Prose CC BY-SA 2.5; read 2026-12-22 | Facts about `text-autospace`, `word-break: auto-phrase`, `line-break` and page-margin boxes; no text copied | `skills/print/templates/`, `skills/deck/templates/deck.html`, `skills/print/references/print-layout.md`, `skills/deck/references/slide-design.md` |
| Unicode CLDR (https://github.com/unicode-org/cldr) | Unicode License v3 | Number and date formats of Vietnamese, Japanese and English (facts) | `skills/print/references/tables-numbers.md`, `skills/chart/references/checklist.md` |
| Chromium (https://chromium.googlesource.com/chromium/src) and Playwright documentation (https://github.com/microsoft/playwright) | BSD-3-Clause; Apache 2.0 | Name of the bookmark flag of headless printing; the sandbox does not start as root; fonts missing on a bare Linux machine (facts) | `skills/deck/references/checks.md`, `skills/print/references/print-layout.md` |

## Liquid glass: works inside the included files

The comments of the Liquid Glass UI files name the works below. All in the table are MIT. The licence texts of Glisse, glimm, Glass HQ and Liquid Glass Studio were read from LICENSE of the archives received 2026-12-16 (glimm: from the `glimm-skill` archive of the same author) and are reproduced in `skills/liquid-glass/assets/react/liquid-glass/THIRD-PARTY-LICENSES.txt`; the text of Distortion Waves stands at the top of its two files.

| Work | Licence | Used in |
|---|---|---|
| Distortion Waves 0.1.0 (https://github.com/Jakubantalik/Libraries.dev), Copyright (c) 2026 Jakub Antalik | MIT | `glass-wave-model.ts`, `glass-wave-renderer.ts` |
| glimm (glimm.dev), Copyright (c) 2026 Noman Ijaz - iamnoman.com | MIT | `glass-sweep.ts`, `glass-gather.ts` (ported parts), `glass-action-button.tsx` (after its "Publish" demo) |
| Glisse (https://github.com/0kzh/glisse), Copyright (c) 2026 Kelvin Zhang | MIT | `engine.ts`, `glass-layer.tsx`, `glass-card.tsx` (bend formula, rim light, tint values) |
| Glass HQ liquid-glass 0.0.2 (https://github.com/Glass-HQ/liquid-glass), Copyright (c) 2026 Glass HQ | MIT | `engine.ts` (light and pull values, growing shape) |
| Liquid Glass Studio (https://github.com/iyinchao/liquid-glass-studio), Copyright (c) 2024 Charles Yin | MIT | `engine.ts` (union of shapes) |

Reference work, not in the table: the label shimmer of `glass-slide-to-confirm.tsx` follows Text Shimmer of motion-primitives (name and defaults as given in the comment of that file). According to the comment it is written again in another way: the original moves a gradient clipped to the text, this file moves a mask and the label. The licence of motion-primitives was not read from its source.

The CSS, the SVG filter script, the sample page and the files in `assets/react/extras/` of skill `liquid-glass` are original code of this plugin. The script uses a common technique (a displacement map of a rounded box in an SVG filter) that Liquid Glass UI also uses, with another formula; no code was taken over.

Apple is a trademark of Apple Inc. This plugin is not affiliated with, sponsored by or endorsed by Apple; "Liquid Glass" is used only to name the visual style a user asks for. No Apple font, icon, image, logo or guideline text is included.

### Licence text: Liquid Glass UI

```text
MIT License

Copyright (c) 2026 Bilal Abdullah Gürşen

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

### Licence text: apple-design-skill

```text
MIT License

Copyright (c) 2026 Peilin Wu

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Attribution (CC BY 4.0)

Parts of the files named in the unslop row above are based on ideas from unslop by Damir Sokolovsky (@heydamir), https://github.com/heydamir/unslop, licensed under CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/). Changes: ideas selected and rewritten in this plugin's own words, new examples, merged into existing rule lists; no text is copied. This use does not imply endorsement by the author.

The files named in the design-extract and playwright-cli rows contain text adapted from those projects under their licences; the modified text is not endorsed by the authors. `references/color-math.md` and the `eval` snippets in `references/workflow.md` of skill `extract` are original.

The command `q design render-check` (skill `web`) is original code; the headless-browser probe is a generic technique.
