# Changelog — design

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [Unreleased]

### Added
- `web`: `q design render-check` measures the contrast of the shown text against its real background, in the light and the dark theme (R04), and finds buttons, links and fields without a name for a screen reader (R05), open shadow roots included. A dark theme counts when the page follows the system or a script of the page switches it on; one that the page only prepares gives a CHECK. A page that passed may now exit 1: contrast below 3:1 and a control without a name are FAIL; weaker contrast and text on a picture or a gradient are a CHECK.
- `web`: `q design render-check --full` also looks at the Tab key (order against the picture, positive `tabindex`, controls it does not reach, focus that does not show: R06), at text enlarged to 150 % (cut off, over each other, sideways scrolling: R07), and at the page in Firefox when it is installed. R06 and R07 are always a CHECK. `--json` lists every item.
- **`q design shot PAGE.html --before OLD.html`** (or two `.png`) compares before and after at 375 and 1280 px, or at `--width`: the share of changed pixels, the changed regions, and one picture with both sides. `--page full` takes a whole page in one picture.

### Changed
- `web`: `q design render-check` renders the widths at the same time, so the default run takes no longer than before.

### Fixed
- **`web`: `q design render-check` could make Windows ask another machine for a file** when a page names `//host/…` (a scheme-relative address or a share). The browser now gets `https://host/…`, which is blocked like every other request; `shot` does the same. `report-check` and `html-to-pdf` also refuse `////host/…` (H08).
- `web`: `q design render-check` said `OK` for an empty file or a page that shows nothing. It is `FAIL R03` now, or `CHECK R03` when a script may fill the page.
- `--timeout` of `render-check`, `html-to-pdf` and the other commands that start a browser also ends what the browser started. Before, the command waited until that was gone.

## [4.3.0] - 2027-01-01

### Added
- `web`: `q design ui-lint` has 31 rules instead of 28: a page with a dark theme but without the colour lock (QL29), `color-scheme` without `only` (QL30), a theme script that is deferred or stands after the content (QL31).
- `web`: the demo page `examples/micro-demo.html` shows the 30 small interactions, with replay, simulated failures and the words a screen reader gets.
- `web`: tokens `--q-duration-long`, `--q-duration-highlight`, `--q-loop-*` and `--q-delay-tooltip`.
- `web`: `examples/app-contrast-light.json` and `app-contrast-dark.json`, the colour pairs of the dashboard sample for `q design contrast-gate`.
- `deck`, `print`: the slide and page templates carry the colour lock, so a dark-mode extension leaves them alone. They have no theme switch.
- `liquid-glass`: the sample page has the colour lock and the switch of three positions (auto, light, dark).
- `print`, `deck`: rule P11 (a CHECK) names a font whose characters are stored in the PDF under private-use codes.
- `print`: class `text` for the cells of a column of sentences: it gets the free width, the short columns fit their longest value and never wrap. Tables of 26 rows or more have lower rows, tables of six columns or more narrower gaps. Rule H20 (a CHECK) names a table that needs the class.
- `print`: `q design report-check` finds a total row whose number is not the sum of its column (H19, a CHECK), in Vietnamese, Japanese and English and in both number styles. Columns with a rate, an average, a unit or a text are left out, and tables with "of which" rows or an opening balance; a discount may stand without its minus sign.
- `print`: `q design report-check` fails when a sentence of the template is still in the report (H21), in the page header too.
- `extract`: works with Playwright itself when `playwright-cli` is not installed: one small script opens the page, takes the same values and closes.
- `diagram`: `role` on a step of a flow says who does it, as the last line of the box, with a quiet fill per role (`"role_fill": false` for none).
- `diagram`: a `print` line gives the size of the smallest label on A4 portrait, `CHECK` under 7 pt with what to change: only what this drawing has (items, `role`, labels of two lines, columns), and the other `direction` only when it was tried and gives larger text.
- **`q design shot FILE`** takes a PNG of a local HTML page, a deck (`--page N` or `all`) or an SVG with the installed browser, offline, so that Claude looks at its work. The skills `web`, `deck`, `chart` and `diagram` name it where they say "look". It never overwrites without `--force`.
- `deck`: `q design deck-pdf` reports the real text size inside a scaled figure (D24), low contrast (D25), also on coloured table rows, a block over text or two texts over each other (D26) and a nearly empty slide (D27).
- `chart`: `--highlight NAME` keeps one bar, line or slice in colour and greys the rest; `--drop-total` leaves out a total row, or says that it found none; `--hide-title` for a slide that already has the title; `--width-mm`, `--height-mm`, `--tokens` and `--decimal-comma` as in `svg-chart`.
- `chart`: CSV files separated by semicolons or tabs, with a BOM, with a decimal comma or thousands separators. A `NOTE` says how a number such as `1.240` was read when it can mean two values, and names a row that looks like a total.

