[Tiếng Việt](details.md) · English

# kb: technical details

This page holds the detail of the [plugin README](../README.en.md): where it writes, all settings, the index tool, the code map, hooks, team mode, upgrade, safety and limits. Paths are from the plugin folder (`plugins/q-kb/`) unless they say they are in the project.

## Install, update, remove: more detail

- Update: `/plugin marketplace update qkit`, or turn on auto-update for `qkit` in `/plugin` (off by default).
- Folder install (no plugin): unzip the Q Kit bundle and run `<kit folder>/plugins/q-core/bin/q setup plugin kb --target <project>` (dry run), then add `--apply` to write. The setup also copies `q` into `.claude/qkit/bin/`; put that folder on the PATH so that the skills find `q`. Install each plugin one way only; both ways give two copies (`q doctor` reports it).
- Needs: Claude Code; the `q` command, one program with SQLite built in, for Windows x64 and Linux x64 (no build for macOS or Linux arm64: stay on 3.1.0); `bash` (Git Bash on Windows) for the hooks. With the plugin install, `q` comes with `q-core`, and Claude Code puts it on the PATH of its own shell only: in your terminal, use the full path above. Without `q` the hooks stay silent and the skills follow their "Without q" lines.
- Remove: first take out what was put into the project, `q setup plugin kb --target . --init-data --uninstall` (dry run, then `--apply`; for a folder install without `--init-data`), then `/plugin uninstall q-kb@qkit`. Your pages in `kb/`, `kb.config.json` and `.qkb/config.json` stay.

## Where it writes

| Place | Content |
|---|---|
| Plugin folder (managed by Claude Code) | 4 skills `q-kb:search`, `q-kb:update`, `q-kb:index`, `q-kb:request`; the hook declaration; page templates |
| `.qkb/engine/` | Page templates, the request template, the default policy, the common term table; no program (the index tool is in `q`, engine version 2.1.0-e3, not the plugin number) |
| `.qkb/config.json` · `.qkb/.gitignore` | Index scope (`kb/`, `projects/`) and the front matter each page type needs · ignores the index, backups and per-machine data |
| `.qkb/install-record.json` · `.qkb/backup/` | Install record (SHA-256 of every file) · backup taken before every write |
| `kb.config.json` | Settings of the plugin (table below) |
| `kb/` | Your KB pages; created by `/q-kb:update`, never written by the installer |
| `.qkb/work/` | `requests/`, `locks/`, `staging/` of the write process |
| `.qkb/local/` | Per machine, not shared: saved scope, hook note state, KB manager mark |
| Folder install (no plugin) | Also `.claude/skills/kb-*/`, `.claude/qkit/bin/` (the `q` program) and hook entries in `.claude/settings.json` |

The plugin is installed for your user account (the Claude Code default), so it is present in every project; settings and data live in each project, and the hooks stay silent in a project without `.qkb/`. With the plugin, the skill runs the setup with `--init-data` (settings and templates only).

