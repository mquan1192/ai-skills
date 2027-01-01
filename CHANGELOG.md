# Changelog — Q Kit

Q Kit is the name of the set from 3.0.0; up to 2.4.0 it was called ai-skills. One section per release of the whole set, newest first; dates in ISO form (YYYY-MM-DD). The details of each plugin are in its own CHANGELOG: [`q-kb`](plugins/q-kb/CHANGELOG.md) · [`q-flow`](plugins/q-flow/CHANGELOG.md) · [`q-write`](plugins/q-write/CHANGELOG.md) · [`q-design`](plugins/q-design/CHANGELOG.md) · [`q-review`](plugins/q-review/CHANGELOG.md) · [`q-code`](plugins/q-code/CHANGELOG.md) · [`q-core`](plugins/q-core/CHANGELOG.md) · [`q-lab`](plugins/q-lab/CHANGELOG.md) · [`q-motion`](plugins/q-motion/CHANGELOG.md) · [`q-video`](plugins/q-video/CHANGELOG.md) · [`q-research`](plugins/q-research/CHANGELOG.md) · [`q-lang`](plugins/q-lang/CHANGELOG.md) · [`q-stack`](plugins/q-stack/CHANGELOG.md). Every plugin carries the bundle version (`.claude-plugin/marketplace.json`); `qdev version-check` checks that this file starts with it too. Sections up to 2.4.0 keep the names of their time.

## [Unreleased]

### Added

| Where | Main points |
|---|---|
| `q-write` | **`/q-write:transcribe`**: from a recording or a video (Vietnamese, Japanese, English, also mixed) to a checked transcript, with a speech engine that is installed on your machine. The sound goes to no service. Whole folders, and a stopped run goes on where it was. The router brings it by word |
| `q-write` | `q write transcript-check`: loops, text over silence, sound without text, wrong times, mixed speakers; `batch` lists the recordings that still need work, `quotes` looks up the quotes of a text in the transcript |
| `q-flow` | **`/q-flow:plan`** (typed): a project plan (WBS, effort with a range, dates) and the weekly table of issues and risks (課題管理表), as CSV files |
| `q-flow` | `q flow plan-check`: loops, dates against links, totals, load of each person, holidays from a file, deadline; prints the critical path and the end date. `q flow raid-check` compares the issue table with last week's |
| `q-review` | `q review doc-scan` compares the numbers of a document with each other: one label with two numbers (DS13), a percentage or a product that does not follow (DS14), the same digits with another unit (DS15) |
| `q-design` | **`render-check` measures the contrast of the shown text** in the light and the dark theme (R04) and finds controls without a name (R05): a page that passed may now exit 1. `--full` adds the Tab key (R06), text at 150 % (R07) and Firefox when it is installed |
| `q-design` | `q design shot PAGE.html --before OLD.html` (or two `.png`) compares before and after: share of changed pixels, the regions, one picture |
| `q-lab` | `q lab score-pair OLD.jsonl NEW.jsonl` compares two runs of one evaluation case by case, with an exact paired test and a plain verdict, also "not enough cases to tell" |

### Fixed

| Where | Main points |
|---|---|
| `q-write` | `q write report-lint` no longer reports `1.200 triệu` as English notation (R05) |
| `q-stack`, `q-lang` | `backend` and `sql` say in which order a PostgreSQL constraint is added with `NOT VALID`, and from which step a rollback is not safe |

## [4.3.0] - 2027-01-01

`q kb` now also reads your code: `q kb brief` says who uses a function, which tests cover it and what the KB decided about it, and the code skills ask it before and after an edit. All skills were reviewed: diagrams, charts, slides and printed reports are easier to read, the checks find more real faults and fewer false ones, and there is a skill for writing and judging tests. Web pages, slides and print templates tell dark-mode extensions to leave their colours alone.

**Three skills were merged into others and their old names no longer work:** `/q-review:independent` is `/q-review:code light`, `/q-research:docs` is `/q-research:web docs`, `/q-research:brief` is `/q-research:compare brief`. `q-lang` and `q-stack` are now on in a new install; in an older one, switch them on once. [UPGRADING.en.md](UPGRADING.en.md), section "From 4.2.0 to 4.3.0", lists what to look at.

### Added

| Where | Main points |
|---|---|
| [`q-design`](plugins/q-design/README.en.md) | `web`: `q design ui-lint` has 31 rules instead of 28. New: a page with a dark theme but without the colour lock (QL29), `color-scheme` without `only` (QL30), a theme script that is deferred or stands after the content (QL31) |
| `q-design` | `web`: a demo page for the 30 small interactions, with replay, simulated failures and the words a screen reader gets |
| `q-design` | `web`: the colour pairs of the dashboard sample as ready input for `q design contrast-gate` |
| `q-design` | `deck`, `print`: the templates carry the colour lock. They have no theme switch |
| `q-design` | `liquid-glass`: the sample page has the colour lock and the switch auto / light / dark |
| [`q-lang`](plugins/q-lang/README.en.md) | `html`: rule `HTML-CORE-07`, the colour lock of a page with its own light and dark theme, with a scan. The rule packs now hold 473 rules for 15 languages |
| [`q-stack`](plugins/q-stack/README.en.md) | `frontend`: a working rule on the colour lock |
| [`q-kb`](plugins/q-kb/README.en.md) | **`q kb brief <file, folder/ or name>`: who uses it, its tests, the KB pages about it (decisions and risks first) and the interfaces that hold it to its signature.** `--diff [--base X]` does it for every function that a change touches |
| `q-kb` | **`q kb overview` (beta): one offline page to understand a whole project**: a map of its parts and who uses whom, flows, a reading route, and the code without a page. Ask Claude for a "project map page" |
| `q-kb` | The index holds functions, types, comments and calls of C / C++, C#, Rust, Go, Java, Kotlin, PHP, Python, TypeScript / JavaScript and PowerShell; `q kb search` answers with `code:` lines too. No compiler, no network. `"skip_code_index": true` in `.qkb/config.json` leaves it out |
| `q-kb` | Hidden lines `kb-ask` (questions that a section answers) and `kb-words` (other names) make a section easier to find. `/q-kb:update` writes them for new pages, `/q-kb:update asks` for older ones |
| `q-kb` | `q kb stamp` notes the hash of every source that a page cites; `q kb verify` then tells which source moved, changed or is gone. `q kb pending` lists the code folders without a page, the most used first |
| [`q-core`](plugins/q-core/README.en.md) | Reminder item 13, `kb-code`: when Claude opens a code file that a decision, a risk or many files depend on, one line names `q kb brief`; once per file, at most three files per context. `q auto off kb-code` switches it off |
| [`q-code`](plugins/q-code/README.en.md), [`q-review`](plugins/q-review/README.en.md) | `change`, `debug`, `rust`, `port` and the review skill `code` use `q kb brief` when the project has a `.qkb/` folder: before an edit to see what it touches, after it to check every user |
| `q-code` | `test` (beta): writes tests for code that exists, judges whether a suite can be trusted, derives test cases from a specification, repairs flaky or slow tests. The router brings it when a request is about writing or judging tests; it adds nothing to the start of a session |
| `q-code` | `q code mutate`: changes the code one spot at a time in a copy of the project, runs the tests and lists the changes they did not notice. Flaky tests and changes that do not compile are told apart. 12 languages, no library, no network |
| `q-kb` | `q kb verify --links` lists file names in backticks that lead to no file under `backtick_paths`: information only |
| Install | `q setup` and `install-cli.ps1` accept 4.2.0 as the installed version |
| [`q-write`](plugins/q-write/README.en.md) | `present talk`: the words of an oral report, an opening or a closing, with or without slides, fitted to the time. `present questions`: the questions to expect, with answers from the sources |
| `q-write` | `report brief`: a one-page report. `edit short`: a new passage of a given length from notes or data |
| `q-write` | `q write length-check`: length and speaking time of a text, and what cannot be said as written |
| `q-core` | **`CLAUDE.md` block.** `q setup` writes at most 400 characters into the project's `CLAUDE.md`: Claude opens the Q Kit skill that fits the task, also after a process skill of another set, and does small, clear work at once. Only skills of plugins that are on are named (`change`, `debug`, `web`, `deck`). Alone: `q setup plugin core --target <project> --apply`; out again with `--uninstall`; `--no-claude-md` leaves it out of `q setup apply` |
| `q-core` | `/q-core:learn` (typed): remembers how you work. It shows what you had to say more than once and writes the lines you agree to; `export` and `merge` carry them to another machine as a file. [Guide](docs/guide/learn.en.md) |
| `q-code`, `q-video`, `q-motion` | `/q-code:script`, `/q-video:subtitle` and `/q-motion:gsap` also come by themselves: when a `.sh`, `.ps1`, `.bat` or `.cmd` file is named in the prompt or edited, with a `.srt` or `.vtt` file, and with a file that uses GSAP. Typing them works as before |
| [`q-flow`](plugins/q-flow/README.en.md) | `q flow review start` and `q flow review done`: one command for each side of the independent review of a card. A small card takes 5 commands instead of 10; every check still runs |
| [`q-review`](plugins/q-review/README.en.md) | `/q-review:code light`: one fresh reviewer, the findings in chat, no report file. A small change takes this level by itself |
| `q-write` | `q write fact-check` and `translate-check` read `.docx` directly, tables included |
| `q-write` | `q write translate-check` reports paragraphs missing in a section (T11), one lost paragraph too, in all six directions between Vietnamese, Japanese and English (a short one beside a long one can go unseen), and table cells empty that the source fills (T12) |
| `q-write` | `q write mail-lint` reports a weekday that does not fit its date (M13), in Vietnamese, Japanese and English |
| `q-write` | `q write glossary-check extract` finds kanji compounds and repeated Vietnamese phrases, most frequent first, 30 at most (`--limit`) |
| `q-kb` | **Documents a project has can be used as they are.** The setup finds folders such as `docs/`, `wiki/`, `adr/`, `tài liệu/` and `資料/` and lets the index and `/q-kb:search` read them where they are (`--docs direct`, recommended, the default of a new setup). `--docs kb` is the other way: `/q-kb:update` writes KB pages from them. An existing setup changes only when you give `--docs` |
| `q-kb` | `q kb changes` lists sources that no KB page took in yet |
| `q-design` | `print`: `q design report-check` finds a total row that is not the sum of its column (H19, a CHECK) and fails when a sentence of the template is still in the report (H21) |
| `q-design` | `print`, `deck`: P11 (a CHECK) names a font whose characters some PDF readers cannot copy |
| `q-design` | `extract` works with Playwright itself when `playwright-cli` is not installed |
| `q-design` | **`q design shot FILE`** takes a PNG of a local HTML page, a deck or an SVG with the installed browser, offline: Claude looks at what it made instead of guessing |
| `q-design` | **`deck-pdf` sees more than overflow**: text too small inside a scaled figure (D24), low contrast (D25), a block over text (D26), a nearly empty slide (D27) |
| `q-design` | `chart`: `--highlight` one bar with the rest grey, `--drop-total`, `--hide-title`, `--width-mm` / `--height-mm`, `--tokens`, `--decimal-comma`; CSV files with semicolons, tabs, a BOM, decimal commas and thousands separators, with a `NOTE` whenever a number could mean two values |