### Changed
- **`liquid-glass`: the glass follows the `color-scheme` of the page (`light-dark()`), no longer the device.** A page that turns dark only by `prefers-color-scheme` must set `color-scheme: only light` on `:root`, and `only dark` inside the media query; `references/css-svg.md` section 2a says what the page has to set.
- `web`: all effects use one motion scale (120 / 180 / 280 / 420 ms). A dialog opens in 280 ms instead of 350, a drawer in 280 instead of 450. Only the highlight of a new row is longer (1.8 s).
- `web`: the small interactions wait for work that the page hands over (`confirm`, `commit`, `act`, `undo`, `fill`): "done" shows only after it succeeded. A failure is shown and announced, and rows come back.
- `web`: `destroy()` of the small interactions puts the markup back at rest; what the user has done stays.
- `web`: the dashboard sample has a chart with a scale, dates, a unit and the last value; on a phone the table keeps its action column in view and says that more columns exist.
- `chart`: horizontal bars give the names up to half of the width and break them between words, never leaving one or two characters alone; a missing value says "no data" on its row, or by name in the note; one series of bars has no scale, because each bar has its value.
- `chart`: long names wrap; bars whose names still do not fit run to the right, with a `NOTE` (`--horizontal` asks for it and now works); dates are thinned out; names at the ends of lines are spread. A `CHECK` line says which texts still overlap or run out of the picture.
- `chart`: every bad cell is listed in one run, not only the first. A row with more cells than the header is an error, or a `NOTE` when the extra cells are empty (`a,1,240,`). When the rows need more height than asked, a `NOTE` says so.
- **`chart`, `svg-chart`: no file name, column names or creation date on the picture any more.** The note under the chart holds what you give in `--source`, plus derived and missing values; file and columns (with `chart` also the date) are in `<metadata>` of the SVG. Without `--source` a `SOURCE` line says that the picture names none.
- `chart`: a series that stops early is tied to its name with dots; the full line looked like values.
- `deck-check`: the metadata of a chart no longer counts as text of the slide.
- `chart`: a line chart whose scale does not start at zero says so in the note; a unit in brackets in the column names ("2025 (MWh)") is not repeated when `--unit` says it.
- `web`: a dashboard shows what needs action before the charts: on a phone the list of late, failed or waiting cases stands above the first chart; the sample does so at every width. Missing data is explained in words in the plot itself.
- `svg-chart`: `--decimal-comma` only says how the file is read; the numbers on the chart follow `--lang`.
- **`diagram`: a flow from top to bottom keeps its main path in one straight column**, short exits beside their decision, returns on an outer lane; decisions are flat hexagons and the gaps are smaller. A purchase flow of 14 steps is 1,015 px high instead of 2,085 and fits one A4 page at 8.6 pt. `"order": "input"` keeps the earlier layout.
- `diagram`: `flow` takes up to 24 nodes and 36 edges, `er` 16 and 24 (the other types stay at 9 and 12). When a layout has an overlap, 40 other orders are tried before the command gives up; block diagrams gain most.
- `deck`: number cards of the template have equal width, the unit stands on its own line (`.unit`), little content is centred, a figure and its caption are centred together.
- **`liquid-glass` is no longer listed in every session.** The router of `q-core` brings it when your message names the effect (liquid glass, kính lỏng, リキッドグラス). It stays silent for most messages that refuse the effect or mean something else of that name, such as a coating, and `/q-design:liquid-glass` works as before. Claude no longer opens it by itself, so without `q-core`, or with the router off, type the command. This frees 192 description characters.
- `web`: a suggestion of liquid glass names the command to type.
- `print`, `deck`, `chart`: Liberation Sans stands first in the Latin font stack, before Segoe UI.
- `web`: a new page about a subject starts from the picture, colours and type of that subject, before the starter tokens.
- Bundle version 4.3.0.

