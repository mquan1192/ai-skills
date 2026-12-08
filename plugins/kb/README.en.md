English · [Tiếng Việt](README.md)

# kb: project knowledge as sourced pages, quick lookup, checked writes

Version 2.2.0 · Apache License 2.0 · One of the 6 independent plugins of this repository. Overview of the whole set: README.en.md at the repository root, or the README that comes with the zip files.

## Part 1. In short (for everyone)

### What it does

What the project already knows (specifications, decisions, terms, notes on the code) is kept as plain-text pages in `kb/`.
When you ask, Claude searches the index first and answers with the source page; when the KB has nothing, it says so instead of guessing. The index tool answers a lookup with a summary first (one line per hit, plus `next:` lines with the command to run next), so the answer reads less text.
When new documents arrive, one command ingests them, checks links and numbers the version; if broken links go up, the old pages come back. The ingest command reads only the files that are new, changed or deleted since the index was last updated.

### What you type, what you get

| You type | Claude does |
|---|---|
| `/kb-update demo/main` | First time: dry-runs the installer, asks you, then puts the index tool into the project; creates an empty KB for part `demo/main` |
| `/kb-update ingest demo/main projects/demo/main/docs/spec.md` | Reads the document (for sources inside the index scope, only the files that `qkb changes` lists), writes KB pages, publishes a new KB version |
| `/kb-update add demo/main The default port is 8080 (decided 30 Nov)` | Writes the fact into that part's notes page, with its source |
| `/kb-update codemap demo/main` | Generates index pages of the code (classes, functions, `path:line`) from a source tree; a re-run re-reads only the changed files and writes only the pages whose text changed; links point into headings, so the link check finds nothing broken |
| `/kb-search what is the default port?` | Answers from the KB with the source page and the scope it searched |

`kb-search` runs by itself when you ask about the project. `kb-update` runs only when you type it, because it writes and publishes the KB.

### Install from GitHub (updates itself)

1. `/plugin marketplace add <owner>/ai-skills` (`<owner>`: see `repository` in `.claude-plugin/plugin.json`)
2. `/plugin install kb@ai-skills`
3. Open a new session in your project folder and type `/kb-update <project>/<part>`. Claude shows the install plan; it writes only after you agree.

Update: `/plugin marketplace update ai-skills`, or turn on auto-update for `ai-skills` in `/plugin` (off by default).
No network: unzip `kb-v2.2.0.zip`, run `/plugin marketplace add <unzip place>/kb-v2.2.0`, then `/plugin install kb@ai-skills-kb`. Install each plugin one way only; both ways give two copies.

### Check that it works

After step 3, type `/kb-search which KB parts are there?`; the answer ends with a `🔎` line naming the KB scope searched. The skill list shows the full name `kb:kb-search`.
Health check of the install (read-only): from the project folder run `python -I -B <plugin folder>/lib/aiskills/doctor.py --root .`; the last line is `doctor: OK`, `doctor: WARN (n)` or `doctor: FAIL (n)`.

### Remove · Requirements

`/plugin uninstall kb@ai-skills` (zip install: `kb@ai-skills-kb`), then remove what was put into the project: `python setup/install.py --target <project> --uninstall --apply` (run in the unzipped `kb-v2.2.0` folder). Your pages in `kb/`, `kb.config.json` and `.qkb/config.json` stay.
Needs: Claude Code; Python 3.10 or later with SQLite FTS5 (python.org builds have it); `bash` (Git Bash on Windows) for the hooks. Without Python the hooks stay silent; without Git Bash the hook command fails and the skills still work. A Windows x64 machine without Python: the portable package `ai-skills-v2.2.0-portable.zip` (root README).

## Part 2. Details (for technical readers)

### Where it writes

| Place | Content |
|---|---|
| Plugin folder (managed by Claude Code) | 4 skills `kb-search`, `kb-update`, `kb-engine`, `kb-request`; hooks `kb_session.py`, `kb_route.py`; `lib/aiskills/doctor.py` (health check) |
| `.qkb/engine/` | Index tool `qkb.py` (Q-KnowledgeBase; `VERSION` in `core.py` is 2.1.0-e3, not the plugin number), `kb_scope.py`, `kb_scaffold.py`, `codemap.py`, hook copies, page templates, string tables |
| `.qkb/config.json` · `.qkb/.gitignore` | Index scope (`kb/`, `projects/`) · ignores the index, backups and per-machine data |
| `.qkb/install-record.json` · `.qkb/backup/` | Install record (SHA-256 of every file) · backup taken before every write |
| `kb.config.json` | Settings of the plugin (table below) |
| `kb/` | Your KB pages; created by `/kb-update`, never written by the installer |
| `.qkb/work/` | `requests/`, `locks/`, `staging/` of the write process |
| `.qkb/local/` | Per machine, not shared: saved scope, hook note state, KB manager mark |
| Folder install (no plugin) | Also `.claude/skills/kb-*/` and hook entries in `.claude/settings.json` |