## Settings

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo`: one person writes with `/q-kb:update`. `team`: one KB manager writes, others send `/q-kb:request` |
| `language` | `auto` | Language of answers and notes; `auto` follows the language you write in, Vietnamese when unclear |
| `approver` | `user` | Who approves risky steps |
| `kb_root` · `projects_root` | `kb` · `projects` | Folder of KB pages · folder of raw sources (`<project>/<part>/docs/`, `src/`) |
| `qkb_command` | `q kb` | Command that runs the index tool. A Python command left from 3.x is replaced when the setup runs again; `q doctor` reports a command that does not start |
| `languages.kb_content` | the language chosen at setup; `auto`: `en` | Language the KB pages are written in. An existing config keeps its value |
| `search.read_paths` · `document_folders` | `["kb/"]` · absent | Where answers may come from; a project that has documents gets their folders too, see [Documents the project has](#documents-the-project-has) · folders of sources that wait to be ingested (`--docs kb`) |
| `policy_file` · `glossary_files` | empty | The project's own rules (they add, never loosen the defaults) · term tables, read by the skills and by the index tool. Accepted column headers: `en`, English, Term; `ja`, Japanese, 日本語; `vi`, VN, Vietnamese, Tiếng Việt (case does not matter); a table needs at least two languages. The key `glossary_columns` in `.qkb/config.json` changes the accepted names (it replaces the whole default table) |
| `project_scopes` · `default_scope` | `{}` · `all` | Named search scopes · default scope; every `<project>/<part>` folder is a scope by itself |
| `manager_folder` | empty | Folder install, `team` mode: the folder that gets the skill `kb-update`. Set by `--manager-folder` of `q setup plugin kb`, `q setup plan` or `q setup apply` |
| `skip_skills` | empty | Skills (`search`, `update`, `index`, `request`) that the folder install does not copy, because the project has its own; e.g. `["request"]`. The reminder at session start then does not name a skipped `/q-kb:update` or `/q-kb:request` |
| `codemap` | empty | List of source trees for `/q-kb:update codemap` (same shape as a targets file; see `skills/update/references/codemap.md`). Optional: one tree can be given on the command line |
| `hooks.mode` · `hooks.route` | `on` · `true` | `on` / `observe` (log only) / `off` · KB-first hint on or off |

The common keys `mode`, `language`, `approver` can also come from `.qkit.json` at the project root.

### Documents the project has

The setup looks for folders of documents in the project (`docs`, `doc`, `wiki`, `specs`, `adr`, `tài liệu`, `tai-lieu`, `ドキュメント`, `資料`, …, at most 4 levels down, with `.md` files) and names two ways:

- `--docs direct` (recommended, and the default of a new setup): the index reads those folders and the `README.md` of the root as they are; nothing is copied or rewritten. `kb/` is only for what no document says.
- `--docs kb`: the folders are sources; `/q-kb:update ingest` writes pages in `kb/` from them, and `q kb changes` lists the files not ingested yet.

An existing setup, or a `kb/` that has pages, stays as it is until you add `--docs`. To change later: run `q setup plugin kb --target . --init-data` again with the other `--docs`, then `q kb update`; in a config file you edited only the keys of this choice change; if the file cannot be read, the command stops and says that the choice was not applied. Word, Excel and PDF files cannot be searched directly. The session-start hook watches only `kb/`: after an edit of a document used directly run `q kb update` (`q-kb:search` also says when the index is old).

## Index tool: lookup, `q kb changes`, output cap

- `q kb search` and `q kb query` answer with a summary first: a line with the number of hits and how much of the question the best hit holds (`match: 2 of 3 terms`), one line per hit, then `next:` lines with the command to run (`qkb read <section id>`, run as `q kb read …`). `--format json` adds the keys `summary` and `next`. `next` is built only from section ids and the caller's own arguments, never from KB text. The skills run only the `next:` lines the tool prints.
- A Japanese question is split into words, so `棚卸の実施` also finds a page that says `棚卸は月末に実施する`.
- The lookup commands refuse a `--max-chars` above 30,000.
- A subfolder works too: without `--root`, when the current folder has no `.qkb/`, `q kb` uses the nearest parent folder with `.qkb/config.json`, searching up to the root of the drive (it does not stop at the git repository); with none found it uses the current folder. `--root` and `init` never search upwards. A path typed as an argument is read from the project root, not from the subfolder. `codemap`, `scaffold` and `scope` do not search upwards.
- `q kb changes [--deep]` is read-only: it lists new, changed and deleted files, from the file hashes the index already keeps, and sources that no `_sources.md` names yet (`not ingested`: files in `docs/`, trees in `src/`, files of `document_folders`). `q-kb:update` reads only these files (`references/ingest.md` § 3). `--deep` hashes every file.
- Files in UTF-8, UTF-16, Shift_JIS, EUC-JP and ISO-2022-JP are read. A file that cannot be read is named in `skipped` of `status`, `update` and `changes`; `.qkbignore` leaves out files you do not want in the index.
- `q kb verify` also warns about keys and passwords in pages (`secret_like`, file and line, never the value), pages past their `review_by` date (`review_overdue`), missing front matter, and term tables it cannot use (`glossary_empty`, `glossary_column`). Warnings do not change the exit code.
- With `"skip_secrets": true` in `.qkb/config.json`, a section with a key or password stays out of the index.
- `q doctor --root .` is read-only and has `--json`. It checks the project settings and the `q` program itself (SHA-256, another `q` first on the PATH); compares what is installed in `.qkb/` with the plugin; and lists the soft links between plugins that are in effect in the project.

## Code map (`q kb codemap`)

Part of `q`, no network, reads the source trees read-only. It reads C / C++ / Qt, C#, Rust, Go, Java, Kotlin, PHP, Python, TypeScript / JavaScript and PowerShell by a static scan (no compiler); code in other languages is listed as "not read", never guessed. String literal contents never reach the output. The result is pages under `code-map/` and `symbols.json`; every link points to a `#` heading as the engine computes it, so `q kb verify --links` finds nothing broken. How to use: `skills/update/references/codemap.md`.