### Fixed
- **`web`: a failed action was shown as done** in delete with typed confirmation (E-DEL-1), delete with undo (E-ROW-4), press and hold (E-HOLD-1), actions for chosen rows (E-BULK-1) and the command of an assistant (E-AI-4). If you copied `micro-interactions.js`, take the new file.
- `web`: the small interactions keep the keyboard focus when a row, chip or bar goes away, and announce what happened; `aria-busy` no longer stays after a failure.
- `web`: Stop and Cancel also work when the running step ignores the signal. The bar for unsaved changes sees radio buttons and lists with several choices.
- `web`: the names of the sidebar button and of a figure link contain their visible text; controls of the dashboard, landing and effects samples are at least 44 px high on touch screens; the placeholder text has enough contrast.
- `deck`: six colours of the template that were written in place are variables. The skill says that `render-check` is not a check of a deck.
- **`print`: a table over several pages printed its grand total at the foot of every page.** It now stands once, after the last row. A report made from an earlier template needs the line `tfoot { display: table-row-group; }` in its CSS.
- **`print`, `deck`: digits and hyphens of the PDF were unreadable for some PDF readers** ("SC-001" copied as "SC", a strange sign, "001") on Linux systems where "Segoe UI" gives the font Inter. The templates use no `tabular-nums` and no contextual letters any more; columns still line up.
- **`extract`: the colour variables of Tailwind 4 pages were lost.** Custom properties are read on `:root`, `:host` and `html`, also inside `@layer`, `@media`, `@supports`, `@container` and `@import`; values under a condition that is not in force (a dark palette) are listed apart.
- `web`: `q design render-check` said `OK` at 375 px for a page that overflows on a phone, because the browser window is never narrower than 500 px. The page is now measured in a frame of exactly 375 px; when it refuses the frame or behaves differently in it, the line is `CHECK R01`, not `OK`.
- `diagram`: the number of crossings counts the drawn lines; a state diagram with three crossings said 0.
- `diagram`: a line could run behind the label of another one while the summary said "no overlap". Labels now look for more spots; when none is free, the warning W05 names both lines and the summary says so.
- `diagram`: Japanese labels of boxes break between words ("ベンダーに / 調査を依頼する").
- `diagram`: one label without a free spot no longer costs a flow its straight column; such a drawing was twice as high.
- `deck`: the words of `<title>` and `<desc>` of an SVG no longer count for D08.

## [4.2.0] - 2026-12-28

### Added
- `web`: small interactions for actions, forms, saving and the steps of an AI assistant (`references/effects-actions.md`, `references/effects-status.md`, `examples/micro-interactions.css`, `examples/micro-interactions.js`), and a list of what an effect must undo when its element is removed (`references/implementation-workflow.md`). Ideas only, rewritten; the sources are in `THIRD-PARTY-NOTICES.md`.
- `web`: rules for the content of a dashboard, the choice of a chart for ranking, rate, volume, count per period and steps, and rules for series colours (ideas from OpenUI, rewritten).
- `web`: an audit can end with up to three optional upgrades (micro animation, micro transition, liquid glass), kept apart from the defects, each with the sentence to say to get it. Nothing is applied without a request.
- `deck`: reference `narrated.md` for a deck with speech, highlight and a presenter window. Guidance only, no command.

### Changed
- Bundle version 4.2.0.

### Fixed
- `liquid-glass`: `liquid-glass.css` no longer replaces the `color-scheme` that the page sets.

### Not checked
- The new interactions ran in Chromium only: no Safari, no Firefox, no phone.
- The new texts, trigger cases and the optional upgrades of an audit with a real model. No narrated deck was built.

## [4.1.0] - 2026-12-24

