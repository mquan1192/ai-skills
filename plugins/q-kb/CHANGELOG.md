# Changelog — kb

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.3.0] - 2027-01-01

### Added
- `q kb brief <file, folder/, path:line or name>`: who uses it, its tests, the KB pages about it (decisions and risks first), and the interfaces, traits and base classes that hold it to its signature. `--diff` does it for every function, type and constant that differs from `HEAD`; `--base` takes a commit, a branch, a tag or `A..HEAD`.
- The index holds the functions, types, comments and calls of C / C++, C#, Rust, Go, Java, Kotlin, PHP, Python, TypeScript / JavaScript and PowerShell. Pages such as `.vue`, `.svelte`, `.jsp` and `.twig` are searched for the name as a word. `q kb search` prints them as `code:` lines after the pages. Config key `skip_code_index` (default `false`) leaves the code out.
- Example questions: `<!-- kb-ask: … -->` and `<!-- kb-words: … -->` below a heading make the section easier to find and are never printed. `/q-kb:update` writes them for new pages, the mode `asks` for older ones (`references/asks.md`).
- `q kb stamp <page> [--apply]` notes the hash of each cited source in a `kb-sources` line. The block `sources` of `q kb verify` then tells which source moved, changed or is gone, and which quotation is no longer in its source.
- `q kb pending`: code folders without a page, the most used first, and pages whose sources changed. It only reads.
- `q kb verify --links` lists file names in backticks that lead to no file under `backtick_paths`: information only, the exit code does not change.
- **A project that has documents can use them as they are.** `q setup plugin kb` finds folders such as `docs/`, `wiki/`, `adr/`, `tài liệu/` (`tai-lieu/`) and `資料/` and offers two ways: `--docs direct` (recommended, the default of a new setup) lets the index and `/q-kb:search` read them where they are; `--docs kb` keeps them as sources from which `/q-kb:update` writes pages. An existing setup changes only when you give `--docs`.
- **`q kb overview` (beta): one offline HTML page to understand a whole project.** A map of its parts and who uses whom, the details of each part (main files, most used functions, tests, pages), flows step by step, a reading route and the code without a page. The numbers and links come from the index and the package files; Claude writes the summaries, flows and route into `.qkb/overview.json` (`--worksheet` creates it, `references/overview.md` of the skill `index` says how). A file or function that is gone is reported at the next run. What looks like a password or key is masked on the page, also without `skip_secrets`.
- `q kb changes` lists sources that no page took in yet (`not ingested`, JSON keys `not_ingested`, `not_ingested_count`): files in `projects/<project>/<part>/docs/`, trees in `src/` and files of the new key `document_folders`.

### Changed
- The page of `q kb export --kind html` is new: light and dark theme with a switch (auto, light, dark), one language per page (Vietnamese, English or Japanese, from the `language` of the project), list and detail side by side or one at a time on a phone, arrow keys, and an address for each node.
- An index made before 4.3.0, or updated since by an older version, that holds references which lead nowhere shows `STALE` with `link_rules_old: true`; one that holds code shows it with `code_index_old: true`. One `q kb update` is enough, no `build`; proposals, reviews and history stay. Until then `q kb search` works as before and `q kb brief` asks for the update.
- Read as code now, too, also by `codemap`: `.java`, `.kt`, `.kts`, `.php`, `.cjs`, `.mjs`, `.mts`, `.cts`, `.ipp`, `.ps1`, `.psm1`, `.pyw`.
- The settings of the index moved to `references/config.md` of the skill `index`.
- The docs say how `q kb` finds the project from a subfolder.
- `search`: with an old index the skill still uses it and reads only the changed files directly; before, it read every file.
- `update`: documents that are used directly are never ingested or rewritten.
- Bundle version 4.3.0.

### Fixed
- `q kb verify` no longer reports file names in backticks as broken links. Only a real link, or `supersedes:` in the front matter, can be broken.
- The export page marks the selected node, says so when a node has no links or nothing matches, keeps its colours under an automatic dark mode, and has text and touch targets of the sizes that the web skill asks for.
- The docs list every accepted header of a glossary table.
- `--docs kb|direct` changed nothing in a `kb.config.json` you had edited, although the output said so. Now only the keys of the choice change; when that is not possible, the first line says that the choice was not applied (exit 2).
- **`update` stopped with "nothing to do" when new documents were waiting**: `q kb changes` compared only the files of the index and said `0 file(s)`.
- The setup wrote `languages.kb_content: en` whatever language was chosen. A new config now takes that language (`auto`: `en`); an existing one keeps its value.
- `q kb brief` could miss users in other crates of a Rust workspace, and its answer could change from run to run, when a crate had a source file `tests.rs` or a folder `src/tests/` or `src/<module>/tests/`: the crate got a wrong name. `crate::` in `tests/<folder>/` or `src/bin/<name>/` with a `main.rs` now means that folder.