### Changed

| Where | Main points |
|---|---|
| `q-design` | **`liquid-glass`: the glass follows the `color-scheme` of the page, no longer the device.** A page that turns dark only by `prefers-color-scheme` must set `color-scheme: only light` on `:root`, and `only dark` inside the media query |
| `q-kb` | **An index from before 4.3.0 can show `STALE` once, with `link_rules_old: true` or `code_index_old: true`.** One `q kb update` is enough, no `build`; proposals, reviews and history stay. The index grows by the code it now holds |
| `q-kb` | More file endings are read as code: `.java`, `.kt`, `.kts`, `.php`, `.cjs`, `.mjs`, `.mts`, `.cts`, `.ipp`, `.ps1`, `.psm1`, `.pyw` |
| `q-kb` | The page of `q kb export --kind html` is new: light and dark theme with a switch, one language per page (Vietnamese, English or Japanese, from the `language` of the project), a phone layout, arrow keys, and an address for each node |
| `q-design` | `web`: all effects use one motion scale (120 / 180 / 280 / 420 ms). A dialog opens in 280 ms instead of 350, a drawer in 280 instead of 450 |
| `q-design` | `web`: the chart of the dashboard sample has a scale, dates, a unit and the last value; on a phone the table keeps its action column in view |
| `q-lang` | `html`: `HTML-LOAD-03` and its scan leave out the script that sets the theme before the first paint |
| Maintainers | The repository has its own `q kb` settings, so its documents and its Rust code can be searched. The privacy scan and the packages leave out the index, which Git ignores |
| `q-core` | A request to write tests for a file such as `humanize.py` no longer gets the reminder of `/q-write:edit` |
| Icon | A new icon (tool box with a spark, golden Q, sky blue) replaces the old one in `docs/img/brand/`, under new file names, and stands on the cover picture of the READMEs |
| Whole set | 13 plugins, 71 skills (4.2.0: 72): two new skills, three merged into others; the cap stays 72. The always-loaded descriptions went from 5,175 to 5,189 characters. Bundle version 4.3.0 |
| `q-write` | `edit`, `report` and `digest` write an enumeration as a list, a heading as the short gist of its part, and may open a line with ➞ (conclusion, inference) or ※ (note) |
| [`q-design`](plugins/q-design/README.en.md) | `liquid-glass` is no longer listed in every session: the router brings it when you name the effect, or type `/q-design:liquid-glass` |
| [`q-core`](plugins/q-core/README.en.md) | The reminder for writing requests knows spoken reports, likely questions and short passages |
| Install | **`q-lang` and `q-stack` are on by default.** They add nothing to a session until a file of their kind is at hand. One that is installed and off stays off, and older versions installed it off: `claude plugin enable q-lang@qkit`, the same for `q-stack` |
| `q-review` | **`/q-review:independent` is now `/q-review:code light`** (one skill fewer). `q core doctor` names the new command |
| `q-review` | **The three report checks compare the verdict line with the findings**: `PASS` with a Major finding, no verdict line, an unknown status or an empty report is a FAIL. A Critical or Major finding outside the table counts too |
| `q-flow` | **A `PASS` of a card needs a report that supports it**: a report that says FAIL, holds an item "Not met" or an open Critical or Major finding, or names no `file:line`, is refused, and the message names the line |
| `q-flow` | `scope-check` counts the files that git ignores in one line instead of listing them; `--ignored` lists them |
| [`q-research`](plugins/q-research/README.en.md) | Two skills instead of four: `web` finds (mode `docs` for documents and libraries), `compare` decides (mode `brief` for the one-page brief). `/q-research:docs` and `/q-research:brief` are gone: type `/q-research:web docs` and `/q-research:compare brief` |
| `q-kb` | `search` still uses an old index and reads only the changed files directly; before, it read every file |
| `q-design` | `chart`: long names wrap, bars turn horizontal when names still do not fit (`--horizontal` now works), dates are thinned out, line names are spread; a `CHECK` line names what still overlaps. All bad cells are listed in one run |
| `q-design` | **`diagram`: a flow keeps its main path in one straight column**, short exits beside it, and fits one A4 page: 14 steps are half as high as before. `role` says who does a step; a `print` line gives the text size on A4, with advice that fits the drawing |
| `q-design` | `diagram`: flows take 24 nodes and 36 edges, ER diagrams 16 and 24; a block diagram that does not fit is tried in 40 other orders |
| `q-design` | `chart`: names of horizontal bars get up to half of the width and break between words; a missing value says "no data" on its row |
| `q-design` | `chart`, `svg-chart`: the picture no longer prints the file name, the columns and the creation date; the source is what `--source` says, file and columns are in the metadata of the SVG |
| `q-design` | `web`: a dashboard puts what needs action (late, failed, waiting) before the charts, first of all on a phone |
| `q-design` | `print`: short columns of a table never wrap, class `text` gives the sentences the free width, long tables have lower rows; H20 (a CHECK) names a table that needs it |
| `q-design` | `print`, `deck`, `chart`: Liberation Sans stands before Segoe UI in the Latin font stack |
| `q-lab` | `new`: a skill whose irreversible step waits for an OK in the same run may be opened by Claude. A personal skill gets no test cases unless you ask |
| [`q-motion`](plugins/q-motion/README.en.md) | `gsap`: rules for what a pinned scroll scene shows: the subject drawn large, a visible change at each step |
| [`q-video`](plugins/q-video/README.en.md) | `cut` chooses the parts from a transcript with times and a goal, and lists the reason for each |
| `q-design` | `deck`: number cards of equal width, the unit on its own line, little content centred |

### Fixed