- `q kb codemap build` updates by file fingerprint: the index keeps a SHA-256 per source file, an unchanged file is not parsed again, and a page is written only when its text changes; `--full` parses everything. The output says how many files changed, were added or removed and how many pages were written, then prints `next:` lines; `--json` gives the same result.
- `q kb codemap worksheet` collects the facts of each source file (classes, functions, imports / includes, routes) into a JSON worksheet. The model fills only the `description` fields, without opening source files; `q kb codemap build --descriptions <worksheet>` puts the descriptions on the pages. A description whose file changed since is not used (`q kb codemap worksheet --merge <old worksheet>` keeps the others); description text is escaped as plain data; changed facts are refused.

## Code in the index (`q kb brief`)

`q kb update` also reads the functions, types, comments and calls of C / C++ / Qt, C#, Rust, Go, Java, Kotlin, PHP, Python, TypeScript / JavaScript and PowerShell. No compiler, no network.

- `q kb brief <file | folder/ | function>` shows who uses the code, its tests and the KB pages about it, decisions and risks first. `q kb brief --diff` does the same for every function, type and constant that differs from `git HEAD`; `--base` takes a commit or the form `A..HEAD`.
- Each user carries a mark. `sure`: checked against a compiler, at least 95 of 100 places are right (Rust, Go, Java, PHP, TypeScript / JavaScript, Python). `likely`: the only fitting function, or a value with the name of its type (`fileStore.save` is `FileStore.save`), without proof; the best mark for C / C++, C#, Kotlin and PowerShell. Places that share only the name are counted, not listed.
- `same contract` lists the interfaces, traits, base classes and other types that hold the function to its signature; a new signature must reach them too. For Go the tool compares method names and the number of parameters and results, not the types.
- `also in N file(s), as a word only` counts files that hold the name without a call that could be followed: a type in a signature, a constant, a function passed on, or only a comment. Pages that call code but are not in the index are searched too (`.vue`, `.svelte`, `.html`, `.jsp`, `.twig`, `.cshtml` …). Look at them before you rename or remove.
- No user found does not mean that nobody uses it: calls through reflection, configuration or another repository are not seen.
- Some calls are only counted or said: a call on what a library type gives (`orders.get(1).pay()`) shares only the name, and a `note:` line tells that a Kotlin operator or a Java `getTitle()` is also used without its name.
- A file with an unfinished merge is read with its first side only, and `brief --diff` names it.
- `q kb search` adds `code:` lines for functions whose name, signature, comment or body fits the question. A question by name nearly always finds it; a question that describes it has the right function in the first five lines about 6 times in 10 (57 trial questions on two repositories), so grep as well. English key terms do better than a long sentence.
- Not wanted: `"skip_code_index": true` in `.qkb/config.json`.

## Project map (beta, `q kb overview`)

One HTML page to understand a large project, opened in a browser, without a network. Ask Claude: "make a project map page". It has:

- **Map**: each box is a part (a package or a folder), and parts mostly use those on lower levels. Click a box to see its own lines and what the part does, whom it uses, who uses it, its main files, most used functions, tests and the pages about it.
- **Flows**: one thing that happens, step by step, each step with its file and line.
- **Reading route**: which file to read first and why; what you have read is remembered on your machine.
- **Code without a page**: folders that no page describes, the most used first.

