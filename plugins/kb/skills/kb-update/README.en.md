[Tiếng Việt](README.md) · English

# kb-update: write to the KB with checks, publish a new version

A skill of the `kb` plugin, version 2.1.0. Paths in this README are relative to the plugin folder (`plugins/kb/`) unless they are said to be in the project.

## 1. What it does, when to use it

`kb-update` is the only skill that writes the KB. It turns new documents or code into KB pages, adds facts you state or have verified, generates code index pages, and publishes a new KB version. Every publish has a link check: when the number of broken links goes up, the skill puts the KB back as it was and gives no version number.

The first time it is used in a project, it also sets up the index engine there (installer dry run, your agreement, then the write).

Use it when: there are new or changed source documents; a project fact or decision must be remembered; staged work must be published; you need an index of the classes and functions of a source tree.
Do not use it to look something up (`kb-search`), only to update the index or check links (`kb-engine`), or in team mode on a machine that is not the KB manager's (`kb-request`).

The skill **runs only when you type it** (`disable-model-invocation: true`), because it writes and publishes the KB. Claude does not call it on its own, even when a request sounds like an update (`evals/kb-update.triggers.json`: every case is "no trigger").

| You type (plugin) | The skill does |
|---|---|
| `/kb:kb-update demo/main` | First time: sets up the engine; creates an empty KB for part `demo/main` |
| `/kb:kb-update ingest demo/main projects/demo/main/docs/spec.md` | Reads the document, writes KB pages, publishes |
| `/kb:kb-update add demo/main The default port is 8080 (agreed 30/11)` | Writes it to that part's `notes.md`, with the source |
| `/kb:kb-update publish [request IDs]` | Publishes what is staged and reviewed |
| `/kb:kb-update codemap demo/main` | Generates code index pages (classes, functions, `path:line`) |
| `/kb:kb-update` (no argument) | Open requests, then new / changed sources of each part, then one publish |

Folder install: type `/kb-update …` (skill in `.claude/skills/kb-update/`). The plugin README uses the short form `/kb-update`.

## 2. How it works

