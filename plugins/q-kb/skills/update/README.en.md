[Tiếng Việt](README.md) · English

# kb-update: write to the KB with checks, publish a new version

A skill of the `q-kb` plugin, version 4.3.0. Paths in this README are relative to the plugin folder (`plugins/q-kb/`) unless they are said to be in the project.

## 1. What it does, when to use it

`kb-update` is the only skill that writes the KB. It turns new documents or code into KB pages, adds facts you state or have verified, generates code index pages, and publishes a new KB version. Every publish has a link check: when the number of broken links goes up, the skill puts the KB back as it was and gives no version number.

The first time it is used in a project, it also sets up the project (dry run, your agreement, then the write).

Use it when: there are new or changed source documents; a project fact or decision must be remembered; staged work must be published; you need an index of the classes and functions of a source tree.
Do not use it to look something up (`kb-search`), only to update the index or check links (`kb-index`), or in team mode on a machine that is not the KB manager's (`kb-request`).

The skill **runs only when you type it** (`disable-model-invocation: true`), because it writes and publishes the KB. Claude does not call it on its own, even when a request sounds like an update (`evals/update.triggers.json`: every case is "no trigger").

| You type (plugin) | The skill does |
|---|---|
| `/q-kb:update demo/main` | First time: sets up the project; creates an empty KB for part `demo/main` |
| `/q-kb:update ingest demo/main projects/demo/main/docs/spec.md` | Reads the document, writes KB pages, publishes |
| `/q-kb:update add demo/main The default port is 8080 (agreed 30/11)` | Writes it to that part's `notes.md`, with the source |
| `/q-kb:update publish [request IDs]` | Publishes what is staged and reviewed |
| `/q-kb:update codemap demo/main` | Generates code index pages (classes, functions, `path:line`) |
| `/q-kb:update asks demo/main` | Adds hidden example questions to old pages, so that search finds them; the text of the page stays |
| `/q-kb:update` (no argument) | Open requests, then new / changed sources of each part, then one publish |

Folder install: type `/kb-update …` (skill in `.claude/skills/kb-update/`).

## 2. How it works