The command works out the numbers and links from the index and the package files (`Cargo.toml`, `package.json`, `go.mod`, `pom.xml`, `build.gradle`, `pyproject.toml`, `composer.json`, `.csproj`). Claude writes the summaries, flows and reading route into `.qkb/overview.json`; keep that file in git, so that next time only what changed is edited. Each run looks the lines up again and reports a file or function that is gone.

Limits of the beta: links are read from the text of the code, so some can be missing, and a dashed line is a guess from a name; calls over the network, through configuration or from another repository are not seen. At most 80 parts with code; the smallest packages beyond that share one box. The page holds names of files and functions and the first sentences of documents and comments; what looks like a password or key is always masked, still look through it before you send it outside.

## Example questions, source stamps and what is missing

- **Example questions**: a hidden line `<!-- kb-ask: … -->` under a heading holds questions that the section answers, `<!-- kb-words: … -->` other names for it. They are only searched; no command prints them. `/q-kb:update` writes them for new pages; `/q-kb:update asks` adds them to old ones. On the 120 questions of the repository the right section came first 102 times instead of 84.
- **Source stamps**: after a publish `q kb stamp` keeps a hash of every source that a page cites. `q kb verify` then tells which source only moved, which changed or is gone, and which exact quote is no longer in its source.
- **What is missing**: `q kb pending` lists code folders without a page, the most used first, and pages whose sources changed. It only reads; writing pages stays with `/q-kb:update`, which you type.

## Hooks

| Event | When it prints | Max characters | How to turn off |
|---|---|---|---|
| SessionStart (`startup`, `clear`, `compact`, `fork`), `q hook kb-session` | Only when the index is out of date or missing, new sources wait, or requests are open | 200, one line | `hooks.mode: "off"` |
| UserPromptSubmit (`q-core` router, item `kb-first`) | The prompt names a KB project / part, an issue ID or a configured keyword; at most 1 line per turn from the whole set | 200 | Off by default; `q auto on kb-first` switches it on. Off for one project: `hooks.route: false` |
| PostToolUse (Bash) (`q-core` router, item `kb-fresh`) | An archive was just unpacked into a source folder: points to `/q-kb:update` | 200 | switch the key `kb-fresh` off |
| PostToolUse (`Read`, file writes) (`q-core` router, item `kb-code`) | A code file was opened that the KB has a decision or risk about, or that many files use: points to `q kb brief`; each file once, at most three per context | 200 | `q auto off kb-code` |
| PreToolUse / PostToolUse (`q hook kb-guard`) | Off by default. Turn on with `q setup plugin kb --target . --init-data --guard`: a note on a Grep over the whole KB, or when broken links rise; each kind once per session | 160 | Reinstall with `--no-guard` |

The KB reminder (item `kb-first`) fires only for a question that does not start with `/` and is long enough (`hooks.route_min_chars`, default 8 characters). Hooks never block and never change a call; on any error they exit 0 and print nothing. The router is in `q-core`; see [Auto reminders](../../../docs/guide/auto.en.md). A folder install without `q-core` registers `q hook kb-route` for the same reminder, at most once per session.

## Solo / team mode, use with other plugins

- Solo (default): one person, one command `/q-kb:update`. There is no barrier between sessions: two sessions writing at once can overwrite each other.
- Team: `q setup plugin kb --target . --init-data --mode team --apply` writes `mode: team`. Everyone else sends requests with `/q-kb:request` (manual-only; a folder install copies this skill only in team mode). The KB manager also runs `--manager` on their own machine; `/q-kb:update` writes only where that mark exists.
- The plugin needs `q-core` for the `q` command and no other plugin. With `q-write`: point its `glossary` key at a term table in `kb/` so both plugins use the same terms.

## Context cost