### Before anything (`skills/kb-update/SKILL.md` § 0)
1. Reads `kb.config.json`. Version 1 keys still count: `languages.reply` = `language`, `manager.solo` = `mode`.
2. No `kb.config.json` or no `.qkb/engine/` → dry-runs `python <skill folder>/../../setup/install.py --target . --init-data` (macOS / Linux: `python3`) and shows the plan; only after you agree does it run again with `--apply`.
3. `team` mode: writes only when `.qkb/local/kb-manager.json` exists (the KB manager's machine marker); otherwise it stops and points to `/kb-request`.
4. A project that came from a data pack (`.qkb/packs/<project>/PACK.json`) is read-only.
5. A new `<project>/<part>` → creates the empty KB with `kb_scaffold.py` (dry run, then `--apply`).

### Write flow

```
sources / facts / requests
   │ lock the document (.qkb/work/locks/)
   │ policy check (credentials, personal data)
   ▼
draft in staging (.qkb/work/staging/)  ── review: refs, paths, conflicts
   │ publish
   ├─ count broken links (before)
   ├─ save the live files to staging/_rollback/<stamp>/
   ├─ copy into kb/  →  qkb update  →  count broken links (after)
   │        more broken → restore, no new version
   ▼
kb/VERSION = YYYY.MM.DD-NN · new line at the top of kb/CHANGELOG.md · lock gets "released" · request Status: done
```

| Mode | Read first | Main work |
|---|---|---|
| `ingest` | `references/ingest.md` | Scans `<projects_root>/<project>/<part>/docs/` and `src/` (or the path you name) against `_sources.md`: only new / changed sources are read. Writes pages from templates, updates `INDEX.md` and `_sources.md`. A replaced source makes its page historical, never deleted |
| `add` | `references/add.md` | Writes the fact to `notes.md` (newest first: `- YYYY-MM-DD · <ref> · <fact> → <page updated>`) and the related page. Issue lines as `**<ID>** · Status: … · Affects: … · Source: …` |
| `publish` | `references/publish.md` | 11 steps: list, check, count links, save live state, copy, index, link gate, version, update `INDEX.md`, release locks, report |
| `codemap` | `references/codemap.md` | `codemap.py build` into staging; `code-map/` and `symbols.json` are published like normal pages; `_index/` stays outside the KB |

Before the first write of a session the skill reads `references/conventions.md` (how to write paths, current / historical, issue lines, markers). Page shapes: `references/page-templates.md`, templates in `templates/pages/`.

Files written (in the project): pages under `kb/`, `kb/VERSION`, `kb/CHANGELOG.md`, and the work folder `.qkb/work/` (`locks/`, `staging/`, `requests/`).

Final report (in the `language` setting): new KB version · sources ingested / facts added · files published · requests closed · broken links before → after · open points and conflicts for you to decide · proposed terms. After a roll back: that nothing was published, why, and where the new broken links are.

## 3. Technologies

| Part | Detail | Source |
|---|---|---|
| Engine | `qkb.py` (Python 3.10+, SQLite FTS5): `status`, `update`, `verify`, `query`, `read` | `SKILL.md` (`allowed-tools`) |
| Empty KB | `scripts/kb_scaffold.py`: creates `VERSION`, `CHANGELOG.md`, the project `README.md`, `INDEX.md`, `_sources.md`, `notes.md`; never overwrites; dry run without `--apply` | `scripts/kb_scaffold.py` |
| Code index | `scripts/codemap.py`: Python 3.8+, standard library (Python read with `ast`), no network, source trees read-only | `scripts/codemap.py` |
| First-use installer | `setup/install.py --init-data` on the shared installer core `lib/aiskills/` (standard library) | `setup/install.py` |
| Hooks | `kb_session.py` (SessionStart); optional `kb_guard.py` (PreToolUse / PostToolUse); started by `hooks/run-hook.sh` (bash) | `hooks/` |
| Claude Code tools | `Read`, `Write`, `Edit`, `Glob`, `Grep` and the commands above | `SKILL.md` |

## 4. Notable processing and design points

- **Link gate with roll back**: `qkb verify --links` before and after the copy; `broken` higher → every saved file is copied back from `_rollback/`, new files go back to staging, `qkb update` runs, and `broken` is confirmed equal to before. No version, no changelog line; locks and requests stay open (`references/publish.md` step 7).
- **One document, one lock, one draft**: the live file is never written before publish. Locks are never deleted; a lock whose last line starts with `released` is free.
- **Version**: `YYYY.MM.DD-NN` (NN = publish number of that day). Changelog, one line per project: `[<project>/<part>] <version> · <date time> · <files> · <request IDs> · <summary>`.
- **Default policy** (`templates/kb-policy.default.md`): no credentials (write `[MASKED]` and the location); no personal data; no copying between projects; no sending KB content outside; unsure → treat as forbidden and ask. A project `policy_file` may add rules, never loosen them.
- **Facts with sources only**: inference only under "Open points" as `Inference (high|medium):`; low confidence is not written. A conflict with existing content → no overwrite; `⚠️ Conflict:` with both sources, and the user decides.
- **Bounded questions**: the skill asks first only in the `ask_first` cases (policy finding, conflict or reversed user decision, deletion or loosened rule, permissions or settings, unclear source, very large change). More than about 10 documents or 20 modules new / changed → it shows the list and order and asks before going on.
- **Glossary**: the skill never edits it; new terms are listed in the report for you to decide.
- **Paths**: the engine resolves a written path in 5 steps (from the writing page, from the project root, from each parent up to the KB root, from each source root, a unique file name in the same project); no absolute paths, no drive letters, no `..` above the root (`references/conventions.md` § 1).
- **Code index**: `build` gives the same bytes for the same sources (sorted, no time stamps), so a re-run shows only real changes. Links point at `#` headings with the anchor the engine computes (`slug`, a repeated one gets `-1`, `-2`), so `qkb verify --links` finds no broken link. It reads C / C++ / Qt, C#, Python, TypeScript / JavaScript and PowerShell; other languages are listed as not read. String literal contents never reach the output. `check` confirms that each symbol name is on its line.
- **Hook `kb_session.py`** (session start: `startup` / `clear` / `compact`): one line of at most 200 characters, only when there is something to do: index stale or missing, new sources not ingested (up to 3 parts named), open requests. Nothing to report → no output. It reads only paths, the path cells of `_sources.md` and the `Status` line of request files; no page content; writes nothing.
- **Hook `kb_guard.py`** (off by default; on with `setup/install.py --guard`): a note when Grep / Glob searches the whole KB, and when `qkb` output shows stale sources or more broken links; each kind once per session, ≤ 160 characters. It never blocks or changes a call.

## 5. Install

Needs: Claude Code; Python 3.10+ with SQLite FTS5; `bash` for the hooks (Windows: Git Bash).

**The `kb` plugin alone**:
1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v2.2.0.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install kb@ai-skills`
3. Open a new session in the project folder and type `/kb:kb-update <project>/<part>`. The skill shows the install plan (`--init-data`: engine and config only); it writes only after you agree.

What the installer writes in the project: `.qkb/engine/` (engine, scripts, hook copies, page templates, string tables), `.qkb/config.json`, `.qkb/.gitignore`, `kb.config.json`, the install record `.qkb/install-record.json` and backups in `.qkb/backup/`. It never writes into `kb/`.

**Folder install**: `python setup/install.py --target <project>` (dry run), add `--apply`. This adds `.claude/skills/kb-*/` and hook entries in `.claude/settings.json`.

**Team mode**: `python setup/install.py --target <project> --mode team --apply`; on the KB manager's machine add `--manager`. Everyone else uses `/kb-request`.

**With the other plugins**: no other plugin is needed; installing others does not change how this skill writes.

**Portable package (Windows x64)**: `ai-skills-v2.1.0-portable.zip` holds an embedded Python 3.12 (SQLite FTS5) and the plugin zip; `install-all.cmd --target <project> kb` (dry run), add `--apply`; `setx AI_SKILLS_PYTHON "<folder>\python\python.exe"`.

**From version 1** (`setup/rename-map.json`): the old skills (update, ingest, add, publish) become `kb-update` with the modes `ingest`, `add` and `publish`. The two old hooks are renamed `kb_session.py` and `kb_guard.py`; the version 1 hook that printed on every turn is removed.
- Automatic: `python setup/migrate.py --target <project>` (dry run, prints the changes), add `--apply`. The script backs up before each step, converts the version 1 install record, runs the version 2 installer, places redirect skills under the old names (kept until 3.0.0) and writes `MIGRATE-REPORT.md`; `kb/` is not touched. Undo: `--rollback <stamp>`.
- By hand: remove version 1 with its own installer (`--uninstall`, keeps `kb/` and `.qkb/`), then install version 2 with `--adopt`.

## 6. Configuration, limits, troubleshooting, tests

### Configuration (`kb.config.json`, values the installer writes)

| Key | Default | Meaning |
|---|---|---|
| `mode` · `approver` | `solo` · `user` | One writer / one KB manager · who approves risky steps |
| `kb_root` · `projects_root` | `kb` · `projects` | KB pages · raw sources (`<project>/<part>/docs/`, `src/`) |
| `work_folder` | `.qkb/work` | Holds `requests/`, `locks/`, `staging/` |
| `version_file` · `changelog_file` | `kb/VERSION` · `kb/CHANGELOG.md` | Version number · publish log |
| `request_prefixes` | `["REQ-"]` | Request file prefix |
| `issue_id_patterns` | `["OPEN-\\d+", "OP-\\d+"]` | Issue ID patterns |
| `source_labels` | `true` | Request lines need `[USER]` / `[CODE]` / `[DOC]` / `[INFER]` |
| `ask_first` | 6 cases (section 4) | When to ask first |
| `languages.kb_content` · `glossary_files` · `policy_file` | `en` · empty · empty | Page language · term tables · project rules |
| `codemap` | empty | Source trees for mode `codemap` (`references/codemap.md` § 2) |
| `hooks.mode` · `hooks.guard` | `on` · `false` | `on` / `observe` / `off` · tool-use reminders |

### Limits
- Solo mode has no barrier between sessions: two sessions writing at once can overwrite each other. With more writers, switch to team mode.
- The code index is a static scan: names and lines are candidates, the source stays the evidence. A file marked partial (unbalanced braces or preprocessor branches) may miss symbols.
- `codemap.py` does not read `.pyc`, `.bat`, `.sh`, `.java` …: they are listed as not read.
- Clean-up (released locks, published drafts, old `_rollback/` folders): once a week, with your confirmation (`references/publish.md`).

### Troubleshooting

| Symptom | What to do |
|---|---|
| The skill stops and points to `/kb-request` | `mode: team` and this machine has no `.qkb/local/kb-manager.json`. The KB manager installs with `--mode team --manager --apply` |
| A publish was rolled back | The report lists the new broken links (file, line, written path). Fix them in staging and run `publish` again |
| A lock older than one working day | Reported to you, not removed silently (`references/team.md`) |
| The installer did not overwrite a file you edited | The new copy is in `.qkb/pending/` for a manual merge |

### Tests

From `plugins/kb/`:
- `python -I -B tests/run_tests.py` (skills, hooks, installer, engine); `--quick` leaves out the engine tests.
- `python -I -B tests/test_codemap.py`: tests of `codemap.py` on `tests/fixtures/codemap/`, with red-proof cases (old anchor form, HTML anchor, missing page, golden mismatch, leaked string literal).
- `python -I -B tests/red_proof.py`: the tests must FAIL on deliberately broken copies and PASS on the real plugin.
- Live Claude Code checks: `tests/smoke/smoke.json` (case `KB-3`: `/kb:kb-update demo/main` → `kb/VERSION` goes up, a `[demo/main]` line at the top of `kb/CHANGELOG.md`, 0 broken links).