| Where | Main points |
|---|---|
| `q-kb` | `q kb brief` could miss users in other crates of a Rust workspace when a crate had a file `tests.rs` or a `tests` folder below `src`, and took `crate::` in `tests/<folder>/` or `src/bin/<name>/` for the library |
| `q-kb` | `q kb verify` no longer reports file names in backticks as broken links, and a KB without a real broken link passes. Only a link, or `supersedes:` in the front matter, can be broken |
| `q-design` | **`web`: in five of the small interactions (delete, delete with undo, press and hold, actions for chosen rows, command of an assistant) a failed action was shown as done.** A project that copied `micro-interactions.js` should take the new file |
| `q-design` | `web`: the small interactions keep the keyboard focus and announce what happened. The bar for unsaved changes also sees radio buttons |
| `q-design` | `web`: visible words are part of the name of the sidebar button and of the figure links; controls of the samples are at least 44 px high on touch screens; the placeholder text has enough contrast |
| `q-design` | `deck`: colours written in place are variables. The skill says that `render-check` is not a check of a deck |
| Documents | `q flow task decide --all`, how `q kb` finds the project from a subfolder, all accepted headers of a glossary table, and the sizes of the `SKILL.md` files |
| `q-core` | The router was silent for a message that Claude Code hands on from another chat. It now reads the words of the user that the message quotes, and nothing else of it |
| `q-core` | `q core help` showed only "Beta" for six skills and cut other descriptions in the middle of a thought |
| `q-core` | A call such as `db.sql(query)` or an address such as `bun.sh` in a prompt no longer counts as a file name |
| `q-core` | **Rollback keeps your `CLAUDE.md`.** `q setup rollback` put the whole file back and lost what was written in it after the install (it stayed only in the backup). It now takes out only the blocks of Q Kit |
| `q-review` | Report checks: file names with spaces, and Vietnamese and Japanese headings of "Not reviewed, with reason" |
| `q-flow` | `manifest --baseline` warns at once when no test is declared; `intake` right after it no longer asks to correct the zones; the `CLAUDE.md` block names the skill once |
| `q-write` | `q write fact-check --mode summary` no longer takes the time stamps and utterance numbers of a transcript for facts |
| `q-write` | `q write glossary-check apply` no longer reports an avoided word inside the right term (サーバ in サーバー) |
| `q-write` | `q write mail-lint` finds the closing line above a signature of more than three lines |
| `q-research` | `q research brief-check` knows natural headings such as "Tóm tắt và khuyến nghị", "未確認事項", "What we did not check", "Vì sao", "なぜ…" |
| `q-lab` | `import`: a foreign skill that sends `.env` or a key file out (curl, wget, nc, scp, rsync, `gh gist`, PowerShell, Python, JavaScript), also through a variable, now fails, also when the line stands in `SKILL.md`. An order in plain words to send such a file, or a copy of it that is pushed with git, is at least a REVIEW. Sentences that hide things from the user are found in Vietnamese and Japanese too |
| `q-kb` | `/q-kb:update` stopped with "nothing to do" when new documents were waiting: `q kb changes` compared only the files of the index |
| `q-kb` | The setup wrote English as the language of the KB pages whatever language was chosen. A new config takes the chosen one; existing configs stay |
| `q-design` | `extract` lost the colour variables of Tailwind 4 pages: rules inside `@layer`, `@media`, `@supports` and `@container` are read, and `:host` and `html` beside `:root` |
| `q-video` | `cut` refused a list that uses a part of the main clip again as its opening. That is a CHECK now, and the commands run |
| `q-video` | `cut`: `--final ./short.mp4` writes exactly there; the result always landed in the folder of the parts |
| `q-video` | `cut`: a time after the end of the clip is found before rendering (C08) |
| `q-design` | **`render-check` said `OK` at 375 px for pages that overflow on a phone**: the browser window is never narrower than 500 px. The page is now measured in a frame of exactly 375 px, or the line says it was not measured |
| `q-design` | `print`, `deck`: digits and hyphens of a PDF were unreadable for some PDF readers on Linux systems that give Inter for "Segoe UI" |
| `q-write`, `q-review` | A small `.docx`, `.pptx` or `.xlsx` made for it could use up the memory. Files over 50 MB of XML or 8 MB of text, with a DTD or with more than 128 namespaces in one part are refused |
| `q-core` | **`CLAUDE.md` and `AGENTS.md` can be one file.** `q setup apply` accepts links between `CLAUDE.md`, `AGENTS.md` and `.claude/CLAUDE.md`; rollback and uninstall leave the links as they are. Windows line endings and a byte order mark stay |
| `q-core` | The router reads only your own messages when several messages wake a session, and "add a link to bun.sh" is not about a shell script |
| `q-design` | `diagram` said "no overlap" while a line ran behind the label of another one. Labels look for more free spots; when none is left, the warning W05 names both lines |
| `q-design` | `print`: a table over several pages printed its grand total at the foot of every page. A report made from an older template needs `tfoot { display: table-row-group; }` in its CSS |
| `q-review` | `doc`: the finding on a wrong total (DS11) no longer hits a right total beside "of which" rows, an opening balance or a discount without its minus sign |
| `q-write` | `q write pptx-check` no longer reports the same amount in other scale words ("1.240 triệu", "12億4,000万") |
| `q-design` | `diagram` counts the crossings of the drawn lines; `deck-check` no longer counts the hidden words of an SVG |

### Not checked

- `q kb brief`: users marked `sure` were compared with a compiler or type checker for Go, Rust, Java, PHP, Python and TypeScript (96 to 100 of 100 right). Kotlin was compared too, but its users are marked `likely` at most: in five libraries 71 to 95 of 100 were right. C / C++, C# and PowerShell were not compared; `likely` at most as well. For Python about half of the real users are found, so search the text too. Calls through reflection, configuration or another repository are not seen.
- A question that only describes a function finds it among the first five `code:` lines in about 6 of 10 cases, so searching the text of the code stays necessary.
- macOS: nothing in this version was run there. Windows: on GitHub's machines only, not on a user's machine.
- The new and changed pages: in Chromium only, with its automatic dark mode forced on. Not in Safari or Firefox, not on a phone, not with a screen reader, not with the extension Dark Reader itself.
- **Whether the skills give better results: not shown.** In a blind comparison on 18 tasks, before the last repairs, answers with Q Kit scored 0.83 and answers without it 0.96; the seven code tasks were equal. The seven weakest tasks were repaired and measured again, one or two runs each: flowchart, print, video cut, chart, dashboard and scroll scene then scored 1.00 (without: 0.84 to 1.00), a new skill 0.93 (without: 1.00). Two new tasks, written by someone who did not know the repairs, gave 1.00 for a dashboard (without: 0.94) and 1.00 for a chart (without: 1.00). That is level, not better: the score varies by about 0.1, and the judge still slightly preferred the charts and the new skill made without the set. The other eleven tasks were not run again.
- The report checks read known wordings. A report that describes an open fault only in prose gets a warning at most, so read the report too.
- `q write translate-check`: one lost paragraph in a long section can go unseen from Vietnamese or English to Japanese (T11).
- `q write length-check`: the speaking rates (150 Vietnamese words, 130 English words, 300 Japanese characters a minute) are estimates.
- `q design diagram`: ER diagrams of more than about 4 tables are too small to read on an A4 page. draw.io files were not opened in draw.io itself.
- The router can still open `liquid-glass` for a message that refuses the effect or means something else of that name.
- `q lab import-source`: an order to send secrets that is spread over two sentences is not found; a harmless "send a request to https://…" can be reported.
- `q code mutate`: with real projects in Python, JavaScript, Go and Rust on Linux only, with small samples in C++, PHP and TypeScript too. On Windows only its own tests ran; with the other languages it was not tried.

## [4.2.0] - 2026-12-28

A task in `q-flow` can now be handed in for a check, edited, closed by the coordinating session, or ended with the verdict "fail". `q-design:web` gets small interactions and rules for dashboards, `q-code:rust` gets rules for raw pointers and FFI, and `q setup` and `q kb` handle more kinds of projects. There is nothing to migrate; [UPGRADING.en.md](UPGRADING.en.md), section "From 4.1.0 to 4.2.0", lists the few things to look at.

### Added

| Where | Main points |
|---|---|
| [`q-flow`](plugins/q-flow/README.en.md) | `q flow task submit` hands a task in for a check: new state `SUBMITTED`. The write set stays reserved, the lease stops and the worker is free for the next task. `q flow task resume` goes on with it; `done --check` or `close` ends it |
| `q-flow` | `q flow task edit` replaces the write set of a task that is not finished, with a reason; the old `TASK.json` stays in `history/` |
| `q-flow` | `q flow task close`: the coordinating session ends a released task as `DONE`. `q flow task done --verdict fail` ends a check task that found faults |
| `q-flow` | `q flow task token` prints the `TOKEN` again for the worker that holds the task. `q flow task decide --all accept` or `--all reject` gives one verdict to every open choice |
| `q-flow` | Config key `context.require_tokens` (default `false`): when `true`, `task claim` and `task takeover` take `--context unknown` only with `--reason` |
| [`q-design`](plugins/q-design/README.en.md) | `web`: small interactions for actions, forms, saving and the steps of an AI assistant, with style sheet and script, and a list of what an effect must undo when its element is removed (ideas only, rewritten) |
| `q-design` | `web`: rules for the content of a dashboard, the choice of a chart and series colours (ideas from OpenUI, rewritten) |
| `q-design` | `web`: an audit can end with up to three optional upgrades, kept apart from the defects. Nothing is applied without a request |
| `q-design` | `deck`: guidance for a deck with speech, highlight and a presenter window. No command |
| [`q-code`](plugins/q-code/README.en.md) | `rust`: 13 rules for raw pointers and FFI and one for lock order, with examples (ideas only, rewritten). The rule packs now hold 472 rules for 15 languages, 107 of them for Rust |
| `q-code` | `rust`: notes on retries, error replies, money, the order of settings, the end of a channel, and the error codes `E0506` and `E0793` |
| [`q-lang`](plugins/q-lang/README.en.md) | `typescript`: a reference for turning on `strict`, going up to 6.0, project references and the types of a package, and for TypeScript 7 next to typescript-eslint. No command |
| [`q-kb`](plugins/q-kb/README.en.md) | `skip_skills` in `kb.config.json`: skills that the folder install does not copy because the project has its own. `q doctor` and the line at session start respect it |
| Install | `q setup plan` and `q setup apply` take `--manager-folder <folder>` and hand it to the installer of `q-kb` (team mode: the project folder that gets the skill `kb-update`) |