### Before anything (`skills/update/SKILL.md` § 0)
1. Reads `kb.config.json`. Version 1 keys still count: `languages.reply` = `language`, `manager.solo` = `mode`.
2. No `kb.config.json` or no `.qkb/engine/` → dry-runs `q setup plugin kb --target . --init-data` and shows the plan; when the project has documents already, it asks how to use them ([`--docs`](../../docs/details.en.md#documents-the-project-has)); only after you agree does it run again with `--apply`.
3. `team` mode: writes only when `.qkb/local/kb-manager.json` exists (the KB manager's machine marker); otherwise it stops and points to `/q-kb:request` (folder install: `/kb-request`).
4. A project that came from a data pack (`.qkb/packs/<project>/PACK.json`) is read-only.
5. A new `<project>/<part>` → creates the empty KB with `q kb scaffold` (dry run, then `--apply`).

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
   ├─ copy into kb/  →  q kb update  →  count broken links (after)
   │        more broken → restore, no new version
   ▼
kb/VERSION = YYYY.MM.DD-NN · new line at the top of kb/CHANGELOG.md · lock gets "released" · request Status: done
```

| Mode | Read first | Main work |
|---|---|---|
| `ingest` | `references/ingest.md` | Scans `<projects_root>/<project>/<part>/docs/` and `src/` (or the path you name) against `_sources.md`: only new / changed sources are read. Writes pages from templates, updates `INDEX.md` and `_sources.md`. A replaced source makes its page historical, never deleted |
| `add` | `references/add.md` | Writes the fact to `notes.md` (newest first: `- YYYY-MM-DD · <ref> · <fact> → <page updated>`) and the related page. A decision gets its own page in `decisions/`, with `status`, `date`, `owner` and, when it replaces an older one, `supersedes`. Issue lines as `**<ID>** · Status: … · Affects: … · Source: …` |
| `publish` | `references/publish.md` | 12 steps: list, check, count links, save live state, copy, index, link gate, version, update `INDEX.md`, stamp the sources (`q kb stamp`), release locks, report |
| `codemap` | `references/codemap.md` | `q kb codemap build` into staging; `code-map/` and `symbols.json` are published like normal pages; `_index/` stays outside the KB |
| `asks` | `references/asks.md` | Takes the sections without an example question from `q kb pending --asks`, reads each one whole and writes a hidden `kb-ask` line; adds lines only, the text of the page stays |

Before the first write of a session the skill reads `references/conventions.md` (how to write paths, current / historical, issue lines, markers). Page shapes: `references/page-templates.md`, templates in `templates/pages/`. Pages carry front matter (`type`, `owner`, `verified`, optional `review_by`), so `q kb verify` can say which page is due for a review.

Files written (in the project): pages under `kb/`, `kb/VERSION`, `kb/CHANGELOG.md`, and the work folder `.qkb/work/` (`locks/`, `staging/`, `requests/`).

Final report (in the `language` setting): new KB version · sources ingested / facts added · files published · requests closed · broken links before → after · open points and conflicts for you to decide · proposed terms. After a roll back: that nothing was published, why, and where the new broken links are.

## 3. Technologies

| Part | Detail | Source |
|---|---|---|
| Engine | `q kb` (SQLite FTS5 inside): `status`, `changes`, `update`, `verify`, `query`, `read`, `brief`, `pending`, `stamp` | `SKILL.md` (`allowed-tools`) |
| Empty KB | `q kb scaffold`: creates `VERSION`, `CHANGELOG.md`, the project `README.md`, `INDEX.md`, `_sources.md`, `notes.md`; never overwrites; dry run without `--apply` | `rust/crates/qkb` |
| Code index | `q kb codemap`: no compiler, no network, source trees read-only | `rust/crates/qkb` |
| First-use setup | `q setup plugin kb --target . --init-data` | `rust/crates/qsetup` |
| Hooks | `q hook kb-session` (SessionStart); optional `q hook kb-guard` (PreToolUse / PostToolUse) | `rust/crates/qhook` |
| Claude Code tools | `Read`, `Write`, `Edit`, `Glob`, `Grep` and the commands above | `SKILL.md` |

## 4. Notable processing and design points

- **Link gate with roll back**: `q kb verify --links` before and after the copy; `broken` higher → every saved file is copied back from `_rollback/`, new files go back to staging, `q kb update` runs, and `broken` is confirmed equal to before. No version, no changelog line; locks and requests stay open (`references/publish.md` step 7).
- **One document, one lock, one draft**: the live file is never written before publish. Locks are never deleted; a lock whose last line starts with `released` is free.
- **Version**: `YYYY.MM.DD-NN` (NN = publish number of that day). Changelog, one line per project: `[<project>/<part>] <version> · <date time> · <files> · <request IDs> · <summary>`.
- **Default policy** (`templates/kb-policy.default.md`): no credentials (write `[MASKED]` and the location); no personal data; no copying between projects; no sending KB content outside; unsure → treat as forbidden and ask. A project `policy_file` may add rules, never loosen them. Before a publish the skill searches the staged pages for key shapes, and it compares the `secret_like` warnings of `q kb verify` before and after; both catch known shapes only, so reading the page still counts.
- **Facts with sources only**: inference only under "Open points" as `Inference (high|medium):`; low confidence is not written. A conflict with existing content → no overwrite; `⚠️ Conflict:` with both sources, and the user decides.
- **Shared facts go into the KB**: auto memory stays on one machine. When the two disagree, the KB page with its source wins and the skill tells you.
- **Bounded questions**: the skill asks first only in the `ask_first` cases (policy finding, conflict or reversed user decision, deletion or loosened rule, permissions or settings, unclear source, very large change). More than about 10 documents or 20 modules new / changed → it shows the list and order and asks before going on.
- **Glossary**: the skill never edits it; new terms are listed in the report for you to decide.
- **Paths**: the engine resolves a written path in 5 steps (from the writing page, from the project root, from each parent up to the KB root, from each source root, a unique file name in the same project); no absolute paths, no drive letters, no `..` above the root (`references/conventions.md` § 1).
- **Code index**: `build` gives the same bytes for the same sources (sorted, no time stamps), so a re-run shows only real changes. Links point at `#` headings with the anchor the engine computes (`slug`, a repeated one gets `-1`, `-2`), so `q kb verify --links` finds no broken link. It reads C / C++ / Qt, C#, Rust, Go, Java, Kotlin, PHP, Python, TypeScript / JavaScript and PowerShell; other languages are listed as not read. String literal contents never reach the output. `check` confirms that each symbol name is on its line.
- **Hook `q hook kb-session`** (session start: `startup` / `clear` / `compact` / `fork`): one line of at most 200 characters, only when there is something to do: index stale or missing, new sources not ingested (up to 3 parts named), open requests. Nothing to report → no output. It reads only paths, the path cells of `_sources.md` and the `Status` line of request files; no page content; writes nothing.
- **Hook `q hook kb-guard`** (off by default; on with `q setup plugin kb --target . --init-data --guard`): a note when Grep / Glob searches the whole KB, and when `q kb` output shows stale sources or more broken links; each kind once per session, ≤ 160 characters. It never blocks or changes a call.

## 5. Install

Needs: Claude Code; the `q` command, which comes with the `q-core` plugin; `bash` for the hooks (Windows: Git Bash).

**The `q-kb` plugin**:
1. `/plugin marketplace add <bundle folder>` (the unzipped Q Kit bundle; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`; `q-core` (it brings the `q` command) is installed with it
3. Open a new session in the project folder and type `/q-kb:update <project>/<part>`. The skill shows the install plan (`--init-data`: settings and templates only); it writes only after you agree.

What the setup writes in the project: `.qkb/engine/` (page templates, default policy, common term table), `.qkb/config.json`, `.qkb/.gitignore`, `kb.config.json`, the install record `.qkb/install-record.json` and backups in `.qkb/backup/`. It never writes into `kb/`.

**Folder install**: `<kit folder>/plugins/q-core/bin/q setup plugin kb --target <project>` (dry run), add `--apply`. This adds `.claude/skills/kb-*/`, the `q` program in `.claude/qkit/bin/` and hook entries in `.claude/settings.json`.

**Team mode**: `q setup plugin kb --target . --init-data --mode team --apply`; on the KB manager's machine add `--manager`. Everyone else uses `/q-kb:request`. `--no-manager` drops the manager mark. Folder install: `kb-update` is copied only on the manager's machine; `--manager-folder <folder>` (key `manager_folder`) puts it into a subfolder of the project.

**With the other plugins**: only `q-core` is needed, for the `q` command; installing others does not change how this skill writes.

**From version 1** (`shared/rename-map.json`): the old skills (update, ingest, add, publish) became `kb-update` with the modes `ingest`, `add` and `publish`. Version 1 cannot go straight to 4.x: upgrade to ai-skills 2.3.1 first ([details](../../docs/details.en.md#upgrade-and-old-names)).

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
| `languages.kb_content` · `glossary_files` · `policy_file` | the language of the setup · empty · empty | Page language · term tables · project rules |
| `manager_folder` · `skip_skills` | empty | Folder install: where `kb-update` goes (team mode) · [skills not copied](../../docs/details.en.md#settings) |
| `codemap` | empty | Source trees for mode `codemap` (`references/codemap.md` § 2) |
| `hooks.mode` · `hooks.guard` | `on` · `false` | `on` / `observe` / `off` · tool-use reminders |

### Limits
- Solo mode has no barrier between sessions: two sessions writing at once can overwrite each other. With more writers, switch to team mode.
- The code index is a static scan: names and lines are candidates, the source stays the evidence. A file marked partial (unbalanced braces or preprocessor branches) may miss symbols.
- `q kb codemap` does not read `.pyc`, `.bat`, `.sh`, `.java` …: they are listed as not read.
- Clean-up (released locks, published drafts, old `_rollback/` folders): once a week, with your confirmation (`references/publish.md`).

### Troubleshooting

| Symptom | What to do |
|---|---|
| The skill stops and points to `/q-kb:request` | `mode: team` and this machine has no `.qkb/local/kb-manager.json`. The KB manager runs the setup with `--mode team --manager --apply` |
| A publish was rolled back | The report lists the new broken links (file, line, written path). Fix them in staging and run `publish` again |
| A lock older than one working day | Reported to you, not removed silently (`references/team.md`) |
| The installer did not overwrite a file you edited | The new copy is in `.qkb/pending/` for a manual merge |

### Tests

In the repository:
- `cargo test -p qkb` in `rust/`: the index tool and the code index, on sample source trees and stored results.
- Live Claude Code checks: `tests/smoke/smoke.json` (case `KB-3`: `/q-kb:update demo/main` → `kb/VERSION` goes up, a `[demo/main]` line at the top of `kb/CHANGELOG.md`, 0 broken links).
