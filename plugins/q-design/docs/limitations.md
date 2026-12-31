# Known limits of q-design

Table of contents: 1. What the values are · 2. What was and was not run · 3. The check commands · 4. Reference demos and the worked example · 5. The print and deck skills · 6. The diagram skill · 7. The liquid-glass skill · 8. The chart skill

## 1. What the values are

- **Starter tokens, hover / focus / pressed values and all landing values are PROPOSED.** They were not captured from the reference demos: the one hover trace in the study recorded a background animation, not a hover. Values in the effects and visual-language references come from measured ranges and own judgement.
- **Landing values are all PROPOSED**: the reference demos are dashboards, so there are no landing measurements. No landing page was measured for conversion, LCP or CLS. Usable viewport heights in `references/screens-landing.md` are estimates. The hero orb alpha is the one landing value checked by tool (`q design contrast-gate`).
- **Glass, blur and loop limits** in `references/performance.md` are INFERRED starting points; the trace check it describes has not been run.
- **Device viewports and font licences** come from search summaries or prior knowledge on 2026-11-11; check them before relying on them. **Browser support versions** in `glass.md`, `motion-system.md`, `effects-catalog.md` and `effects-landing.md` were checked against MDN browser-compat-data and web-features on 2026-12-22; check again on the day of the work. No font files are bundled.

## 2. What was and was not run

- Checked in a desktop Chromium pane only: layout, contrast and reduced motion of the effects and landing examples. Not run: CPU-throttled performance trace (LCP / INP / CLS / dropped frames), real iPhone / Android / iPad, Safari, Firefox, a full accessibility audit (axe was run once on the resting dashboard: 0 violations, 11 incomplete contrast nodes per theme; this is not a conformance certificate).
- OS settings (reduced motion, reduced transparency, more contrast) were simulated by copying their media-query rules into the page, not switched in the OS.
- The skill was not run through a real Claude Code session in this version (`/q-design:web`), and the plugin was not installed through the marketplace on a clean machine.
- The folder installer (`q setup plugin design`) was not run on macOS.
- Theme switch and theme controller (4.1.0): run in headless Chromium on Linux with real browser storage on the four sample pages: mouse, touch, arrow keys, reload, second tab, blocked storage, an old stored value, sunrise and sunset with and without coordinates. The sun times were compared with a second implementation for one city on four dates (difference up to 4 seconds). Not run: Firefox, Safari, a real screen reader.
- Colour lock (4.1.0): Dark Reader 4.9.138 in its default mode and the forced automatic dark mode of Chromium changed no colour in either theme on the four sample pages (automatic dark mode also with the device setting opposite to the chosen theme; screenshots compared: differences of at most 3 of 255 per channel, on blurred and antialiased pixels). Not run: the filter and static modes of Dark Reader, other dark-mode extensions, Samsung Internet.
- Layout (4.1.0): the four sample pages were checked for overflow in both themes at 16 window sizes from 320 to 2560 px wide, in headless Chromium. Line height 1.65 / 1.7 and paragraph gaps are PROPOSED: chosen by eye, no reading test. The Japanese sample was viewed with a Linux fallback font, not with the fonts of Windows or macOS.

## 3. The check commands

- `q design ui-lint` is regex plus a light CSS and markup reader, not a browser: it does not run the cascade, reads one file at a time (except QL22, which reads the CSS and HTML / JSX of one run together), and reads Tailwind only in part. `.vue` files are not scanned. QL29 (colour lock) sees a dark theme only when a sign of it stands in the page itself, not in linked CSS. Its 31 rules have false positives and misses: a hint layer, not proof of quality.
- `q design contrast-gate` checks the hex pairs and composites named in its input file, not all CSS or WCAG.
- Without the `q` command each skill names a few checks to do by eye and says which checks did not run.

## 4. Reference demos and the worked example

- The five reference demos were studied on 2026-11-11 (coverage and limits: `references/source-findings.md`). Their screenshots, traces and recordings are not published.
- The SampleApp worked example is fictional and reference-only. Its reported VERIFIED, DECIDED and RULE labels were not verified against any source. The full contrast gate for its role set is INCOMPLETE (a required `onAccent` role is absent); a single-layer glass stress model has failing pairs, which does not prove failures in any deployed site. No SampleApp policy is a default for other apps.

## 5. The print and deck skills