### Added
- `web`: every web interface has a light and a dark theme with a switch of three positions (auto, light, dark). Auto follows the sun when the page gives its place (`data-lat`, `data-lon` on `<html>`), otherwise the operating system. Not for slides or print.
- `web`: pages keep their own colours under Dark Reader (default mode) and Chromium's automatic dark mode.
- `web`: `examples/prose.css`, a style sheet for running text (paragraph, quote, line break, list, rule line), and a sample article in Vietnamese, English and Japanese.

### Changed
- **The switch has new markup**: radio buttons in `[data-q-theme-switch]` instead of `<select id="theme-select">`. `theme.js` sets `data-theme` and `data-theme-pref`, and stores only `light` or `dark` under `qwd-theme`; auto stores nothing, and an old value `system` counts as auto. The script must stand in `<head>` before the style sheets, without `defer` or `type="module"`.
- `web`: running text has its own line height, 1.65 and 1.7 for Vietnamese and Japanese; interface text stays at 1.5.
- `web`: the frame is 1,760 px wide, 2,360 px from 2,200 px (before 1,440 px); landing pages 1,280 px, then 1,440 px and 1,680 px. Wide screens get more regions. Phones get a shorter header and two short KPI cards in a row.
- A slide file or paper page of `deck` or `print` does not bring `q-lang:html`: those are rules for web pages.
- `liquid-glass`: `cursorLight` of the React component is off by default.
- Bundle version 4.1.0.

### Removed
- `web`: the card effect with a light under the mouse, and its token `--q-spotlight`.

### Not checked
- Safari, Firefox, Samsung Internet, real phones, a real screen reader; Dark Reader in the modes filter and static; other extensions that darken pages.
- The type check of the React component of `liquid-glass` was not repeated after its default changed. Japanese text was seen with a Linux font only.

## [4.0.0] - 2026-12-22

### Added
- Skill `chart`: pie, donut and Gantt charts as SVG; numbers follow the language (Vietnamese `1.234,5`, English and Japanese `1,234.5`).
- Skill `diagram`: new type `er` (tables and their relations); a description in words in every SVG and Mermaid figure; a clear answer for class, Gantt, C4 and mind-map requests.
- Skill `web`: a direction pass before the code of a new screen, eight default looks to avoid, a WCAG 2.2 AA test table by criterion number.
- `q design report-check` and `deck-check`: rule **P08** (FAIL) for text that starts outside the PDF page or its clip box; an id used twice in one file; Japanese text drawn with a Chinese or Korean font; images that print soft; colour pairs of a deck below the contrast limit.
- `q design ui-lint`: 28 rules instead of 25 (new: page language, control labels, click handlers on non-interactive elements).
- PDFs from `print` and `deck` have bookmarks made from the headings.
- `skills/deck/assets/contrast.json`: the colour pairs of the slide template, ready for `q design contrast-gate`.

### Changed
- **[BREAKING]** Skill `chart` reads CSV and writes SVG only. Excel files are refused and native Excel charts are no longer made: save the sheet as CSV UTF-8 first.
- **[BREAKING]** The Python scripts are now `q design …` commands and `q setup plugin design`. Python is not needed. `q` comes with `q-core`; without it the skills say what to check by hand. Old and new names: `UPGRADING.en.md` at the repository root.
- Skills pre-approve only read-only commands.
- Templates of `print` and `deck`: the page language chooses font, line height and line breaking, also in page headers and footers. The summary box has a tinted background instead of a side stripe. Code keeps its monospace font, and a wide image stays inside the text width.
- Deck template: numbers only on steps in order, plain dots on points; darker accent colour; readable secondary text on dark slides.
- Skill `web`: browser support checked against MDN data on 2026-12-22; Vietnamese line heights in the starter tokens; examples without eyebrow labels.
- Skill `extract`: token file in the Design Tokens Community Group format 2025.10; contrast through `q design contrast-gate`; points to `/q-design:web` as the next step.
- Skill `liquid-glass`: the React path was type-checked, built and run in headless Chromium, so it is no longer marked experimental. The sample page no longer covers the slide control.
- Bundle version 4.0.0.

### Removed
- The hook of the plugin and its `hooks/` folder; the router of `q-core` speaks for it.

### Not checked
- PDF was tried with Chromium on Linux; Edge on Windows only with an earlier version.
- `liquid-glass`: Safari, Firefox and real devices.
- P08 measures where a text run starts, not its width.