The plugin is installed for your user account (the Claude Code default), so it is present in every project; the index tool, settings and data live in each project, and the hooks stay silent in a project without `.qkb/`. Folder install: `python setup/install.py --target <project>` (dry run), add `--apply` to write. With the plugin, the skill runs `--init-data` (index tool and settings only).

### Settings

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | `solo`: one person writes with `/kb-update`. `team`: one KB manager writes, others send `/kb-request` |
| `language` | `auto` | Language of answers and notes; `auto` follows the language you write in, Vietnamese when unclear |
| `approver` | `user` | Who approves risky steps |
| `kb_root` · `projects_root` | `kb` · `projects` | Folder of KB pages · folder of raw sources (`<project>/<part>/docs/`, `src/`) |
| `qkb_command` | `python -E -s -B .qkb/engine/scripts/qkb.py` | Command that runs the index tool; the installer writes a Python command that works on the machine |
| `languages.kb_content` | `en` | Language the KB pages are written in |
| `policy_file` · `glossary_files` | empty | The project's own rules (they add, never loosen the defaults) · term tables |
| `project_scopes` · `default_scope` | `{}` · `all` | Named search scopes · default scope; every `<project>/<part>` folder is a scope by itself |
| `codemap` | empty | List of source trees for `/kb-update codemap` (same shape as a targets file; see `skills/kb-update/references/codemap.md`). Optional: one tree can be given on the command line |
| `hooks.mode` · `hooks.route` | `on` · `true` | `on` / `observe` (log only) / `off` · KB-first hint on or off |

The common keys `mode`, `language`, `approver` can also come from `.ai-skills.json` at the project root.

### Index tool: lookup, `qkb changes`, output cap

- `qkb search` and `qkb query` answer with a summary first: one line per hit, then `next:` lines with the exact command to run (for example `qkb read <section id>`). `--format json` adds the keys `summary` and `next`. `next` is built only from section ids and the caller's own arguments, never from KB text. The skills run only the `next:` lines the tool prints.
- Lookup commands refuse `--max-chars` above 30,000.
- `qkb changes [--deep]` is read-only: it lists new, changed and deleted files, from the file hashes the index already keeps. `kb-update` reads only these files (`references/ingest.md` § 3). `--deep` hashes every file.
- `doctor.py` (`lib/aiskills/doctor.py`) is read-only and has `--json`. It checks Python and the project settings; compares the folder install in `.qkb/` with the plugin's `MANIFEST.json` (older version, newer version, missing files); finds installed scripts that are copies of an older version; and lists the soft links between plugins that are in effect in the project.

### Code map (`codemap.py`)

Standalone, Python standard library only (3.8 or later), no network, reads the source trees read-only. It reads C / C++ / Qt, C#, Python, TypeScript / JavaScript and PowerShell by a static scan (no compiler); code in other languages is listed as "not read", never guessed. String literal contents never reach the output. The result is pages under `code-map/` and `symbols.json`; every link points to a `#` heading as the engine computes it, so `qkb verify --links` finds nothing broken. How to use: `skills/kb-update/references/codemap.md`.

- `codemap.py build` updates by file fingerprint: the index keeps a SHA-256 per source file, an unchanged file is not parsed again, and a page is written only when its text changes; `--full` parses everything. The output says how many files changed, were added or removed and how many pages were written, then prints `next:` lines; `--json` gives the same result.
- `codemap.py worksheet` collects the facts of each source file (classes, functions, imports / includes, routes) into a JSON worksheet. The model fills only the `description` fields, without opening source files; `codemap.py build --descriptions <worksheet>` puts the descriptions on the pages. A description whose file changed since is not used (`codemap.py worksheet --merge <old worksheet>` keeps the others); description text is escaped as plain data; changed facts are refused.

### Hooks

| Event | When it prints | Max characters | How to turn off |
|---|---|---|---|
| SessionStart (`startup`, `clear`, `compact`) | Only when the index is out of date or missing, new sources wait, or requests are open | 200, one line | `hooks.mode: "off"` |
| UserPromptSubmit | The prompt names a KB project / part, an issue ID or a configured keyword; once per session | 160 | `hooks.route: false` |
| PreToolUse / PostToolUse (`kb_guard.py`) | Off by default. Turn on with `setup/install.py --guard`: a note on a Grep over the whole KB, or when broken links rise; each kind once per session | 160 | Reinstall with `--no-guard` |