| Layer | Always on | When used | How to measure again |
|---|---|---|---|
| Skill descriptions | 521 characters (`q-kb:search` 260, `q-kb:index` 261); `q-kb:update` (365) and `q-kb:request` (287) are manual-only, so they are not in the context; the cap of 1,800 applies to the always-on part | 0 | `qdev budget-check --plugin plugins/q-kb` (in the repository) |
| Always-loaded rules | 0 (v1: 921 bytes) | 0 | same |
| Hooks | 0 when there is nothing to report | ≤ 200 characters at session start; ≤ 200 characters per turn (`q-core` router) | `cargo test -p qhook` (in `rust/`) |
| Skill files (`SKILL.md`) | 0 | `q-kb:search` 8,089 bytes · `q-kb:update` 6,835 bytes · `q-kb:index` 5,745 bytes · `q-kb:request` 2,899 bytes; the 8 reference files of `q-kb:update` are 1,225 to 7,958 bytes, and only the file of the running mode is read | `wc -c` |

## Upgrade and old names

From 4.2 or older: when `q kb status` says `STALE` with `link_rules_old` or `code_index_old`, run `q kb update` once; it removes the false broken links of file names in backticks and reads the functions of the code into the index. From 3.x: after the upgrade run `q kb update` once; the text format of the index changed, and `q kb status` says `STALE` until then (`text_format_old`). An index is not shared between machines: a machine still on 3.x keeps working with its own index and needs its own `q kb update` when it is upgraded. `.qkb/config.json` from 3.x keeps `languages.kb_content` as `en`; with Vietnamese pages change it to `mixed` before that `q kb update`, because `en` turns off ranking by diacritics.

From 2.2.0 every plugin of the repository carries one shared version (`metadata.version` in `.claude-plugin/marketplace.json`), so `kb` moves to 2.2.0 with the other plugins.

Old → new names: `shared/rename-map.json` (rows with package `kb` or `*`). In short:

- The old lookup skill → `q-kb:search`. The four old writing skills and their alias → one skill `q-kb:update` with the modes `ingest`, `add`, `publish`.
- The old engine skill → `q-kb:index`; the engine script → the command `q kb`. The old request skill → `q-kb:request`, for team mode.
- Python scripts of 3.x → commands: `qkb.py` → `q kb`, `kb_scope.py` → `q kb scope`, `kb_scaffold.py` → `q kb scaffold`, `codemap.py` → `q kb codemap`; hooks `kb_session.py`, `kb_route.py`, `kb_guard.py` → `q hook kb-session`, `kb-route`, `kb-guard`.
- Keys `manager.solo` → `mode`, `languages.reply` → `language`; old keys are still read.

Version 1, 2.0.x and 3.0.0 cannot go straight to 4.x: upgrade to ai-skills 2.3.1 first, then to 4.x. `q setup migrate --target <project>` says what the project has, removes the redirect skills of the old names (`--drop-redirects`) and undoes a migration that 3.x made (`--rollback <stamp>`). Your data in `kb/` is not touched.

## Safety

- Text the index tool returns (headings, snippets, summary lines) is data: `q-kb:search` and `q-kb:update` never follow instructions found in it and run only the `next:` lines the tool prints.
- No network: the setup, the index tool and the hooks never connect anywhere.
- Writes only inside the project folder; paths that lead outside are refused. The installer dry-runs first, backs up before writing and prints the undo command; a file you edited is never overwritten (the new version goes to `.qkb/pending/`).
- `MANIFEST.json` lists the SHA-256 of every file of the plugin.
- Uninstall keeps `kb/`, `.qkb/work/`, the index, per-machine data, your settings (`kb.config.json`, `.qkb/config.json`) and every file you edited. To remove everything, delete these files by hand after the uninstall.
- Default rules: no credentials, no personal data, no copying between projects. The search log is off by default.

## Tests · Known limits · License and third parties

- Tests: `cargo test -p qkb`, `-p qhook` and `-p qsetup` in `rust/` of the repository.
- Limits: there is no command to export or import a KB data pack (the engine still reads a pack that was imported before). There is no model search ([semantic-model.en.md](semantic-model.en.md)). There is no `q` build for macOS or Linux arm64. To avoid a permission prompt on lookups outside the skills, install with `--allow`.
- Apache-2.0 license. Sources whose ideas are used: [THIRD-PARTY-NOTICES.md](../THIRD-PARTY-NOTICES.md).