## [3.1.0] - 2026-12-16

### Added
- Skill `liquid-glass`, only on request: a liquid glass look for floating controls, with a solid fallback for missing `backdrop-filter`, reduced transparency, more contrast and forced colours, and no movement under reduced motion. Path A (default): plain CSS and an optional SVG refraction script with a sample page (`assets/css/`), no package. Path B (experimental, not compiled or run): four React 19 + Tailwind CSS 4 components of Liquid Glass UI (MIT, Bilal Abdullah Gürşen) with their engine, included unchanged (`assets/react/`); other components only after the user agrees to an install. Not affiliated with Apple.
- Tests `tests/test_liquid_glass.py`, red proof `tests/red_proof_liquid_glass.py`, trigger cases `evals/liquid-glass.triggers.json`; `evals/web.triggers.json` gains a frosted-glass case and a liquid-glass case per language.

### Changed
- Bundle version 3.1.0.
- Skill `web` may suggest `liquid-glass` once, in one sentence, on landing pages, cards over images and floating bars; it never applies it. `references/glass.md` points to the new skill.
- Skill `deck`: shorter description, same meaning.
- READMEs of `web` and `print` name the common project file `.qkit.json` (before: `.ai-skills.json`), the 3.1.0 zip names and `q-design` in the portable command.
- `THIRD-PARTY-NOTICES.md`: Liquid Glass UI and apple-design-skill with licence texts, the works named inside the included files with their MIT texts, a trademark note.

### Fixed
- `setup/install.py --rollback`: a file you changed after the install is first copied to `backup/<stamp>/changed-after/`, then restored. Before, the change was lost without a message.

## [3.0.1] - 2026-12-15

### Changed
- Bundle version 3.0.1 (first Q Kit release; 3.0.0 was not released).
- Eye tests (greyscale, blur) and a named review pass in web / deck / print; heading spacing and two-of-three hierarchy rule; overlay for text on images; red / green never the only difference in charts.
- Shared copies: `hooks/run-hook.sh` (Go-first block, active only next to q-core's `go/bin/q.exe`) and `lib/aiskills/` (`gorouter.py`, `auto.py go-verify`, Go line of doctor's `router` step).
- `setup/rename-map.json`: 3.0 skill rows carry `folder` (the real folder-install folder); `setup/migrate.py`: version 1 redirects name the 3.0 skill (plugin route `/q-<plugin>:<skill>`, folder route the real folder).

## [3.0.0] - not released (ships as 3.0.1)

### Added
- Skill `deck`: 16:9 slide decks as one self-contained HTML file (`templates/deck.html`: title, section, points, stats, compare, steps, closing; speaker notes that never print) printed one slide per page to PDF with the installed Edge / Chrome. `scripts/deck_check.py` checks the HTML and the PDF (rules D01–D15, D21, D22; P01–P07 of the print skill); `scripts/deck_pdf.py` measures every slide in the browser (D20 overflow), prints offline and checks the PDF; exit 3 when no browser prints here, exit 4 on a network load or code. Both scripts load `report_check.py` and `html_to_pdf.py` of the print skill by path (folder `print`, else `report`). Tests `tests/test_deck.py`, red proof `tests/red_proof_deck.py`, trigger cases `evals/deck.triggers.json`.

## [2.4.0] - 2026-12-11

### Added
- Quality gates in three tiers (must / waivable with a written reason / advice) for `report` and `web`: the report rules table has a tier column; web gates get IDs W1–W8, E1–E6, L1–L6; old names "Effects gate n" / "Landing gate n" stay as aliases until 2.5.0. `tests/test_gate_tiers.py` keeps the tables and `report_check.py` in step.
- Skill `report`: fixed part order per report type and a meta block (`report-structure.md`); status symbols always with a word; closed class set for the HTML templates. `report_check.py` rules H13–H17 and waivers (`<meta name="report-check-waive">`, reason of at least 10 characters).
- Skill `web`: `scripts/render_check.py` renders a local HTML file at 375 / 768 / 1280 px and reports horizontal overflow (R01) and script or resource errors (R02); standard library, offline, local files only.
- Skill `web`: `ui_lint.py` gains QL23 (hard-coded colour when tokens exist), QL24 (`100vw` overflow), QL25 (`:hover` without `:focus-visible`); 25 rules.
- Skill `web`: anti-patterns AP-19–AP-39 and a product-swap test; UI audit gains a redesign contract and a fresh-context reviewer (FULL QA only).
- Skill `web`: motion limits by element type; CJK and Vietnamese UI text; edge-case matrix per component; colour as background + text pairs; `oklch()`, `light-dark()`, `:has()`, `content-visibility` with fallbacks; a supported-browser policy line.
- Skill `chart`: choose the form first, one accent per chart, a stat tile holds only the number.