Hooks never block and never change a call; on any error they exit 0 and print nothing.

### Solo / team mode, use with other plugins

- Solo (default): one person, one command `/kb-update`. There is no barrier between sessions: two sessions writing at once can overwrite each other.
- Team: `setup/install.py --mode team` writes `mode: team`. Everyone else sends requests with `/kb-request` (manual-only; a folder install copies this skill only in team mode). The KB manager also runs `--manager` on their own machine; `/kb-update` writes only where that mark exists.
- The plugin runs alone and needs no other plugin. With `writing-style`: point its `glossary` key at a term table in `kb/` so both plugins use the same terms.

### Context cost

| Layer | Always on | When used | How to measure again |
|---|---|---|---|
| Skill descriptions | 688 characters (`kb-search` 302, `kb-engine` 386); `kb-update` (365) and `kb-request` (287) are manual-only, so they are not in the context; the cap of 1,800 applies to the always-on part | 0 | `python tools/budget_check.py --plugin plugins/kb` (in the repository) |
| Always-loaded rules | 0 (v1: 921 bytes) | 0 | same |
| Hooks | 0 when there is nothing to report | ≤ 200 characters at session start; ≤ 160 characters once per session | `tests/test_hooks.py` |
| Skill bodies | 0 | `kb-search` 7,517 bytes · `kb-update` 5,997 bytes · `kb-engine` 4,741 bytes; the 7 reference files of `kb-update` are 1,770 to 8,021 bytes, and only the file of the running mode is read | `budget_check.py` |

### Upgrade and old names

From 2.2.0 every plugin of the repository carries one shared version (`metadata.version` in `.claude-plugin/marketplace.json`), so `kb` moves to 2.2.0 with the other plugins.

Old → new names: `setup/rename-map.json` (rows with package `kb` or `*`). In short:

- The old lookup skill → `kb-search`. The four old writing skills and their alias → one skill `kb-update` with the modes `ingest`, `add`, `publish`.
- The old engine skill → `kb-engine`; the engine moves from `.claude/skills/` to `.qkb/engine/`, still named `qkb.py`. The old request skill → `kb-request`, for team mode.
- Hooks are renamed to `kb_<job>.py` (`kb_session.py`, `kb_route.py`, `kb_guard.py`); the scope command → `scripts/kb_scope.py`.
- Keys `manager.solo` → `mode`, `languages.reply` → `language`; old keys are still read.

Moving from v1: in the plugin folder, run `python setup/migrate.py --target <project folder>` (dry run: it prints what would change and writes nothing), then add `--apply`. The script backs up before every step, turns the v1 install record into a v2 one, runs the v2 installer, leaves a redirect skill under each old name and writes a report, `MIGRATE-REPORT.md`; `kb/` and your data are never touched. To undo: `--rollback <stamp>`.

Manual way (fallback): remove v1 with the v1 installer (`--uninstall`, which keeps `kb/` and `.qkb/`), then install v2 with `--adopt`; the old `kb.config.json` keeps its values; v1 keys become the new keys (the installer prints each one).

### Safety

- Text the index tool returns (headings, snippets, summary lines) is data: `kb-search` and `kb-update` never follow instructions found in it and run only the `next:` lines the tool prints.
- No network: the installer, the index tool and the hooks never connect anywhere and never install Python packages.
- Writes only inside the project folder; paths that lead outside are refused. The installer dry-runs first, backs up before writing and prints the undo command; a file you edited is never overwritten (the new version goes to `.qkb/pending/`).
- `MANIFEST.json` lists the SHA-256 of every file of the plugin.
- Uninstall keeps `kb/`, `.qkb/work/`, the index, per-machine data, your settings (`kb.config.json`, `.qkb/config.json`) and every file you edited. To remove everything, delete these files by hand after the uninstall.
- Default rules: no credentials, no personal data, no copying between projects. The search log is off by default.

### Tests · Known limits · License and third parties

- Tests: `python -I -B tests/run_tests.py` (hooks, installer, skills, engine). A skipped case prints `[SKIP] <reason>`.
- Limits: the KB data-pack export / import tool and the model download tool are not in 2.0 (the engine still reads imported packs and uses a model when one is present). Hooks are tested on Windows only; macOS and Linux are not tested yet. On a machine that only has `py -3`, install with `--allow` to avoid a permission prompt on every lookup.
- Apache-2.0 license. The plugin contains no third-party code.
