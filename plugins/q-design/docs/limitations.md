# Known limits of design 2.0

Table of contents: 1. What the values are · 2. What was and was not run · 3. Scripts · 4. Reference demos and the worked example · 5. The report skill · 6. The diagram skill · 7. The liquid-glass skill

## 1. What the values are

- **Starter tokens, hover / focus / pressed values and all landing values are PROPOSED.** They were not captured from the reference demos: the one hover trace in the study recorded a background animation, not a hover. Values in the effects and visual-language references come from measured ranges and own judgement.
- **Landing values are all PROPOSED**: the reference demos are dashboards, so there are no landing measurements. No landing page was measured for conversion, LCP or CLS. Usable viewport heights in `references/screens-landing.md` are estimates. The hero orb alpha is the one landing value checked by tool (`contrast_gate.py`).
- **Glass, blur and loop limits** in `references/performance.md` are INFERRED starting points; the trace check it describes has not been run.
- **Device viewports, browser support versions and font licences** come from search summaries or prior knowledge on 2026-11-11, because the original pages could not be opened; re-verify them before relying on them. No font files are bundled; check each font's repository before shipping.

## 2. What was and was not run

- Checked in a desktop Chromium pane only: layout, contrast and reduced motion of the effects and landing examples. Not run: CPU-throttled performance trace (LCP / INP / CLS / dropped frames), real iPhone / Android / iPad, Safari, Firefox, a full accessibility audit (axe was run once on the resting dashboard: 0 violations, 11 incomplete contrast nodes per theme; this is not a conformance certificate).
- OS settings (reduced motion, reduced transparency, more contrast) were simulated by copying their media-query rules into the page, not switched in the OS.
- The skill was not run through a real Claude Code session in this version (`/q-design:web`), and the plugin was not installed through the marketplace on a clean machine.
- The folder installer was tested on Windows only; not on macOS or Linux.
- Reload persistence, cross-tab sync and invalid stored preference of the theme controller were checked against a stub storage, not real browser storage.

## 3. Scripts

- `scripts/ui_lint.py` is regex plus a light CSS reader, not a browser: it does not run the cascade, reads one file at a time (except QL22, which reads the CSS and HTML / JSX of one run together), and reads Tailwind only in part. Its header lists the false positives and misses of each rule. It is a hint layer, not proof of quality.
- `scripts/contrast_gate.py` checks the hex pairs and composites named in its input file, not all CSS, DTCG or WCAG.
- Both need Python 3.8 or newer; the skill works without them.

## 4. Reference demos and the worked example

- The five reference demos were studied on 2026-11-11 (coverage and limits: `references/source-findings.md`). Their screenshots, traces and recordings are not published.
- The SampleApp worked example is fictional and reference-only. Its reported VERIFIED, DECIDED and RULE labels were not verified against any source. The full contrast gate for its role set is INCOMPLETE (a required `onAccent` role is absent); a single-layer glass stress model has failing pairs, which does not prove failures in any deployed site. No SampleApp policy is a default for other apps.

## 5. The report skill