### Changed

| Where | Main points |
|---|---|
| `q-flow` | **`TASK.json` is no longer written only once.** Its SHA-256 in `STATUS.md` changes with every `task edit`; a tool that compares it must expect that |
| `q-flow` | **`status.json` and `STATUS.md` can hold the new state value `SUBMITTED`.** Sessions that share one `.workflow/` should all have 4.2.0 before one of them uses `task submit` |
| `q-flow` | `--worker` and `--by` accept `/` in a label (for example `review/A`) |
| `q-kb` | `q kb` without `--root` in a subfolder uses the nearest parent folder with `.qkb/config.json` |
| `q-kb` | A glossary column named `VN` is read as Vietnamese. A project whose `.qkb/config.json` already lists `glossary_columns` adds the name itself |
| Doctor | `q doctor` counts a submitted task from the time it was handed in when it lists tasks waiting over 7 days. When `q` is not on the PATH of a plain shell, the row `qkb-cmd` is an INFO line, no longer a warning |
| Install | The log of `q setup plan` holds every line of the dry run of each package. Before, it kept the last 15 |
| Documents | The upgrade page says that the project switch for `skill-hint` counts per folder; the install page says what a matching SHA-256 shows and what it does not |
| Whole set | 13 plugins, 72 skills, as in 4.1.0. The always-loaded descriptions stay at 5,175 characters. Bundle version 4.2.0. No change in what the skills of `q-lab`, `q-write`, `q-motion`, `q-stack`, `q-review`, `q-research` and `q-video` do |

### Fixed

| Where | Main points |
|---|---|
| Install | `q setup` with `--way plugin`: the skill folders of a package whose plugin is not on stay in the project, and a warning names the package and `--enable`. Before, they went to the backup and the project had no copy of the skill. The recorded hooks of that package are still removed |
| Install | `q setup plan` also looks in `scripts/` and `tools/` for lines that still call an old Python script, and the log names the folders it has read |
| Install | `q setup` no longer lists the marks of the start program as files you added. The line for unsupported machines no longer names version 4.0 |
| Install | `q setup` and `install-cli.ps1` accept 4.1.0 as the installed version |
| Doctor | A file in `.claude/hooks/` that has the name of a version 1 hook but other content is the project's own hook: an INFO line, no longer a warning |
| `q-kb` | `q kb verify --links` keeps its counts when the answer is longer than the limit. Before, the whole `links` block was left out |
| `q-kb` | `q kb verify` no longer reports `varchar(255)`, `HMAC-SHA256` or `validatePassword2()` as `secret_like`. The first `q kb update` reads an index with `skip_secrets` again once |
| Reminders | The router no longer spends about 11 ms on a shell command with a long run without spaces (now about 0.3 ms for 1,000 characters), and it also sees a file named after such a run |
| `q-design` | `liquid-glass.css` no longer replaces the `color-scheme` that the page sets |
| Maintainers | `qdev package` never packs a `.git` file. In a git worktree that file holds a path of the machine, and `--all` put it into the zip of the whole repository |

### Not checked

- macOS: nothing in this version was run there. Windows: on GitHub's machines only, not on a user's machine; `install-cli.ps1` from 4.1.0 was not run.
- The new texts of the skills, their trigger cases and the optional upgrades at the end of an audit: not run with a real model. No narrated deck was built.
- The new interactions of `q-design:web`: in Chromium only, not in Safari or Firefox, nor on a phone.
- The `task` commands of `q-flow` with several real sessions at the same time.
- The examples of the new `unsafe` rules: on Linux only; under Miri one call to a C function was left out, because Miri cannot run it.

## [4.1.0] - 2026-12-24

Skills for a language, a framework or a kind of file now come in by themselves: with the first file of that kind, `q-core` puts the text of the skill in front of Claude, in sub-agents too. Six skills are new. Web pages made with `q-design:web` get a light and a dark theme with a switch. Several faults of the installer and of the start program are fixed. Five changes may need a step from you; they stand first under "Changed", and [UPGRADING.en.md](UPGRADING.en.md), section "From 4.0.0 to 4.1.0", says what to do.

### Added

