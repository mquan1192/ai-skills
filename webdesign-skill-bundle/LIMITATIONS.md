# Current limits — 1.2.x (skill content 1.2.0)

## Source research

207 new valid application samples and45 supported-mode/key-route viewport cases add to the initial study. Cirrel147 distinct URLs (including all47 old pending links), Fernly7, Prism1, Ledge9, Coffer7. Dynamic detail discovery is not exhaustive. Counts of URLs, states and unique layouts are different.

Light/Dark rendering now confirmed for Cirrel/Prism/Ledge/Coffer at1920×1080,1440×900,1280×800,768×1024,390×844 on representative routes. Fernly has light/accent Appearance but no confirmed Dark mode. Do not force a dark stylesheet and call it source support. Not all routes/components were tested at all widths/modes.

All five end-of-session reloads returned403/Code21. Preference/accent persistence across reload remains UNKNOWN. Cirrel under System stayed root light after an emulated dark change in the captured session; live OS sync is not confirmed. Ledge/Coffer root responded dark/light in-session. System support for Prism is not confirmed.

Source form/menu/search/filter/sort and some Tab/Escape paths were sampled safely; no write, submit/server validation or complete focus/a11y audit. No 320px/zoom/forced-color/physical-device audit. Motion includes exact Cirrel circular theme reveal and Fernly dialog evidence; many other timings stay UNKNOWN. Sparse rAF sampling and locator stability waits do not prove real-time reversal or FPS. Background live updates are not caused by every surrounding click.

Video excerpts and screenshots are private research evidence and are not in this repository; full recordings are retained separately in workspace sibling Q-WebDesign-Raw-Recordings/20261111. Excerpt keyframe seek is approximate, not timing analysis. Supplier implementation bundles/assets/fonts are excluded.

## SampleApp worked example

Reference-only fictional system with neutral names, rewritten from a private snapshot. No underlying source files or deployed site were independently verified. Preserve source-reported VERIFIED, owner DECIDED and project RULE labels.19 role rows/20 aliases extracted, but onAccent required by its gate is absent.48 computable solid pairs pass specified thresholds; the full gate is INCOMPLETE.

A single-layer glass stress model over black/white has9/32 failed pairs. This does not prove deployed-site failures: actual layers, backdrop and CSS were not supplied. Font root size and motion-policy scope need clarification before adopting the profile. No global starter token changed and no SampleApp policy is a default for other apps.

## Skill/demo/installer

No actual Claude model invocation/auto-discovery test or global install. Installer lifecycle tested in Linux temporary profiles; native Windows/macOS not run. Optional contrast script requires Python; it checks specified hex pairs/composites, not all CSS/DTCG/WCAG.

In 1.2.0 the demo CSS / HTML changed (starter fixes, glass alpha .84 / .86). Re-run in the Claude desktop browser pane: 24 of the 26 browser checks PASS, 2 NOT RE-RUN (axe light / dark: the pane cannot load axe). Reload persistence, cross-tab sync and invalid stored preference were simulated with a stub storage, because the pane serves local files as `data:` pages without `localStorage`; real browser storage was not exercised; 34/34 token pairs PASS. TypeScript was not re-run (`Sidebar.tsx` unchanged). Axe (v1.1.0 run, not repeated): resting desktop 0 violations and 11 incomplete contrast nodes per theme; no conformance certificate. Optional new theme-reveal has separate browser smoke results including reduced-motion/fallback/supersession; see QA report. No production integration or deployment.

Ledge no-match search/reset attempts have no successful retained receipt, so source empty-state was not validated. This does not invalidate the separate original-demo empty-state check.

## Added in 1.2.0 (effects, landing, ui_lint)

- **Hover / focus / pressed values are PROPOSED**: they were not captured from the five reference demos (the one hover trace recorded the background live bar, not a hover); values in effects-catalog, visual-language and patterns come from measured ranges and own judgement.
- **Landing / marketing values are all PROPOSED**: rules, tokens and L-FX effects have no measurements from source sites (the five reference demos are dashboards); no landing page was measured for conversion, LCP or CLS. Usable viewport heights in `screens-devices.md` § 8 are estimates. The hero orb alpha is the one landing value checked by tool (contrast_gate).
- **No performance trace and no real devices**: effects and landing pages were checked for layout, contrast and reduced motion in a desktop Chromium pane only. No CPU-throttled trace (LCP / INP / CLS / dropped frames), no iPhone / Android / iPad, no Safari or Firefox run. Backdrop-filter cost on low-end GPUs is UNKNOWN.
- **OS settings simulated, not set**: reduced motion, reduced transparency and more contrast were checked by copying their media-query rules into the page; the real OS settings were not switched.
- **Font list (style-directions.md)**: licences written as known on 2026-11-11 and not re-verified online; check each font's repository before shipping. No font files are bundled.
- **ui_lint.py** is regex / light parsing: false positives and misses are listed in its header (no cascade; one file at a time except QL22, which reads the CSS and HTML / JSX of one run together and sees only class ancestors; Tailwind only in part). It is a hint layer, not proof of quality.
- **Landing sample on phones**: the product panel stacks under the hero text, so the next section is not visible in the first screen at 390 / 360 px; the cut panel at the screen bottom is the scroll cue (accepted deviation).
- Glass / blur / loop limits in `performance.md` § 3 are INFERRED starting points; the trace check of § 4 has not been run.
- Device viewports, browser support versions and font licences come from search summaries or prior knowledge on 2026-11-11 (the proxy blocked the original pages); re-verify before relying on them.