### Changed
- Version 2.4.0, the bundle version (`.claude-plugin/marketplace.json`).
- Report templates `report.html` and `one-page.html`: meta block, `data-part` marks, symbols with words, no inline style.

### Known limits
- `render_check.py` and `html_to_pdf.py` need a headless Edge / Chrome that renders; where the browser prints nothing, the browser tests are skipped and `render_check.py` exits 3 with one line (it probes the browser once; no false `FAIL R03`).

## [2.3.1] - 2026-12-10

### Added
- Skill `diagram`: optional node key `tone` (`blue`, `green`, `purple`, `amber`, `rose`, `teal`) colours a node in SVG, draw.io and Mermaid flow / block / state output; an unknown tone is error S03. Without `tone` the output is byte for byte the same as 2.3.0. `references/spec.md` gives one tone per plugin.

### Changed
- Version 2.3.1, the bundle version (`.claude-plugin/marketplace.json`).
- README (VI / EN) rewritten to the plugin template `tools/templates/readme/`: plugin card, examples, how it works inside, parts, install / check / uninstall. Text that did not fit in 12 KB moved, unchanged in meaning, to `docs/details.md` / `docs/details.en.md`; figures in `docs/img/` (spec `.json` next to each SVG). Links to the automatic reminders point to `docs/guide/auto.md` of the repository.
- `tests/test_skill_structure.py`: the README test follows the new template (headings 🪪, 🔬, ✅; at most 12 KB) instead of the old "Part 1" heading.
- No other change in the skills, scripts or hooks.

## [2.3.0] - 2026-12-09

### Added
- Hook `auto.py` (SessionStart, UserPromptSubmit, PostToolUse, PostToolUseFailure on Bash): at most one short reminder line per turn that names the right `/<plugin>:<skill>`. Nine items, one switch each; the smallest number wins. Silent for sub-agents, when the plugin or file an item needs is missing, on any error, and after 2 seconds. Never blocks, never uses the network, never stores a prompt. Switch files `ai-skills.auto.json` (user and project; "off" wins); state under `AI_SKILLS_STATE_DIR` or `~/.claude/ai-skills/state`. A chat request such as "auto status" shows or changes the switches; `lib/aiskills/auto.py status|on|off` does the same.
- Design chain (`auto_chain.py`, `auto.chain.json`): a design request opens a 10-step chain; the reminder line names the next step whose plugin is installed and skips the rest. Compact keeps the chain, `/clear` ends it.
- `doctor.py`: checks D5 and D6 and group `auto` (the switch files, the hook entries of `hooks.json`); group `rename` prints old → new skill names.
- `docs/maintainers/COMMON-RULES.md` and `tools/rules_check.py` (run by `check.py`; `--strict` with `--release`): one standard sentence for each common rule of the skills.

### Changed
- Version 2.3.0, the bundle version.
- Skills `web`, `report`, `chart`, `diagram` use the standard sentences of `COMMON-RULES.md`; descriptions unchanged.
- No skill renamed in this plugin.

## [2.2.1] - 2026-12-09

### Added
- `lib/aiskills/doctor.py` (shared): new check group `dup` reports one thing at work twice. D1: an old version 1 skill that is not a redirect (redirect skills give one INFO line that suggests `migrate.py --drop-redirects`); D2: the plugin is enabled and its skill folders are also copied into the project; D3: an old hook in `.claude/hooks/` or in a command of `.claude/settings.json`; D4: a hook script of an enabled plugin also called from `.claude/settings.json`. `lib/aiskills/couplings.json` lists the hook scripts of each plugin for this check.