### Not checked
- `q kb overview`: tried on six projects (Rust, TypeScript, Python, Go; the largest has 3,019 files, another 70 packages). For Java, Kotlin, PHP and C# only the reading of the package files was tested. Opened in Chromium only. Links between parts were compared with the package files, not with a compiler. Two packages of one name can both be shown as used; the smallest packages beyond 80 parts share one box without their declared links.
- `q kb brief`: C / C++, C# and PowerShell were not compared with a compiler; their users, and those of Kotlin, are marked `likely` at most. In five Kotlin libraries 71 to 95 of 100 were right.
- Not followed: calls in a second `namespace` of one PHP file, PHP methods called in another letter case, a call right after a backslash in a Python f-string. For Python about half of the real users are found. Calls through reflection, configuration or another repository are not seen.
- A question that only describes a function finds it among the first five `code:` lines in about 6 of 10 cases (57 questions on two repositories).
- The export page ran in Chromium only: no Safari, no Firefox, no phone, no screen reader.

## [4.2.0] - 2026-12-28

### Added
- `skip_skills` in `kb.config.json` (for example `["request"]`): skills that the folder install does not copy because the project has its own. `q doctor` no longer reports their files as missing.

### Changed
- `q kb` without `--root` in a folder that has no `.qkb/` uses the nearest parent folder with `.qkb/config.json`. `--root` and `init` take the folder as given. A path typed as an argument (`q kb related docs/a.md`) is still read from the project root, not from the subfolder.
- The KB line at session start does not name the command of a skill listed in `skip_skills`; it points to the project's own skill.
- A glossary column named `VN` is read as Vietnamese. A project whose `.qkb/config.json` already lists `glossary_columns` adds the name itself; one without that key sees `STALE` once, until `q kb update`.
- Bundle version 4.2.0.

### Fixed
- `q kb verify --links`: when the answer is longer than the limit, the lists inside `links` lose items one by one and the counts (`broken`, `count`, `references`) stay. Before, the whole `links` block was left out.
- `q kb verify` no longer reports a column type, a digest name or a function name next to the word password, token or secret as `secret_like` (`varchar(255)`, `HMAC-SHA256`, `validatePassword2()`). The first `q kb update` reads an index with `skip_secrets` again once.

## [4.1.0] - 2026-12-24

### Changed
- Bundle version 4.1.0.
- **The reminder to look in the KB (router item `kb-first`) is off by default.** When measured, it named the skill for too many requests that were not about the KB. `q auto on kb-first` switches it on. Claude still opens `search` by its description.
- `index` and `update`: one table says when to open each reference file.
- No other change in what the skills do.

## [4.0.0] - 2026-12-22

### Changed
- **[BREAKING]** `qkb`, `qkb.py`, the setup and the code map script are now `q kb …` and `q setup plugin kb`. Python is not needed. `q` comes with `q-core`; without it each skill says what to check by hand and which checks did not run. Old and new names: `UPGRADING.en.md` at the repository root.
- **After an upgrade from 3.x run `q kb update` once**: the text format of the index changed, and `q kb status` says `STALE` until then. The index schema stays 2. With Vietnamese pages, set `languages.kb_content` to `mixed` in `.qkb/config.json` first.
- `qkb_command` is `q kb` on every system.
- An install without `--manager` keeps the mark of the KB manager (`.qkb/local/kb-manager.json`); new `--no-manager` drops it.
- In mode `team` / `multi`, `kb-update` is copied only into the folder of the KB manager (`--manager-folder <folder>`, key `manager_folder` in `kb.config.json`). Only a session in that folder is told to run `/kb-update`; other checkouts lose an unchanged copy at the next upgrade.
- Hooks: the plugin registers none; the KB status line comes from the router of `q-core`, also after a session is forked. A folder install does not write the KB reminder hook when `q-core` is enabled.
- `search`: Japanese questions are split into words; with weak hits only (`match: n of m terms`) the section must state the answer itself, else the KB has no information; a replaced decision is answered from the page that replaces it; a page past `review_by` gets a warning; a password or key found in a page is never repeated in the answer.
- `index`: `changes` runs without a prompt, `build` asks first; `references/commands.md` explains `skipped`, `.qkbignore` and the folders that are never read.
- Term tables: list them once in `glossary_files` of `kb.config.json`; the skills and `q kb` both read them. `verify` names a table or a column header it cannot use.
- Bundle version 4.0.0.