- **Formats**: this version writes HTML and PDF only. DOCX and XLSX are planned for a later version; PowerPoint is not planned. Editing existing Office files, filling PDF forms and merging PDFs are left to other tools.
- **PDF path**: printed by a Chromium-based browser already on the machine. Checked with Microsoft Edge 155 on Windows 10: page-margin boxes with `counter(page)` / `counter(pages)`, repeated table headers, embedded font subsets (Segoe UI, Yu Gothic UI), document language and title, tagged PDF. Not run: Chrome, Chromium, macOS, Linux, older browser versions.
- **Not supported by the browser path** (from public documentation, not tested): page numbers in a contents list or cross-references (`target-counter()`), footnotes at the page foot, CMYK, PDF/A, PDF/UA.
- **`report_check.py`** reads structure, not layout: text overflow, a table wider than the page, overlapping chart labels and clipped content are not detected. Its PDF reader handles plain and compressed objects and object streams; unusual or damaged files may give false findings. The missing-glyph rule (P07) looks for glyph code 0 in text drawn with two-byte fonts; other kinds of empty boxes are not found. The numeric-column rule (H11) does not run the CSS cascade: it looks only at the `num` class and inline `text-align: right`.
- **Network while printing**: `html_to_pdf.py` refuses HTML with network references or code (H08 / H12) and blocks the browser's host lookup and requests (proxy set to an unusable address, loopback included). Checked with the network log of Edge 155 on Windows: no TCP connection; the browser still opens a UDP socket to test IPv6 reachability, which sends no packet. A local SVG or image referenced by the HTML is not read by the H08 check; the browser block still applies to it. Switching scripts off with a browser flag stopped Edge from printing, so code is refused before printing instead.
- **Browser timeout**: on timeout only the main browser process is stopped; helper processes may hold the throw-away profile for a while. `html_to_pdf.py` retries the removal for a few seconds; a profile folder `report-pdf-*` may still remain in the temporary folder.
- **`svg_chart.py`** draws bar, grouped bar, line and stacked-bar charts only; label width is estimated, so very long category labels may overlap.
- **Print tokens** are PROPOSED, like the web tokens; their colours are copied from the web light palette and a test keeps them equal. Contrast of the print colours on white was checked with `contrast_gate.py`.
- **Activation**: `tests/report_triggers.json` lists prompts for a manual activation check against `web` and `writing-style`; the live run through Claude Code has not been done in this version.

## 6. The diagram skill

- **Text width is estimated** from character classes (Latin, narrow, wide, CJK) with a safety margin, not measured with the font. A label drawn with another font, or at another size, may be wider than its box. Open the SVG once before handing it over.
- **Layout**: a layered layout for flow, block and state (layers by longest path, or one layer per group in a block diagram; order by barycentre; long edges kept on one line), a fixed column layout for sequence. It is a heuristic for small diagrams (9 nodes, 12 edges), not a general graph layout. When it cannot avoid an overlap it stops and names the node to move; it does not try every order.
- **What the check covers**: node boxes, edge segments and label boxes of the SVG / draw.io layout. It does not check edge crossings (counted, warning W01 above 2), the colour contrast of a changed style, or how a viewer draws Mermaid.
- **draw.io**: the file is plain XML (not compressed) with the same positions and edge waypoints. draw.io places edge labels itself, so a label may sit elsewhere than in the SVG. Checked by parsing the XML; not opened in the draw.io app in this version.
- **Mermaid**: the `.md` / `.mmd` text follows the Mermaid syntax of `flowchart`, `stateDiagram-v2` and `sequenceDiagram`; the viewer lays it out. Not checked in a Mermaid viewer in this version. Dashed edges of a state diagram become solid (W03); the `external` and `store` shapes of a sequence diagram are drawn as plain participants.
- **Not supported**: editing an existing `.drawio` drawn by hand, nested groups, more than one diagram per spec, PNG output.
- Checked on Windows 10 with Python 3.12 and Microsoft Edge 155 (screenshots of the SVG). Not run: macOS, Linux, other browsers.

## 7. The liquid-glass skill

- **Path A** (CSS / SVG) was viewed in headless Microsoft Edge 155 on Windows 10: light, dark, the solid look through `data-lg-solid`, and the bend at the edge. Not run: Safari, Firefox, phones, the operating-system settings for transparency, contrast and forced colours (their rules are checked as text), performance on weak devices. That other engines show the frosted look is from general knowledge.
- **Path B** (React) is **experimental, not compiled or run**; path A is the default. The bundled files are byte-identical to the archive received on 2026-12-16 (hash test). Neither they nor the files in `assets/react/extras/` were compiled, type-checked or run here: no Node and no package download was available. The archive names no commit.
- **Contrast** is calculated from the tint over black and white. Blur, saturation, bend and the picture behind the glass are not modelled; look at the real page.
- **Licences inside the bundled files**: the MIT texts of Glisse, Glass HQ, Liquid Glass Studio and glimm were read from the archives received on 2026-12-16 (glimm: from the `glimm-skill` archive of the same author). Which lines come from which work is known only from the comments of the files.
- **Triggering** was not measured with a live model: the cases in `evals/` are valid but were not run.