- **Formats**: HTML and PDF only. Editing existing Office files, filling PDF forms and merging PDFs are left to other tools.
- **PDF path**: printed by a Chromium-based browser already on the machine. Checked with Microsoft Edge 155 on Windows 10 (earlier version) and with Chromium 159 on Linux on 2026-12-22: page-margin boxes with `counter(page)` / `counter(pages)`, repeated table headers, embedded font subsets, document language and title, tags, bookmarks from the headings. The three templates were printed with Vietnamese, Japanese and English text and looked at. The digits of the templates were read back with pypdf, pdfplumber and pdftotext on Linux (2026-12-31). A Windows machine with the Liberation fonts (LibreOffice brings them) prints with them instead of Segoe UI. Not run: the font stacks with Segoe UI and Yu Gothic UI on Windows, macOS, older browser versions.
- **Not supported by the browser path**: printed page numbers in a contents list or cross-references (`target-counter()`), footnotes at the page foot, CMYK, PDF/A, PDF/UA.
- **What the checks see**: `q design report-check` and `deck-check` read the structure of the HTML and the PDF. P08 finds text that starts outside its page or clip box; it measures the start of a text run, not its width, so overlapping labels in a report and tables cut by a wrapper still need a look. `deck-pdf` measures every slide in the browser (D20, D24 to D27); text over an image, a gradient or an SVG `<use>` is not measured (D25), nor is text that would be readable on a `::before` / `::after` lying at the same place, a covered text is found at sample points (D26), not when the cover is a gradient, a picture that lets the pointer through, or a turned `::before` / `::after`. Unusual or damaged PDFs may give false findings. The missing-glyph rule (P07) looks for glyph code 0 in text drawn with two-byte fonts; other kinds of empty boxes are not found. The numeric-column rule (H11) does not run the CSS cascade: it looks only at the `num` class and inline `text-align: right`.
- **P09** knows Chinese and Korean fonts by name; a font it does not know is not reported. **P10**: the limits of 200 px per inch (report) and 144 (deck) are chosen by this plugin, no standard sets them. **P11** reads the character map of each font; a PDF of another program without such a map is not reported.
- **D23** reads the seven colour pairs of the template from `:root`; colours written elsewhere are measured by D25 of `deck-pdf`.
- **Japanese line breaking**: `word-break: auto-phrase` works in Chromium only; the PDF path is Chromium, a deck opened in Firefox or Safari breaks headings between any two characters.
- **Network while printing**: `html-to-pdf` and `deck-pdf` refuse HTML with network references or code (H08 / H12) and block the browser's host lookup and requests (proxy set to an unusable address, loopback included). Checked in an earlier version with the network log of Edge 155 on Windows: no TCP connection; the browser still opens a UDP socket to test IPv6 reachability, which sends no packet. A local SVG or image referenced by the HTML is not read by the H08 check; the browser block still applies to it.
- **Browser timeout**: on timeout only the main browser process is stopped; a profile folder `report-pdf-*` may remain in the temporary folder.
- **Linux as root**: Chromium does not start as root with its sandbox on, and the kit never adds `--no-sandbox`: run as a normal user, or use a browser command the environment set up.
- **Print tokens** are PROPOSED, like the web tokens; their colours are copied from the web light palette with no test that keeps the two equal: when one changes, change the other.

## 6. The diagram skill