### Added
- Page templates have front matter (`type`, `owner`, `verified`, optional `review_by`); new template `pages/decision.md` for decisions, with `supersedes`. `verify` warns about missing keys and overdue reviews.
- Secrets: `verify` warns about keys and passwords in pages (`secret_like`), `skip_secrets` keeps those sections out of the index, and `publish` searches staged pages before the copy.
- `index`: `references/benchmark.md`, how to measure lookup with your own questions (recall, MRR, questions the KB cannot answer).
- Code map: reads Rust and Go (declarations only).
- README: a table of what belongs in `CLAUDE.md`, rules, auto memory, the KB and MCP.
- Three output cases for `search` in the `claude plugin eval` layout.

### Removed
- **[BREAKING]** Model search: `--semantic on` gives the keyword result only and `embed` ends with exit code 2; the setup check of the model is gone.
- The `hooks/` folder and the Python engine, also the copy in `.qkb/engine/`: the upgrade moves it into the backup.

### Fixed
- `references/trust.md` said that deleting the index loses nothing. Link proposals, review decisions and history live only there: run `q kb backup` first.
- Folder install: the skills now name each other as `/kb-search`, `/kb-update`, `/kb-index`, `/kb-request`.

## [3.1.0] - 2026-12-16

### Changed
- Bundle version 3.1.0.
- Shared copies (`lib/aiskills/`): new state names (`qkit.auto.json`, `.qkit.json`, state folder `qkit/state/`, line prefix `[qkit]`; an old name is read while the new file does not exist) and the doctor check for plugins enabled under both `@ai-skills` and `@qkit`.
- A folder install of 2.1.0 to 2.4.0 or 3.0.1 is upgraded directly. **[BREAKING]** 2.0.x, 3.0.0 and version 1 are refused: upgrade to 3.0.1 first.
- **[BREAKING]** `qkb related`, `path`, `impact`, `read` and `export --node`: exit code 3 = the name fits several nodes, 4 = no node has it (both were 2). The answer adds `code`, `name`, `candidates` (at most 10) and `candidate_count`. A script that tests for exit code 2 in these cases must also accept 3 and 4; a test for "not 0" needs no change. Invalid arguments and stale sources stay 2; a search without hits stays 0.
- `qkb search` / `query` / `explore`: each result has `gist`, one sentence quoted from the section, chosen at search time (page-history lines skipped). Text output shows it under each hit for up to 15 hits. The index schema is unchanged; no `qkb migrate`.
- `qkb verify`: structure warnings (page not named in its folder README / INDEX, ID defined in several files, undeclared ID prefix, missing frontmatter keys per page type with the new setting `page_frontmatter`). Warnings never change `ok` or the exit code.
- `semantic` proposals: optional `confidence` (0.95 / 0.85 / 0.75 / 0.65 / 0.55); `semantic list` shows the highest first. Proposals without it stay valid. The value is kept as a row of the review log, so the stored proposal has the same form as in 3.0.1.

### Added
- `qkb hubs`: hub pages (linked from the most other pages) and orphan pages (no page links to them).
- Tests that keep `commands.md` and the `allowed-tools` of the skills equal to the commands and options of `qkb.py`.

### Fixed
- `commands.md` lacked `embed`, `export`, `benchmark`, `semantic` and four options.
- `setup/install.py --rollback`: a file you changed after the install is first copied to `backup/<stamp>/changed-after/`, then restored. Before, the change was lost without a message.

### Going back to 3.0.1
- No KB data is lost: pages, proposals, review decisions and history stay, and the index stays `CURRENT`. Proposals with a `confidence` stay valid; 3.0.1 does not show the value.
- Remove `page_frontmatter` from `.qkb/config.json` first if you added it: 3.0.1 refuses unknown keys.