| Where | Main points |
|---|---|
| Reminders | Item 12 (`skill-hint`) puts the whole text of a skill in front of Claude with the first file of its kind, read or edited, instead of naming the skill. This holds for the 12 skills of `q-lang`, the 5 of `q-stack`, and `go` and `cpp` of `q-code`. The plugin must be on. At most five skills in one context, each once; every sub-agent counts for itself. Turn it off with `q auto off skill-hint`. On 14 coding tasks, one run with it and one without, 58 of 58 criteria were met with it and 51 of 58 without; the criteria come from the rules of the same skills ([measurements](docs/guide/internals.en.md#measurements-of-the-router)) |
| Reminders | `q-review:challenge` comes in the same way, by the words of your request ("play devil's advocate"). It recognises few ways of asking (5 of 60 when measured); otherwise type the command |
| [`q-lang`](plugins/q-lang/README.en.md) | New skills `html`, `css` and `javascript`, each with a rule pack: 86 rules, 21 scan patterns. The rule packs now cover 15 languages with 458 rules |
| [`q-review`](plugins/q-review/README.en.md) | New skill `challenge` (beta): objections to a plan, a proposal or a conclusion, before you decide. New typed skill `spec-mine` (beta): a specification from existing code, with what was observed kept apart from what was inferred |
| `q-review` | `/q-review:security findings <files>` records security faults in the files you name |
| [`q-flow`](plugins/q-flow/README.en.md) | New typed skill `require` (beta): questions that turn a rough wish into requirements |
| `q-flow` | `q flow skills <file>` checks the skill names in a plan or a brief; `q flow skills --runs` counts which skills the sub-agents opened. `q flow task new --skill <plugin:skill>` names the skills that a task needs |
| [`q-stack`](plugins/q-stack/README.en.md) | `backend` covers Express, Fastify and Hono on Node |
| `q-design` | `web`: a light and a dark theme with a switch of three positions (auto, light, dark). Auto follows the sun when the page knows its place, otherwise the operating system. Not for slides or print |
| `q-design` | `web`: pages keep their own colours under Dark Reader (default mode) and Chromium's automatic dark mode |
| `q-design` | `web`: a style sheet for running text and a sample article in Vietnamese, English and Japanese |
| `q-code` | `port`: how to switch a live system over step by step |
| Maintainers | `metadata.tier` in every skill (`listed`, `signal` or `typed`) and `metadata.signals` for the files and words that bring a skill in; `qdev skill-table` checks both and writes the tables that `q` reads |
| Maintainers | `metadata.baseline` and `qdev baseline`: lists the skills whose base version has ended or ends within 90 days. It asks endoflife.date once a week in CI or by hand, never in a hook and never in `qdev check` |
| Maintainers | A skill with three or more reference files has a table row for each file that says when to open it; `qdev refs-check` checks this |

### Changed

| Where | Main points |
|---|---|
| Reminders | **`kb-first` (look in the KB) and `review` (before you send something) are off by default.** When measured, fewer than 90 % of their lines named the right skill. `q auto on kb-first` and `q auto on review` switch them on; a `qkit.auto.json` that already says `true` keeps them on |
| `q-review`, `q-code`, `q-lang` | **In `.review/review.config.json`, `lang_rules.languages: ["typescript"]` no longer covers `.js`, `.jsx`, `.mjs` and `.cjs`.** JavaScript is a language of its own: add `"javascript"` to the list. If the list says `"javascript"`, `"js"` or `"jsx"`, add `"typescript"` to keep `.ts` and `.tsx`. Without this key nothing changes for you |
| `q-flow` | **`q flow ma-run` accepts in `api.key_env` only a name that starts with `ANTHROPIC_` or `CLAUDE_`.** Rename your variable if it has another name |
| `q-design` | **The theme switch has new markup, and `theme.js` stores only `light` or `dark`** (auto stores nothing; an old value `system` counts as auto). Projects that copied `theme.js` keep their copy; take the script and the switch together when you update it |
| `q-design` | **The light that followed the mouse is gone** from cards, with the token `--q-spotlight`; `cursorLight` of the liquid glass component is off by default |
| Whole set | 13 plugins, 72 skills (4.0.0: 66): 22 that Claude may open by itself, 20 that come with a file or a word, 30 that only you can start. The always-loaded descriptions stay at 5,175 characters. Bundle version 4.1.0 |
| Reminders | Item 11 names the rule pack for Rust only; the other languages come with item 12. `writing-file` says nothing after an `.html` file any more. Items 3 to 5 (requests to write, translate or design) stay silent on requests about code unless you ask for the text or the screen outright |
| Reminders | The line "code was edited, no test ran" also counts `.mjs`, `.cjs`, `.mts`, `.cts` and `.vue` files |
| `q-lang`, `q-stack`, `q-code` | The rules for daily work now stand in the skill itself; the reference files are for looking things up |
| `q-design` | `web`: running text has its own line height, 1.65 and 1.7 for Vietnamese and Japanese; interface text stays at 1.5. Wide screens get a wider frame (1,760 px, 2,360 px from 2,200 px; before 1,440 px) and more regions; phones get a shorter header and two short KPI cards in a row |
| `q-review` | `code` says first what the change is for, checks the specification axis first and merges minor findings of one kind |
| `q-flow` | A brief for a sub-agent asks for a last line "Skills opened: …". The log of sub-agents records the skills; it is a log, not proof |
| Install | `q setup` for your own machine adds `.claude/qkit/` to `.gitignore` and says that `settings.json` holds a path of this machine. Its logs and backups can be read by you only (Linux) |

### Fixed

| Where | Main points |
|---|---|
| Install | Windows, Git Bash: several sessions that started at once during an update could put the previous `q` back. The fault was in 4.0.0 |
| Install | A damaged `q` is found (at every run by hand, once a day at session start) and downloaded again. `QKIT_BOOT=off` stops this check too |
| Install | A plugin folder that cannot be written, or that does not let programs run (`noexec`), gives one line an hour instead of one at each session |
| Install | Windows without `curl.exe`: a stalled download ends after 10 seconds without data at session start, after 60 seconds by hand |
| Install | `q setup all` refuses a plugin zip that unpacks to more than 200 MB |
| Install | `q setup` and `install-cli.ps1` accept 4.0.0 as the installed version |
| Reminders | A React Native or Expo project no longer counts as a web interface. Requests for "e-mails" or a "Slack message", and requests that go on with "regarding", "reminding" or "letting", are recognised |
| `q-lang` | `sql`: the rules on `ALTER TABLE` in MySQL and on the plan command of each engine |

### Removed

| Where | Main points |
|---|---|
| `q-design` | The card effect with a light under the mouse, and its token `--q-spotlight` |

### Not checked

- The router on requests of real users: the measurements used requests and tasks written for this purpose, one model, and one run on each side.
- Five skills in one context instead of three (the number while 4.1.0 was being made): more kinds of files get their skill, but no better code was measured.
- The new skills on a real project. Their trigger cases (24 for each) were not scored with a model.
- Windows: the new parts ran on GitHub's Windows machines only, not on a user's machine, and not behind a company proxy or with a virus scanner. Hook time on Windows is not measured. macOS: nothing.
- `install-cli.ps1` from 4.0.0.
- Web pages in Safari, Firefox and Samsung Internet, on real phones and with a real screen reader; Dark Reader in the modes filter and static; other extensions that darken pages.
- Terraform, Kubernetes, Swift and Kotlin for Android: the rules were compared with documentation, not run.
- A paid Managed Agents run.
- The weekly workflow `baseline` on GitHub; its command ran once against the real site. The addresses in `metadata.upstream-docs` at PostgreSQL, MySQL, MariaDB, Microsoft Learn, OpenJDK and Zig were not opened.

Correction to 4.0.0: its section "Not checked" says that the trigger cases had not been run with a live model. They had: 707 runs before the release.

## [4.0.0] - 2026-12-22

Q Kit is now one program, `q`, written in Rust. Python and Go are gone, and so are macOS and Linux arm64. `q-flow:team` and `q-flow:lead` are replaced by `q-flow:tasks`. Two optional plugins are new: `q-lang` and `q-stack`. Breaking changes first.

### Breaking

| Where | What changed · who is affected · what to do |
|---|---|
| Platforms `[BREAKING]` | **Windows x64 and Linux x64 only** (WSL and cloud sessions included). On macOS and Linux arm64 the hooks stay silent and the commands do not run. Stay on 3.1.0 there: [UPGRADING.en.md](UPGRADING.en.md), section "Stay on 3.1.0". Windows needs Git for Windows for the commands of the skills |
| Program `[BREAKING]` | **`q` is downloaded at the first session start** and checked by SHA-256. Affects machines and cloud environments without access to `github.com` and `release-assets.githubusercontent.com`: allow both hosts, or use the offline steps in [docs/guide/install.en.md](docs/guide/install.en.md) |
| Commands `[BREAKING]` | **Every Python script is now a `q` command.** Affects your own scripts, CI files and notes that call `flow.py`, `qkb.py`, `auto.py`, `doctor.py` or an `install.py`. Old and new names: [UPGRADING.en.md](UPGRADING.en.md), section "Old commands and new commands" |
| Installer `[BREAKING]` | **`upgrade.ps1`, `install-i3.ps1`, `rollback-i3.ps1`, `i3-lib.ps1` and the portable zip are gone.** Use `q setup plan`, `apply` and `rollback`. `install-cli.ps1` stays, for upgrades of `claude plugin` installs on Windows |
| `q-flow` `[BREAKING]` | **Skills `team` and `lead` removed**, with no redirect. Use `/q-flow:tasks` (folder install: `flow-tasks`); mode `team` is now `multi`. The `card` flow stays |
| `q-flow` `[BREAKING]` | **Configuration schema 3.** `q setup apply` converts the file, logs every dropped key and keeps the old file in the backup. Installed with `claude plugin`: run `q setup config`. `q flow` still reads schema 2. Key table: [UPGRADING.en.md](UPGRADING.en.md) |
| `q-kb` `[BREAKING]` | **Model search (e5) removed.** Affects projects that turned it on: `--semantic on` gives the keyword result, `embed` ends with exit code 2 |
| `q-design` `[BREAKING]` | **`chart` reads CSV and writes SVG only.** Affects users of Excel files or native Excel charts: save the sheet as CSV UTF-8 first |

### Added

| Where | Main points |
|---|---|
| Install | `q-core` builds its `bin/` folder at session start; later sessions download nothing. `--from <folder>` and `QKIT_BIN_SOURCE` install offline, `QKIT_BOOT=off` stops the download. A session start waits 40 seconds at most; the same command run by hand has no limit |
| Install | `q setup plan`, `apply`, `rollback`, `backups`, `config` on both systems, from 2.1.0–2.4.0, 3.0.1 and 3.1.0. `apply --expect <digest>` refuses when the disk changed after `plan`. `plan` lists the lines in your own files that still call an old script. `--env cloud` copies the skills and the program into the project |
| `q-core` | Reminder items 10 to 12: a plugin that would fit the project, the rule pack of the language, the typed skill for the edited file. Doctor has new groups for the program, Git Bash, old names and settings |
| `q-flow` | Task protocol `q flow task` for several sessions without roles: atomic claim, overlapping write sets refused, lease, stop, takeover, decision table. Autonomy levels, tier picker, `ci-check`, `repo-check` and a [CI template](docs/guide/ci.en.md) |
| `q-flow` | Optional and paid: `q flow ma-run` sends one task to the [Managed Agents API](docs/guide/api-managed-agents.en.md) (beta); off by default |
| `q-code` | New typed skills `cpp` and `rattle` (beta). Rule packs for Rust, Go and C++ |
| `q-review` | `code` has a third axis, language rules. New typed skills `security` and `independent` (both beta) |
| `q-kb` | Better Japanese search, warnings for secrets and overdue pages, code map for Rust and Go |
| `q-design` | Pie, donut and Gantt charts as SVG, entity-relationship diagrams, more checks for print, deck and web |
| `q-write` | Reference files on the craft of writing, mode `proofread`, five report types for project documents |
| [`q-lang`](plugins/q-lang/README.en.md) | New, off by default: nine typed language skills, each with a rule pack. Only `zig` is beta |
| [`q-stack`](plugins/q-stack/README.en.md) | New, off by default, beta: five typed skills, `frontend`, `backend` (hosted platforms included), `mobile`, `data`, `infra` |

### Changed

| Where | Main points |
|---|---|
| Whole set | 13 plugins, 66 skills (3.1.0: 11 and 49). Bundle version 4.0.0 |
| Install | Every plugin now names `q-core` as a dependency: Claude Code installs it together with the first Q Kit plugin, because the program comes with it |
| Install | The six optional plugins (`q-lab`, `q-lang`, `q-motion`, `q-research`, `q-stack`, `q-video`) stay off after `claude plugin install`; turn one on with `claude plugin enable <plugin>@qkit`. One that is already on stays on after the update |
| Hooks | Only `q-core` registers hooks: one command at session start instead of eight. `PostToolUse` runs only for the tools the router handles. Folder installs keep their own hook lines |
| Reminders | One reminder per write or edit, no repeat in the next turn. Silent on turns you did not type. The project's `.writing-style/style.config.json` is read |
| Skills | When `q` is missing, a skill says what to check by hand and which checks did not run |
| `q-kb` | After the upgrade run `q kb update` once: the text format of the index changed. The index schema did not |
| `q-code` | Claude may open `rust` by itself; it was typed only |
| Context | Limit on always-loaded descriptions: 5,200 characters for the whole set (3.1.0: 5,000) |

### Fixed

| Where | Main points |
|---|---|
| `q-flow` | Installer: the new copy of a file you had edited is written to `.workflow/pending/`, also when it is the only change |

### Removed

| Where | Main points |
|---|---|
| Whole set | All Python scripts, `lib/aiskills/` in every plugin, the Go router `q.exe` with `QKIT_ROUTER` and `go/bin/q.exe.off` |
| Hooks | `hooks/` of `q-kb`, `q-flow`, `q-write`, `q-design`, `q-review` and `q-code` |
| `q-flow` | Skills `team`, `lead`; configuration keys of the role protocol |
| `q-kb` | Model search and its setup check |

### Not checked

- A real download of `q` from the Release page.
- Claude Code on a user's Windows machine; Windows on arm64; hook time on Windows. Tried on GitHub's Windows machines: the start program in Git Bash, Windows PowerShell 5.1 and PowerShell 7, a new install, the upgrade from 3.1.0 and the way back, and `q video` with a real ffmpeg and browser.
- Plugins added through a claude.ai account; a new cloud session on a project installed with `--env cloud`.
- `install-cli.ps1` with 4.0.0: syntax check only.
- A paid Managed Agents run: offline tests only. The CI template on real GitHub Actions, and the [GitHub behaviour it relies on](docs/guide/ci.en.md).
- Skills with a live model: there is no recorded run of the trigger cases and output cases after the rewrite.
- `q-lang`, `q-stack`: Windows, macOS, Apple platforms, devices and cloud accounts. Each plugin README lists the rest.

### Migration

From 2.1.0–2.4.0, 3.0.1 or 3.1.0: [UPGRADING.en.md](UPGRADING.en.md), section "To 4.0.0" (Vietnamese: [UPGRADING.md](UPGRADING.md)). Installed with `claude plugin`: update the plugins and open a new session. Installed by the installer: run `q setup plan` first; it writes nothing to the project.

## [3.1.0] - 2026-12-16

Straight upgrade from ai-skills 2.1.0–2.4.0 and from 3.0.1, also with one git link given to Claude; the end of the 2.x names; new zip and state names. Breaking changes first.

### Breaking

| Where | What changed · who is affected · what to do |
|---|---|
| Packaging `[BREAKING]` | **New zip names**: `qkit-v3.1.0.zip`, `qkit-v3.1.0-portable.zip`, plugin zips `q-<plugin>-v3.1.0.zip` (3.0.1: `ai-skills-v3.0.1.zip`). Affects scripts and documents that use the old name; change them |
| State `[BREAKING]` | **New state names**: `ai-skills.auto.json`, the state folder `ai-skills/state/`, the `ai-skills:` block markers in `CLAUDE.md` and the prefix `[ai-skills]` become `qkit`; full list in [UPGRADING.md](UPGRADING.md). The installer renames the files of the project and rollback renames them back; files in the user folder stay, and 3.1.0 reads an old name while the new file does not exist. Affects own tools that read the old names |
| Whole set `[BREAKING]` | **The 2.x names are gone.** The marketplace alias `ai-skills`, the alias skills under the 2.x names (`/kb:search`, `/writing-style:check` …) and the `<plugin>@ai-skills` keys no longer work; the upgrade changes each key `<plugin>@ai-skills` to `q-<plugin>@qkit` and keeps it on or off as it was. Affects anyone who still types a 2.x name. Use the 3.0 names: [UPGRADING.md](UPGRADING.md), section "To 3.1.0" |
| `q-kb` `[BREAKING]` | **New exit codes** for `related`, `path`, `impact`, `read` and `export --node`: 3 = the name fits several nodes, 4 = no node has it (both were 2); the answer lists up to 10 candidates. Invalid arguments and stale sources stay 2. Affects scripts that test for exactly 2 in these cases: accept 3 and 4 too. A test for "not 0" needs no change |

### Added

| Where | Main points |
|---|---|
| Install | **Straight upgrade to 3.1.0** from 2.1.0, 2.2.0, 2.2.1, 2.3.0, 2.3.1, 2.4.0 and 3.0.1, with no 3.0.1 install in between. Version 1, 2.0.x and 3.0.0 are still refused (exit 1, nothing written): move to 3.0.1 first. The version 1 migrate code stays in the packages and goes in 3.2.0 (the 3.0.1 notes said 3.1.0) |
| Install | `tools/install/upgrade.ps1 -Target <project>`: finds the version and the kind of install, then calls the right install script. Dry run by default, `-Apply` writes, `-Rollback` goes back; exit 0 done, 1 a condition is not met and nothing was written, 3 failure half-way with the rollback command printed |
| Install | `UPGRADE-WITH-CLAUDE.md` (and `.en.md`) at the root of the repository: give Claude the link and one sentence; it does the dry run, says what will change and installs after your yes |
| Install | `tools/install/install-i3.ps1 -From 3.0.1` (also found by `-From auto`): installs 3.1.0 in `.claude/qkit/v3.1.0` and leaves the 3.0.1 folder in place, renames the state files, keeps the enabled plugins and the router choice (a `go/bin/q.exe.off` stays), warns about files you changed in the 3.0.1 folder and never writes into it. Dry run first, backup before writing, `rollback-i3.ps1 -Apply` gives back every byte. `tools/install/install-cli.ps1`: the same upgrade for `@qkit` 3.0.1 or `@ai-skills` 2.x plugins installed with `claude plugin marketplace add` (folder or git marketplace); it runs `claude plugin` commands after a backup of the Claude Code configuration, and without the `claude` command it stops with the steps by hand |
| `q-core` | Doctor warns when `<plugin>@ai-skills` and `q-<plugin>@qkit` are enabled together (every command and reminder line would come twice), names each old key with its settings file. `tools/install/upgrade.ps1` does not settle this case by itself when the project is already on 3.1.0 or holds two versions: set the named keys to `false`. The line warns against removing a marketplace by hand, which deletes plugin options and data |
| `q-kb` | `qkb hubs`: hub pages and orphan pages. `search`, `query`, `explore`: one sentence quoted from the section with each result (chosen at search time; the index schema is unchanged, no `qkb migrate`). `verify`: warnings for a page its folder README does not name, an ID defined in several files, an undeclared ID prefix and missing front matter keys; the exit code stays. `semantic` proposals: optional `confidence` (0.95 / 0.85 / 0.75 / 0.65 / 0.55) |
| `q-design` | New skill `q-design:liquid-glass`, used only when the user asks for liquid glass by name (`q-design:web` may suggest it once, in one sentence). Default: plain CSS / SVG for any stack. Experimental, not compiled or run: four bundled React 19 + Tailwind CSS 4 components of Liquid Glass UI (11 source files, unchanged; MIT, Bilal Abdullah Gürşen), with the MIT notices of the works inside them (Distortion Waves, glimm, Glisse, Glass HQ liquid-glass, Liquid Glass Studio); solid look for reduced transparency, more contrast, forced colours and missing `backdrop-filter`; installs no package without the user's yes. Not affiliated with Apple. Skills in the set: 48 → 49; always-on descriptions 4,758 → 4,908 characters (limit 5,000) |
| `q-flow` | `flow.py preload`: optional line limits for the always-loaded files, `preload.claude_md_max_lines`, `import_max_lines`, `rule_max_lines`; off by default (0 or no key), a file above its limit gives exit code 1. Folder upgrade from 2.x: the `CLAUDE.md` block of `flow` is replaced by the one of `q-flow` (3.0.1 added a second block) |
| `q-write` | `lint_text.py --steps`: four warning-level rules, `STEP001` to `STEP004`, for step-by-step guides (two actions in one step, condition after the action, vague link text, screen-only directions); off without `--steps`. `q-write:report` types `release` (release notes) and `migration` (migration guide), `references/frames.md` § 7–8 |

### Changed

| Where | Main points |
|---|---|
| Whole set | Bundle version 3.1.0 |
| `q-core` | The Go router `q.exe` (experimental; red proof 24/24) is built again for the new state names: Go 1.27.5, SHA-256 `4b9d22b81f2a59ed1e40dd981370eba671485d346b5c181807d13c1ae1ee50c3` |
| `q-design` | Shorter description of skill `deck`, same meaning |
| `q-kb` | `skills/index/references/commands.md` lists the commands and options that 3.0.1 left out: `embed`, `export`, `benchmark`, `semantic`, `--version`, `explore --semantic`, `related --top`, `impact --top` |

### Removed

| Where | Main points |
|---|---|
| Install | Alias marketplace `ai-skills` (`v<version>-alias` folder) and alias skills: the installer no longer makes them. An upgrade from 3.0.1 moves the old `v3.0.1-alias` folder into the backup folder |

### Migration

From 2.1.0–2.4.0, from 3.0.1 or a new install: [UPGRADING.md](UPGRADING.md), section "To 3.1.0". From version 1, 2.0.x or 3.0.0: section "To 3.0.1" first. Run the script dry first; it prints what it will change.

## [3.0.1] - 2026-12-15

First release of Q Kit; 3.0.0 was not released, its changes below ship with 3.0.1.

| Where | Main points |
|---|---|
| `q-core` | **Go router runs first (experimental; red proof 24/24), Python is the fallback.** The `q-core` zip ships `go/bin/q.exe` (Go 1.27.5, SHA-256 `642f40b649e144996be157204ca658294c76791c7bbdae2002b656e9c44cc957`, also in `SHA256SUMS.txt`); it is not in the repository source. On Windows `hooks/run-hook.sh` lets `q.exe` answer `auto.py hook` once `auto.py go-verify` has checked its SHA-256 (`lib/aiskills/gorouter.py`) and `q.exe --selftest` (file `go/bin/q.exe.ok`). A missing `q.exe`, an unknown SHA-256, a failing selftest or a non-zero exit lets Python answer the same input; `QKIT_ROUTER=python` or a file `go/bin/q.exe.off` keep Python. `hooks/hooks.json` is unchanged. Doctor's `router` step says which router answers. Tests: `plugins/q-core/tests/test_go_first.py` |
| Install | `tools/install/` (new): `install-i3.ps1` / `rollback-i3.ps1` install 3.0.x into a project folder: a machine without ai-skills, or an upgrade from 2.3.1 or 2.4.0 (zip folder declared in `settings.json`). Dry run first, backup before writing, rollback to the exact bytes. With router `python` the installer writes `go/bin/q.exe.off` and leaves `hooks.json` as it is |
| Tools | `package.py --qexe <q.exe>`: puts the Go build into the q-core zip (and the `--all` zip) after checking its SHA-256 against `gorouter.py`; `SHA256SUMS.txt` gets the line `<sha256>  q-core-v<version>/go/bin/q.exe` |
| `shared/rename-map.json` | The 3.0 skill rows carry `folder`, the folder a folder install really writes (`kb-search`, `flow-card`, `design-print`, `writing-style-check`), and their notes say so. `setup/migrate.py`: a version 1 redirect now names the 3.0 skill (`/q-kb:search` in the plugin route, `/kb-search` in the folder route), no longer the 2.3 name `kb:search` |
| `q-flow` | The NEXT block of the lead is the line `**NEXT**` and one bullet per waiting item, one session per bullet (`- Waiting: <session> - <work>`). On a turn started by another session's message with nothing for the approver, the lead stays silent; one check round at minute 00. Optional hook `flow_donewatch.py` (`setup/install.py --donewatch`, off by default) holds back once a `[DONE]` / `[BLOCKED]` not sent with the message tool. `flow.py board part`: one PART table per task. The "no open ticket" refusal names the command to send the first ticket |
| `q-design` / `q-review` / `q-lab` | Eye tests (greyscale, blur) and a named review pass in web / deck / print; heading spacing, two-of-three hierarchy rule, overlay for text on images, red / green never the only difference in charts. `q-review:doc`: first pass, outsider test, vague-amount check, new reference `tech-docs.md` (CC BY 4.0 attribution in `THIRD-PARTY-NOTICES.md`). `q-lab:new`: reference pointer at the step that needs it |
| Docs | Zip names in `q-kb` / `q-flow` details: `q-kb-v3.0.1.zip`, `q-flow-v3.0.1.zip` |

### Migration

Use the 3.0.0 steps below (the names are the same) or the installer script: [UPGRADING.md](UPGRADING.md) section "To 3.0.1".

## [3.0.0] - not released (ships as 3.0.1)

The set is now called **Q Kit**: marketplace `qkit`, 11 plugins. The six 2.x plugins keep their content under new names; five plugins are new. Four optional plugins (`q-lab`, `q-motion`, `q-video`, `q-research`) are off by default.

### Added

| Where | Main points |
|---|---|
| `q-design` | New skill `deck`: 16:9 slides as one HTML file, printed to PDF one slide per page with the installed Edge / Chrome; `deck_check.py` (HTML and PDF rules) and `deck_pdf.py` (overflow measured per slide in the browser, offline print, PDF page count and 16:9 check). Reads the storyline file of `q-write:present` |
| `q-design` | New typed skill `extract`: reads the design language of a web page (colours, type, spacing) into three files, with a grade over eight dimensions; needs Node and playwright-cli |
| `q-write` | New skill `present`: storyline of a talk, slide headlines, speaker notes; `storyline_check.py` (rules S01–S14) |
| `q-write` | New skill `report`: wording and part order of a report in Vietnamese, Japanese and English; `report_lint.py` (rules R01–R10) |
| `q-write` | New skill `mail`: mail and chat messages; `mail_lint.py` (rules M01–M12). New skill `glossary`: term tables as Markdown or CSV / TSV; `glossary_check.py` with `lint`, `apply`, `extract` (rules G01–G07, A01–A02) |
| `q-review` | New skill `doc`: read-only document review from eight angles (purpose and reader, structure, numbers, completeness, wording, format, slides, data); findings `DR-NN` by severity; `doc_scan.py` (hints for Markdown, text, Word, PowerPoint) and `check_report.py` (rules DC01–DC10) |
| `q-core` (new plugin) | One hook router for the whole set: each event starts one process where 2.4.0 started six. Typed skills `help`, `setup`, `doctor`, `status`. `auto.py selftest` runs one router round in a temporary folder; `doctor` has a new step `router` |
| `q-core` | Optional Go build of the router (`go/`, standard library only, built with `go/build.ps1`; the exe is not in the repository). `q.exe --selftest` runs the same four steps as `auto.py selftest`; the Go router prints the same output as the Python one and uses the same state files. `hooks.json` ships with the Python router. Measured on one heavily loaded machine, 20 runs, median: Go answers 1.3–2.1 s per event sooner than the direct Python call (relative figure only) |
| `q-lab` (new plugin, off by default) | Skill workshop, typed commands only: `new` (skill from a template), `lint` (22 codes QL01–QL33), `eval` (trigger cases, 60 / 40 train / test split), `import` (code check and licence check of an outside source, PASS / REVIEW / FAIL), `pack` (checks P1–P5, reproducible zip with `SHA256SUMS.txt`, `verify`). Scripts use the standard library only |
| `q-kb` | Optional embedding model multilingual-e5-small for search, off by default and not shipped: new pages `docs/semantic-model.md` / `.en.md` (where to put the model, on / off, check) and `setup/model_check.py` (read-only; states OFF, ABSENT, READY, BROKEN; exit 1 only for BROKEN). A model that is absent or cannot run → keyword search as before |
| `q-motion` (new plugin, off by default) | Typed skill `gsap`: GSAP animation rules; `gsap_lint.py` (rules G01–G08, `gsap-lint: ignore Gnn`); references from gsap-skills (MIT), kept as published |
| `q-video` (new plugin, off by default) | Typed skills `script`, `cut`, `subtitle`, `render`: HTML scenes captured with the installed browser and encoded with ffmpeg. No Remotion dependency |
| `q-research` (new plugin, off by default) | Typed skills `docs`, `web`, `compare`, `brief` |
| `q-code` | New typed skills `perf` (`bench.py`: median comparison, 10 % default threshold), `rust` (`rust_check.py`: fmt, check, clippy, test, always `--offline`), `go` (`go_check.py`: fmt, vet, test, no module download) and `port` (`golden_diff.py`: exit code and stdout of the old and the new program). Every script prints a plan by default and runs with `--apply` |
| Tools | `rename_map_check.py` checks the 3.0 rows before and after the plugin folders are renamed |

### Changed

| Where | Main points |
|---|---|
| Whole set | Bundle version 3.0.0. Marketplace `ai-skills` → `qkit`; plugins `kb`, `flow`, `writing-style`, `design`, `review`, `code` → `q-kb`, `q-flow`, `q-write`, `q-design`, `q-review`, `q-code`; skills `<plugin>:<skill>` → `q-<plugin>:<skill>`. Two skills also change their own name: `writing-style:check` → `q-write:edit`, `design:report` → `q-design:print`. `shared/rename-map.json` has 31 new rows (`"since": "3.0.0"`) |
| Hooks | The six 2.x plugins only register themselves at SessionStart (`auto.py hook --plugin <name> --register`); prompts and tool events are handled by `q-core`. Without `q-core` no reminder line is printed and `doctor` answers WARN. Measured on one machine, 20 runs, median: UserPromptSubmit 1,407.8 ms with six processes, 332.8 ms with one |
| Reminder lines | New groups: translation → `q-write:translate`, mail → `q-write:mail`, glossary → `q-write:glossary`. The words "glossary", "用語集" no longer lead to the KB reminder. A mail reminder needs a phrase such as "write an email"; the word "email" alone does not trigger it |
| `q-write` | The Translate mode of `check` is now the skill `translate` (`translate_check.py`, rules T01–T10; new reference `ui-text.md`). The style guides per language, `fact_check.py` and `pptx_check.py` stay in `edit`; `translate` calls them |
| Optional plugins and skills | The marketplace marks `q-lab`, `q-motion`, `q-video`, `q-research` with `"tags": ["optional"]`; `q-core:setup` lists them as off by default. Their skills, `q-design:extract` and `q-code:perf` are typed only, so they add nothing to the always-loaded description text |
| Budget | `tools/budget.json`: at most 12 plugins and 50 skills (2.x: 6 and 20). Always-loaded description text of all plugins at most 5,000 characters (2.x: 4,000; owner approval); per plugin still 1,800 |
| Rendering | PDF and frame capture (`deck`, `print`, `q-video`) use the Edge / Chrome installed on the machine, found at the standard paths. No browser is shipped. No browser, or a browser that prints nothing → exit 3 with one line |
| State names | Unchanged in 3.0.0: the switch file `ai-skills.auto.json`, the state folder `<claude home>/ai-skills/state/`, the block markers `<!-- BEGIN ai-skills:<plugin> -->` and the line prefix `[ai-skills]` |

### Removed

| Where | Main points |
|---|---|
| `q-write` | `/writing-style:check translate`: use `/q-write:translate` |
| Whole set | Nothing removed yet: the 54 rows of `rename-map.json` with `"remove_in": "3.0.0"` (version 1 bundle names, 2.2 hook names, 2.3 skill names with a hyphen) are past their date; `tools/rename_map_check.py` reports 44 of them as due. Their support (the version 1 migrate step and its redirects) is removed in 3.1.0 |
| Not shipped | `q-video:explain` (needs manim and LaTeX), the skills `brand`, `q-motion:web`, `q-motion:polish` (their content is in `q-design:web`), a bundled Chromium, Remotion |

### Migration

A plugin install shows the new names at once: remove the marketplace `ai-skills`, add the 3.0.0 folder, install `q-core@qkit` and each plugin in use. The `enabledPlugins` keys change from `<plugin>@ai-skills` to `q-<plugin>@qkit`. Install `q-core` to keep the reminder lines. `shared/rename-map.json` lists every old name until 3.1.0 and names the folder a folder install writes (`kb-search`; see 3.0.1). Steps, known limits and the way back: [UPGRADING.md](UPGRADING.md).

### Third-party

Text adapted with attribution: design-extract (MIT) and playwright-cli (Apache-2.0) in `q-design:extract`; gsap-skills (MIT) in `q-motion:gsap`; pyramid-principle (Apache-2.0) and unslop (CC BY 4.0) in `q-write`; stop-slop (MIT) in `q-review:doc`. Ideas only, wording our own: humanizer, kyoten-skills (MIT), minto-skill (no licence file). The Go router uses the Go standard library only. Every outside source was code-checked before use. Rows: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).

## [2.4.0] - 2026-12-11

| Where | Main points |
|---|---|
| `design` | Quality gates in three tiers (T1 must · T2 waivable with a written reason · T3 advice) for `report` and `web`; web gates get IDs W1–W8, E1–E6, L1–L6, old names "Effects gate n" / "Landing gate n" stay as aliases until 2.5.0 |
| `design` | Skill `report`: fixed part order per report type, a meta block, status symbols always with a word, a closed class set for the HTML templates; `report_check.py` rules H13–H17 and waivers (`report-check-waive`) |
| `design` | Skill `web`: new `scripts/render_check.py` (render at 375 / 768 / 1280 px, horizontal overflow and script errors); `ui_lint.py` 25 rules (QL23–QL25); more anti-patterns (AP-19–AP-39, product-swap test); motion limits, CJK / Vietnamese UI text, edge-case matrix, colour pairs, modern CSS with fallbacks, a supported-browser line; UI audit: redesign contract, fresh-context reviewer. Skill `chart`: form first, one accent, stat tile = number only |
| `writing-style` | `fact_check.py --mode summary` also checks file names and quotes against the source (the `digest` self-check runs it); `pptx_check.py --text` checks the text on slides (body size, long paragraphs, estimated overflow, leftover placeholder text) |
| `review`, `code` | Reports get a section "Not reviewed, with reason"; a finding without a citation is dropped. New `check_report.py` for `review:code` (C01–C05) and `code:debug` (D01–D03), rule R10 for `review:design`; `review:code` axis briefs in one-rule format with impact level |
| Tools | `tools/tests/test_doc_consistency.py`: links in every Markdown file and the command-line options named in the docs exist |
| Known limit | `render_check.py` and the PDF export need a headless Edge / Chrome that prints; on a machine where it prints nothing, the browser tests are skipped and `render_check.py` answers exit 3 with one line (no false `FAIL R03`) |

### Migration

Nothing to rename. HTML reports made with 2.3.1 may now get `FAIL` from the new rules H13–H16 of `report_check.py`: fix them, or waive a tier-2 rule with a reason in `<meta name="report-check-waive">`. Steps: [UPGRADING.md](UPGRADING.md).

## [2.3.1] - 2026-12-10

| Where | Main points |
|---|---|
| Whole set | README (VI / EN) rewritten as a short page: 2–3 minute summary, one working turn, install and check, the six plugins, limits. The longer parts moved without loss: automatic reminders and hooks to `docs/guide/auto.md`, installers and the portable package to `docs/guide/install.md`, internals and context cost to `docs/guide/internals.md`, the comparison with similar repositories to `docs/guide/compare.md`, repository layout and pre-commit checks to `CONTRIBUTING.md`, the rename figure to `UPGRADING.md`; new `UPGRADING.en.md`. Figures in `docs/img/` (spec `.json` next to each SVG). Copyright line: "ai-skills contributors" |
| Six plugins | README (VI / EN) on one template (`tools/templates/readme/`); details that did not fit in 12 KB in `plugins/<plugin>/docs/details.md`, inside the plugin zip |
| `design` | Skill `diagram`: optional node key `tone`, one colour per plugin; output without `tone` unchanged |
| Tools | `tools/readme_check.py` checks the plugin READMEs, skill READMEs and `docs/guide/` (size, VI / EN pair, figures and specs, sections, heading icons, version); limits in `tools/budget.json` key `readme`, now at level error except the skill README size; `docs/maintainers/STANDARDS.md` lists the icon set |
| Whole set | No change in the behaviour of skills, scripts or hooks except the `tone` key above |

## [2.3.0] - 2026-12-09

| Where | Main points |
|---|---|
| Whole set | Hook `auto.py`: one quiet reminder line per turn names the right `/<plugin>:<skill>`; nine items with one switch each (`ai-skills.auto.json`, user and project), a chat request "auto status" shows or changes them; a 10-step design chain; replaces the three older reminder hooks (`kb_route.py`, `flow_context.py`, `style_remind.py`: files stay, no longer registered) |
| Whole set | Nine skills renamed, no redirect (see Migration); descriptions rewritten inside the 4,000-character budget; every skill uses the standard sentences of `docs/maintainers/COMMON-RULES.md`, checked by `tools/rules_check.py` |
| Whole set | doctor: groups `rename`, `auto`, checks D5 and D6; README (VI / EN): new section "Auto", new-names table, comparison table with similar repositories, figures `docs/img/` rebuilt; `UPGRADING.md` and `THIRD-PARTY-NOTICES.md` updated |
| `review`, `design` | Standard sentences and `auto.py`; no skill renamed |
| Known limit | The folder installers of `kb` and `flow` do not install `auto.py` yet; the plugin install does |

### Migration

Old skill names stop working at once. Plugin install: `claude plugin marketplace update ai-skills`, `claude plugin update <plugin>@ai-skills`, then a new session. Folder install: run `python setup/install.py --target <project> --apply` again. Steps: `UPGRADING.md`.

| Old name | New name |
|---|---|
| `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` |
| `kb:kb-engine` | `kb:index` |
| `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` |
| `writing-style:writing-style` | `writing-style:check` |
| `code:tool` | `code:script` |

## [2.2.1] - 2026-12-09

| Where | Main points |
|---|---|
| `writing-style` | Hook `style_remind.py` also reminds after a document file is written (Write, Edit, MultiEdit, and Bash / PowerShell commands that name a recently changed file); setting `repeat`; reminders come again after a compact; `out/` is an output folder by default |
| `flow` | `flow_clearguard.py`: a config file that exists but cannot be read counts as on (fail closed) |
| `kb`, `flow`, `design`, `writing-style` | doctor: new group `dup` (D1–D4) reports skills or hooks installed twice; the `migrate.py` report of `writing-style` now says to install the plugin |
| Whole set | Upgrade routes from version 1, 2.0.0, 2.1.0, 2.2.0 tested (`tools/tests/test_upgrade_paths.py`) and written in `UPGRADING.md`; every text file uses LF and `tools/check.py` refuses a CR; README (VI / EN) in two parts with figures in `docs/img/`; this file |

## [2.2.0] - 2026-12-09

| Where | Main points |
|---|---|
| `review`, `code` | First release: `review` (skills `design`, `code`) and `code` (skills `debug`, `change`, `tool`) |
| `design` | Skills `chart` and `diagram` |
| `kb` | `codemap.py` updates by file fingerprint, `codemap.py worksheet`, `qkb changes` |
| `flow` | Hook `flow_clearguard.py`; context limits as a percent of the window; `flow.py preload`, `daily`, `trash scan` |
| Whole set | One version for every plugin; shared read-only health check `doctor.py` |

Older releases: see the plugin CHANGELOG files.