- **Text width is estimated** from character classes (Latin, narrow, wide, CJK) with a safety margin, not measured with the font. A label drawn with another font, or at another size, may be wider than its box. Look at it once (`q design shot`) before handing it over.
- **Layout**: a flow from top to bottom stands around its longest path in one column; block and state, and a flow with another `direction` or `order: input`, have a layered layout (layers by longest path, or one layer per group in a block diagram; order by barycentre; long edges kept on one line); sequence has fixed columns. It is a heuristic for small diagrams (9 nodes, 12 edges; flow 24 and 36, ER 16 and 24), not a general graph layout. A flow that has no clean form around its longest path falls back to the layers. When a layout has an overlap it tries 40 other orders; when none is clean it stops and names the node to move. Of 240 random flows with 6 to 24 nodes 239 pass (2026-12-31), 234 of them around the longest path. Of 30 random diagrams each: 16 nodes and 24 edges pass 30 times as ER, a block diagram in three groups with 9 nodes passes 25 times with 10 edges and 13 with 12.
- **Size in print** is reckoned for the figure alone on 170 x 247 mm of an A4 page; a caption or text on the same page makes it smaller. Of random `er` diagrams in the better of the two directions, 7 pt or more is reached with 4 tables always when they have 4 columns and in 9 of 12 with 7 columns; with 6 tables in 4 of 12 and in none (2026-12-31). Larger ones are for the screen, or one diagram per part.
- **Tall flows**: when a label finds no free spot beside the straight column, the flow falls back to the layers, which are about twice as high. Rare: 2 of 1,540 random flows came out over 1,800 px high (2026-12-31), and the `CHECK print` line gives the small print.
- **Lines behind labels**: a label moves along its line until no other line runs behind it; in about 1 of 75 random flows no such spot exists. W05 then names both lines, and the last line does not say "no overlap".
- **What the check covers**: node boxes, edge segments and label boxes of the SVG / draw.io layout. A line behind the label of another one is a warning (W05), not a failure. It does not check edge crossings (counted on the drawn lines, warning W01 above 2), the colour contrast of a changed style, or how a viewer draws Mermaid. Japanese labels of boxes break between words by the kind of their characters, without a dictionary; a label on a line of a flow is set narrow and can still break inside a word; draw.io breaks them by its own rules.
- **draw.io**: the file is plain XML (not compressed) with the same positions and edge waypoints. draw.io places edge labels itself, so a label may sit elsewhere than in the SVG. Checked by parsing the XML; not opened in the draw.io app in this version.
- **Mermaid**: the `.md` / `.mmd` text follows the Mermaid syntax of `flowchart`, `stateDiagram-v2`, `sequenceDiagram` and `erDiagram`; the viewer lays it out. Dashed edges of a state diagram become solid (W03). In a sequence diagram `external` and `store` are written as plain participants. Mermaid has a database shape for participants; `--mermaid-shapes` writes it for `store`. It is off by default because Mermaid 11.4.1 cannot draw that syntax (11.17.2 and 13.0.0 can) and the version GitHub runs is not known. An ER diagram loses the direction and the tones in Mermaid; a column name that Mermaid does not accept is renamed (W04).
- **Not supported**: editing an existing `.drawio` drawn by hand, nested groups, more than one diagram per spec, class diagrams, C4, mind maps.
- The SVG was viewed with Microsoft Edge 155 on Windows 10 and with Chromium on Linux. Not run: macOS, other browsers.

## 7. The liquid-glass skill

- **Path A** (CSS / SVG) was viewed in headless Microsoft Edge 155 on Windows 10: light, dark, the solid look through `data-lg-solid`, and the bend at the edge. Not run: Safari, Firefox, phones, the operating-system settings for transparency, contrast and forced colours (their rules are checked as text), performance on weak devices. That other engines show the frosted look is from general knowledge.
- **Path B** (React) was type-checked, built and run once in headless Chromium (versions: `react.md` section 6); Safari, Firefox, real devices and performance were not tried. Path A is the default. The bundled files are those of the archive received on 2026-12-16, with one change made on 2026-12-24: the rim light no longer follows the pointer (`cursorLight` off in three files). The archive names no commit.
- **Contrast** is calculated from the tint over black and white. Blur, saturation, bend and the picture behind the glass are not modelled; look at the real page.
- **Licences inside the bundled files**: the MIT texts of Glisse, Glass HQ, Liquid Glass Studio and glimm were read from the archives received on 2026-12-16 (glimm: from the `glimm-skill` archive of the same author). Which lines come from which work is known only from the comments of the files.
- **Triggering** was not measured with a live model: the cases in `evals/` are valid but were not run.

## 8. The chart skill

- Reads CSV only (UTF-8, UTF-16 with BOM, Shift-JIS, EUC-JP; Windows-1258 and Latin-1 are refused) and writes SVG only. The encoding of a file that is not UTF-8 is recognised from its bytes: look at the labels after a `NOTE` line.
- Seven types: bar, stacked, line, kpi, compare, pie, gantt. No scatter, map, histogram or second axis.
- Label width is estimated. Names wrap, bars turn horizontal and dates are thinned out when they do not fit; what still overlaps by that estimate gets a `CHECK` line.
- A number such as `1.240` can mean two values: the command assumes one and says so in a `NOTE`.
- Dates written day or month first with slashes (`01/06/2026`) are refused.