### Changed
- Version 2.2.1, the bundle version (`.claude-plugin/marketplace.json`).
- Line endings: every text file now uses LF (`lib/aiskills/installer_core.py` had CRLF); `MANIFEST.json` rebuilt.
- Upgrade routes from version 1, 2.0.0, 2.1.0 and 2.2.0 are tested (`tools/tests/test_upgrade_paths.py`) and described in `UPGRADING.md` at the repository root.

### Fixed
- `setup/migrate.py` (shared): the report of a package that moves to a plugin (route `plugin`, `writing-style`) now ends with "Install the <package> plugin in Claude Code (/plugin install) after this step"; before, it said there was nothing to do and the project was left without the skill.

## [2.2.0] - 2026-12-09

### Added
- Skill `chart` (`/design:chart`; folder install `/design-chart`): one chart from a CSV or Excel file, with the numbers taken only from the file. Types: bar, line, stacked, compare (before / after) and kpi (against a target) as static SVG; pie and Gantt as a native Excel chart. SVG is the default and needs nothing beyond the standard library (it is drawn by `svg_chart.py` of the `report` skill). A native Excel chart (`--out x.xlsx`) is made only when `openpyxl` is already installed; without it the script says so on its first line and writes the SVG instead (pie and Gantt stop with exit 3). Nothing is installed or downloaded. An empty or non-numeric cell stops the script with its row number; every chart carries a source note. Tests: `tests/test_chart.py` on fake data in `evals/data/`; trigger cases in `evals/chart.triggers.json`, Vietnamese, English and Japanese, with cases close to `report` and `web`.
- Skill `diagram` (`/design:diagram`; folder install `/design-diagram`): one diagram from a small JSON spec that Claude writes; `scripts/diagram.py` lays it out, checks it and writes the files, using the standard library only. Types: flow, block (with groups), sequence and state; at most 9 nodes and 12 edges per diagram. Outputs, chosen by the `--out` extension and sharing one layout: `.svg` (fonts Segoe UI / Yu Gothic UI), `.drawio` (same positions, for design documents), `.md` (one Mermaid block for Markdown files) and `.mmd`. A label is at most 40 characters and 2 lines; longer content goes into `items`, drawn as a list in the node. Before writing, the layout is checked for overlapping nodes, edges over nodes, overlapping labels and edges sharing a line; any problem stops the script with a rule code and a fix, and nothing is written. Summary first (at most 40 lines), `--json`, `--dry-run`, `--example <type>`; exit 0 / 1 (spec or layout problem) / 2 (usage). Tests: `tests/test_diagram.py` (rules red then green, broken copies of the script caught); trigger cases in `evals/diagram.triggers.json`.

### Changed
- `diagram` description adds the words flowchart and README.
- `THIRD-PARTY-NOTICES.md`: the licences of archify and diagram-design are now read from the LICENSE / NOTICE files of the studied copies.
- README (VI / EN) rewritten for 2.2.0.
- Each plugin zip now carries the repository `LICENSE` (Apache 2.0) at its top folder.

### Fixed
- Uninstall removes the plugin block from `CLAUDE.md` without leaving a spare blank line (shared installer core).

## [2.1.0] - unreleased

### Changed
- The installer also tries `$AI_SKILLS_PYTHON` (an absolute path to an existing file) after the command the project already uses, before `python`, `python3` and `py -3`.

### Added
- Portable package `ai-skills-v2.1.0-portable.zip` (Windows x64): the official embeddable Python 3.12 from python.org (SQLite FTS5), the 4 plugin zips and `install-all.cmd` (all plugins or some, dry run first); nothing to install, no admin rights. It replaces the per-plugin `<plugin>-v2.1.0-portable.zip` of the first 2.1.0 build. See the root README.

### Fixed
- Installer: an update that changes no installed file (a new version with the same files) now writes the install record with the new version and reports it (`<state folder>/install-record.json: version <old> -> <new>`); before, the record kept naming the old version.

## [2.0.0] - unreleased