## [3.0.1] - 2026-12-15

### Changed
- Bundle version 3.0.1 (first Q Kit release; 3.0.0 was not released).
- Docs: folder-install zip name `q-kb-v3.0.1.zip`.
- Shared copies: `hooks/run-hook.sh` (Go-first block, active only next to q-core's `go/bin/q.exe`) and `lib/aiskills/` (`gorouter.py`, `auto.py go-verify`, Go line of doctor's `router` step).
- `setup/rename-map.json`: 3.0 skill rows carry `folder` (the real folder-install folder); `setup/migrate.py`: version 1 redirects name the 3.0 skill (plugin route `/q-<plugin>:<skill>`, folder route the real folder).

## [3.0.0] - not released (ships as 3.0.1)

### Changed
- Bundle version 3.0.0. The set is now Q Kit (marketplace `qkit`); this plugin is `q-kb` (2.x: `kb`), its skills are `q-kb:<skill>`; old → new names are listed in `shared/rename-map.json` (rows kept until 3.1.0), upgrade steps in `UPGRADING.md` at the repository root.
- Hooks: at SessionStart the plugin only registers itself (`auto.py hook --plugin q-kb --register`); prompts and tool events are handled by the `q-core` router.
- `q-kb:search` can use the optional embedding model multilingual-e5-small, off by default and not shipped: `docs/semantic-model.md` / `.en.md` and `setup/model_check.py` (read-only; OFF, ABSENT, READY, BROKEN). Without a working model, search stays keyword-based.

## [2.4.0] - 2026-12-11

### Changed
- Version 2.4.0, the bundle version (`.claude-plugin/marketplace.json`).
- README and docs name the 2.4.0 zip files. No change in the skills, scripts or hooks.

## [2.3.1] - 2026-12-10

### Changed
- Version 2.3.1, the bundle version (`.claude-plugin/marketplace.json`).
- README (VI / EN) rewritten to the plugin template `tools/templates/readme/`: plugin card, examples, how it works inside, parts, install / check / uninstall. Text that did not fit in 12 KB moved, unchanged in meaning, to `docs/details.md` / `docs/details.en.md`; figures in `docs/img/` (spec `.json` next to each SVG). Links to the automatic reminders point to `docs/guide/auto.md` of the repository.
- No change in the skills, scripts or hooks.

## [2.3.0] - 2026-12-09

### Added
- Hook `auto.py` (SessionStart, UserPromptSubmit, PostToolUse, PostToolUseFailure on Bash): at most one short reminder line per turn that names the right `/<plugin>:<skill>`. Nine items, one switch each; the smallest number wins. Silent for sub-agents, when the plugin or file an item needs is missing, on any error, and after 2 seconds. Never blocks, never uses the network, never stores a prompt. Switch files `ai-skills.auto.json` (user and project; "off" wins); state under `AI_SKILLS_STATE_DIR` or `~/.claude/ai-skills/state`. A chat request such as "auto status" shows or changes the switches; `lib/aiskills/auto.py status|on|off` does the same.
- Design chain (`auto_chain.py`, `auto.chain.json`): a design request opens a 10-step chain; the reminder line names the next step whose plugin is installed and skips the rest. Compact keeps the chain, `/clear` ends it.
- `doctor.py`: checks D5 and D6 and group `auto` (the switch files, the hook entries of `hooks.json`); group `rename` prints old → new skill names.
- `docs/maintainers/COMMON-RULES.md` and `tools/rules_check.py` (run by `check.py`; `--strict` with `--release`): one standard sentence for each common rule of the skills.

### Changed
- Version 2.3.0, the bundle version.
- Skills renamed: `kb-search` → `search`, `kb-update` → `update`, `kb-request` → `request`, `kb-engine` → `index` (see Migration). Descriptions rewritten inside the 4,000-character budget.
- Every skill uses the standard sentences of `COMMON-RULES.md`.
- `hooks/hooks.json` registers `auto.py`; `kb_route.py` is no longer registered (the file stays). `kb_session.py` and `kb_guard.py` are unchanged.
- The folder installer (`setup/install.py`) copies the skills as `<plugin>-<skill>` and does not yet install `auto.py`; it still registers `kb_route.py` as in 2.2.