### Changed
- Breaking: the v1 bundle `webdesign-skill-bundle` becomes the plugin `design` of the `ai-skills` marketplace. The skill `q-webdesign` is now the skill `web` of that plugin: `/design:web` after a plugin install, `/design-web` after a folder install (`setup/install.py` writes the folder name into the `name` line of the installed `SKILL.md`). Skill, hook and document names follow the v2 naming rules.
- The plugin is a group of design skills, each called on its own (`/design:<skill>`) and loading only its own files; this release has `web` and `report`.
- The CSS class prefix `q-fx-*` and the custom properties `--q-*` in `tokens/`, `examples/` and `references/` stay unchanged: they are names in your own code, not the skill name.
- `SKILL.md`: English body of 6.1 KB (was 7.8 KB); frontmatter description in Vietnamese, English and Japanese keywords (442 characters); the mode table lists what to read first and what to read next.
- Script commands now work from the project root: `python "<skill dir>/scripts/ui_lint.py" PATH` (and `contrast_gate.py`), where `<skill dir>` is the "Base directory" Claude Code shows when the skill loads, instead of paths relative to the skill folder; no install-time rewriting of the Python command.
- Reference files over 8 KB were split: `effects-catalog.md` into `effects-catalog.md`, `effects-components.md`, `effects-landing.md`; `screens-devices.md` into `screens-devices.md`, `screens-landing.md`. `references/worked-examples/sample-app.md` is now `references/worked-sample-app.md` (references stay one level deep).
- `references/source-findings.md` is a short provenance note; references to the unpublished study material (file paths, packages, route ids) were removed from the references and patterns.
- Landing example and reference: section ids and labels use neutral wording (`reviews`, `user quotes`, `partner logos`); no behaviour change.
- README in two languages (`README.md` Vietnamese, `README.en.md` English), each with a quick part and a details part. Limits moved to `docs/limitations.md`; idea sources to `THIRD-PARTY-NOTICES.md` in the plugin folder.

### Added
- Skill `report` (`/design:report`; folder install `/design-report`): design and check of printed reports. Report types (one-page, status, technical, data), page set-up and print CSS, tables and numbers, static charts, quality gates; two self-contained HTML templates (`report.html`, `one-page.html`); print tokens `tokens/report-tokens.json` that reuse the light palette of `web`. Output formats: HTML and PDF.
- `skills/report/scripts/html_to_pdf.py`: prints a local HTML file to PDF with the Edge, Chrome or Chromium already installed (headless, throw-away profile, no download); exit 3 when no browser is found.
- `skills/report/scripts/report_check.py`: structure check of HTML (rules H01–H12) and PDF (P01–P07: pages, language, title, embedded fonts, tagging, missing glyphs); FAIL / CHECK lines, exit 1 on FAIL.
- `skills/report/scripts/svg_chart.py`: bar, grouped bar, line and stacked-bar charts as static SVG from CSV; numbers only from the file, line number on a bad cell, source note on every chart.
- `tests/test_report.py` (structure, token sync with `web`, every checker rule, chart script, PDF export when a browser is present) and `tests/report_triggers.json` (activation prompts in Vietnamese, English and Japanese for a manual run).
- `tests/test_ui_lint.py`: every rule QL01–QL22 with a minimal failing input, options and exit codes, the shipped examples and tokens as a clean case, `contrast_gate.py` smoke, and a red proof (broken copies of `ui_lint.py` must be caught).
- `setup/install.py` and `tests/test_install.py`: folder install on the shared installer core (dry run, apply, uninstall, rollback, adopt). Installer messages come from the string tables `i18n/vi.json`, `en.json`, `ja.json` and the core tables.

### Removed
- `LIMITATIONS.md`, `TODO.md`, `SECURITY.md` of the v1 bundle (limits are in `docs/limitations.md`; security notes are in the README, section "Safety"), `install.py` of v1 (replaced by `setup/install.py`), the per-bundle `tools/` copies (the repository `tools/` replace them), the `--personal` option (use the plugin install).
- The shared word-list scanner is no longer part of the plugin; the repository `tools/scan_terms.py` does that job.

### Migration
- Old names and their new names: `setup/rename-map.json` (rows with package `design` or `*`).
- Old skill names keep working through redirect skills created by the migrate step, until 3.0.0.