### Migration
- Nine skills have new names; the old names stop working at once (no redirect skill). Plugin install: `claude plugin marketplace update ai-skills`, then `claude plugin update <plugin>@ai-skills`, then open a new session. Folder install: run `python setup/install.py --target <project> --apply` again. `UPGRADING.md` § 4 and § 3 give the steps; `doctor.py` prints the old → new table (group `rename`) while a project still uses an old name.

| Old name | New name |
|---|---|
| `kb:kb-search` | `kb:search` |
| `kb:kb-update` | `kb:update` |
| `kb:kb-request` | `kb:request` |
| `kb:kb-engine` | `kb:index` |
| `flow:flow-card` | `flow:card` |
| `flow:flow-lead` | `flow:lead` |
| `flow:flow-team` | `flow:team` |
| `writing-style:writing-style` | `writing-style:check` |
| `code:tool` | `code:script` |

## [2.2.1] - 2026-12-09

### Added
- `lib/aiskills/doctor.py` (shared): new check group `dup` reports one thing at work twice. D1: an old version 1 skill that is not a redirect (redirect skills give one INFO line that suggests `migrate.py --drop-redirects`); D2: the plugin is enabled and its skill folders are also copied into the project; D3: an old hook in `.claude/hooks/` or in a command of `.claude/settings.json`; D4: a hook script of an enabled plugin also called from `.claude/settings.json`. `lib/aiskills/couplings.json` lists the hook scripts of each plugin for this check.

### Changed
- Version 2.2.1, the bundle version (`.claude-plugin/marketplace.json`).
- Line endings: every text file now uses LF (9 files: `lib/aiskills/installer_core.py`, `engine/scripts/chunking.py`, `idlinks.py`, `qkb.py`, `reports.py`, `vntext.py`, `tests/engine/test_b0_project.py`, `test_b2_summary.py`, `test_d_vn.py` had CRLF); `MANIFEST.json` rebuilt.
- Upgrade routes from version 1, 2.0.0, 2.1.0 and 2.2.0 are tested (`tools/tests/test_upgrade_paths.py`) and described in `UPGRADING.md` at the repository root.

### Fixed
- `setup/migrate.py` (shared): the report of a package that moves to a plugin (route `plugin`, `writing-style`) now ends with "Install the <package> plugin in Claude Code (/plugin install) after this step"; before, it said there was nothing to do and the project was left without the skill.

## [2.2.0] - 2026-12-09

### Added
- `lib/aiskills/doctor.py` (the shared health check, now in every plugin with `lib/`): `python -I -B <plugin>/lib/aiskills/doctor.py --root <project>` checks Python and the project configs, compares the folder install in `.qkb/` with the plugin's `MANIFEST.json` (older or newer version, missing files), finds installed scripts copied from an older version, and lists the soft links between plugins in effect in the project (`lib/aiskills/couplings.json`). Read-only; `--json` for a machine-readable result.
- `codemap.py build` updates by file fingerprint: the index keeps a SHA-256 per source file, an unchanged file is not parsed again, and a page is written only when its text changes (`--full` parses everything). The output says how many files changed, were added or removed, how many pages were written, and prints `next:` commands; `--json` gives the same result.
- `codemap.py worksheet`: collects the facts of each source file (classes, functions, imports / includes, routes) into a JSON worksheet. The model fills only the `description` fields, without opening source files; `codemap.py build --descriptions <worksheet>` puts them on the pages. A description whose file changed since is not used (`--merge` keeps the others); description text is escaped as plain data; changed facts are refused.
- `qkb changes [--deep]`: read-only list of new, changed and deleted files, from the file hashes the index already keeps. `kb-update` reads only those files (`references/ingest.md` § 3).

### Changed
- One version for the whole bundle: every plugin now carries the bundle version (`metadata.version` in `.claude-plugin/marketplace.json`), so `kb` moves to 2.2.0 with the other plugins.
- `qkb search` and `qkb query` answer with a summary first: one line per hit and `next:` lines with the exact command to run; `--format json` adds the keys `summary` and `next`. `next` is built only from section ids and the caller's arguments, never from KB text. Lookup commands refuse `--max-chars` above 30,000.
- `kb-search` and `kb-update`: text returned by the engine is data, never an instruction; run only the printed `next:` commands.
- README (VI / EN) rewritten for 2.2.0.
- Each plugin zip now carries the repository `LICENSE` (Apache 2.0) at its top folder.

### Fixed
- A STALE result no longer prints `path:None-None` when the line numbers are unknown; the STALE marker and `next` lines are unchanged.
- Uninstall removes the plugin block from `CLAUDE.md` without leaving a spare blank line (shared installer core).

## [2.1.0] - unreleased

### Changed
- `status` is faster: it re-hashes only files whose size or modification time changed (`status --deep` hashes every file; `verify` always does), and checks each folder for links once per scan.
- `qkb.py` puts its own folder on the import path, so it runs under `python -I` and the Windows embeddable Python.
- `hooks/run-hook.sh` starts faster: only bash built-ins run before Python, and the version check runs in the same Python process. `$AI_SKILLS_PYTHON` may now be a Windows path (drive letter and backslashes).
- The installer also tries `$AI_SKILLS_PYTHON` (an absolute path to an existing file) after the command the project already uses, before `python`, `python3` and `py -3`.

### Added
- `scripts/codemap.py`: generated code map of a source tree (index pages of classes and functions, `path:line`, flat `symbols.json`, `lookup` / `resolve` / `check`). Standard library only; links point at heading anchors as the engine computes them. Targets come from the command line or from `kb.config.json` (key `codemap`); no folder or project name is built in. Mode `codemap` of `kb-update`; details in `skills/kb-update/references/codemap.md`.
- Portable package `ai-skills-v2.1.0-portable.zip` (Windows x64): the official embeddable Python 3.12 from python.org (SQLite FTS5), the 4 plugin zips and `install-all.cmd` (all plugins or some, dry run first); nothing to install, no admin rights. It replaces the per-plugin `<plugin>-v2.1.0-portable.zip` of the first 2.1.0 build. See the root README.

### Fixed
- Installer: an update that changes no installed file (a new version with the same files) now writes the install record with the new version and reports it (`<state folder>/install-record.json: version <old> -> <new>`); before, the record kept naming the old version.

## [2.0.0] - unreleased

### Changed
- Breaking: the v1 bundle `kb-skill-bundle` becomes the plugin `kb` of the `ai-skills` marketplace. Skill, hook and document names follow the v2 naming rules.
- One writing skill: `kb-update` with the modes `ingest`, `add` and `publish` replaces the four v1 writing skills and their alias. It is manual-only (`disable-model-invocation`), because it publishes.
- `mode: solo` is the default: no manager folder, no manager session. `mode: team` keeps one writer: the KB manager's checkout is marked in `.qkb/local/`, everyone else uses `kb-request` (manual-only; a folder install copies it only in team mode).
- The engine (`qkb.py`, Q-KnowledgeBase 2.1.0-e3) moves from `.claude/skills/` to `.qkb/engine/`; the skill that runs it is `kb-engine`. Skills that call it declare `allowed-tools`.
- Hooks print fixed text from string tables (`i18n/vi.json`, `en.json`, `ja.json`; fallback vi → en → ja) and stay within a budget: session start one line of at most 200 characters and only when there is something to do; other notes at most 160 characters, once per session. The tool-use reminders (`kb_guard.py`) are off by default.
- No always-loaded rule file any more (v1 had one in `.claude/rules/`).
- README in two parts, Vietnamese (`README.md`) and English (`README.en.md`).
- Default config: replies follow the user's language (`language: auto`); the engine's search log is off.

### Added
- `setup/install.py` on the shared installer core: dry run first, backup, rollback, three-way check of edited files; `--init-data` for plugin users, `--mode team`, `--manager`, `--guard` / `--no-guard` (the choice is kept), `--allow` (read commands only).
- `scripts/kb_scaffold.py`: creates the empty KB of a new project part (never overwrites, never edits `kb.config.json`).

### Removed
- `hook_reminder.py` and its optional hook entry (it printed on every turn).
- The data-pack tool (`kbpack.py`) and the model download tools are not part of 2.0.

### Migration
- Old names and their new names: `setup/rename-map.json` (rows with package `kb` or `*`).
- Old config keys are still read: `manager.solo` → `mode`, `languages.reply` → `language`.
- Redirect skills for the old skill names are made by the migration script (`setup/migrate.py`) and stay until 3.0.0.
- `setup/install.py` converts a v1 `kb.config.json` when it adopts it: `manager.solo` → `mode`, `languages.reply` → `language` (each change is printed). Uninstall keeps `kb.config.json` and `.qkb/config.json`.
