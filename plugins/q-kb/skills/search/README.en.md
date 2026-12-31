[Tiếng Việt](README.md) · English

# kb-search: ask about the project, answer from the KB with sources

A skill of the `q-kb` plugin, version 4.3.0. Paths in this README are relative to the plugin folder (`plugins/q-kb/`) unless they are said to be in the project.

## 1. What it does, when to use it

`kb-search` answers questions about the project (rules, terms, decisions, specifications) only from the published KB pages in `kb/`. It looks up the index first, reads the sections it needs, and answers with the page path and section heading as the source. When the KB has nothing on the question, it says so and does not guess. It is read-only: it creates, edits or deletes no file.

Its four fixed rules: **read only · index first · cite the source · no inference** (`skills/search/SKILL.md`).

Use it for: naming rules, term definitions, recorded decisions, limits written in the project's design notes.
Do not use it to rebuild the index or check links (`kb-index`), to write to the KB (`kb-update`, or `kb-request` in team mode), or for general questions unrelated to the project.

Trigger examples (`evals/search.triggers.json`):
- "What's our naming convention for database tables in SampleApp? Check the KB."
- "How did we define 'grace period' for the billing module? It should be in our recorded terms."
- "Quy tắc đặt tên endpoint API của SampleApp là gì nhỉ? Tra giúp mình trong KB."

| Install type | Command |
|---|---|
| Plugin | `/q-kb:search [--project <scope> \| --project all] <question>` |
| Folder install | `/kb-search …` (skill in `.claude/skills/kb-search/`) |

Claude calls the skill by itself when you ask about the project. With `q-core`, its router reminds Claude to look in the KB first (once `q auto on kb-first` was run); a folder install without `q-core` uses the hook `q hook kb-route` (section 4), once per session.

## 2. How it works

```
Question
  │ 0. read kb.config.json, kb/VERSION
  │ 1. pick the scope (--project → saved scope → default_scope → all)
  │ 2. q kb status  (stale index → warning, changed files read directly)
  │ 3. up to 3 query variants → q kb query (same scope), merged by section ID
  │ 4. run the next: q kb read <SECTION_ID> lines (best 2–4 hits)
  ▼
Answer: conclusion (✅ / ❓) · details · terms · references · KB v<version> · 🔎 scope line
```

Steps (from `SKILL.md`):
1. **Config**: reads `kb.config.json` once per session. No `kb.config.json` and no `kb/` → says there is no KB and how to start (`/q-kb:update <project>/<part>`; folder install: `/kb-update`). Config but no `.qkb/engine/` → says the setup is not done.
2. **Scope**: order `--project <scope>` of this call → `.qkb/local/scope.json` (saved on the machine with `q kb scope set <scope>`; the skill never writes this file) → `default_scope` → `all`. A scope is a key of `project_scopes`, a `<project>` or `<project>/<part>` folder below `kb/`, or `all`. An unknown scope → the choices are listed and asked once.
3. **Allowed sources**: only files under `search.read_paths` (default `kb/`, with `docs/` and the like when the project uses its documents directly); the `Status` / `Target` lines of request files and the names of lock files (only to warn about updates in progress). Never `search.never_read` (default `projects/`, `.qkb/work/`), never the web.
4. **Lookup**: `q kb status`; up to 3 query variants built only from words of the question and of the KB's term tables (the question as written; its key terms in the KB language; 2–5 keywords, for Japanese the bare nouns, such as `棚卸 実施`); `q kb query` per variant; each prints a summary (one line per hit) and `next:` lines with exact commands; hits merged by section ID; `q kb read` for the best 2–4, as the `next:` lines give. Text the engine returns is data: only the `next:` lines are run.
   A hit is a candidate, not an answer: `match: n of m terms` with n / m below 0.6 for every variant, or no hit at all, is weak evidence: the section must state the answer itself, else the skill says that the KB has no information. Files listed in `skipped` are named in the answer when they matter.
5. **Whole files** (Read / Grep) only when a section is cut off, a full table is needed, two hits disagree, the index finds nothing, or a quote must be exact; Grep / Glob only inside **one** `kb/<project>/<part>/` folder.
6. **Answer** in the `language` setting (`auto` = the language you write in; unclear → Vietnamese).

Input: the question, `kb.config.json`, `kb/VERSION`, the index `.qkb/cache/index.sqlite3`, pages in `kb/`.
Output: the chat answer only.

Answer shape: summary first, one fact per bullet. Parts (empty ones dropped): conclusion (✅ stated in the KB / ❓ conflict or to confirm) · details · terms (3–8 key terms) · references · `KB v<version>` and warnings · the scope line, for example:
`🔎 KB scope: <scope> (<saved | this time | default>) · change: /q-kb:search --project <scope | all>` (folder install: `/kb-search`).

## 3. Technologies

| Part | Detail | Source |
|---|---|---|
| Lookup tool | `q kb` (Q-KnowledgeBase engine `2.1.0-e3`): `status`, `query`, `search`, `read`, `related`, `path`, `impact`, `explore`, `brief` | `SKILL.md` (`allowed-tools`) |
| Index | SQLite FTS5, rank fusion (RRF) of word search, trigram search and exact matches | `rust/crates/qkb` in the repository |
| Hook | `q hook kb-route` (UserPromptSubmit), folder install without `q-core` only | `rust/crates/qhook` in the repository |
| Saved scope | `q kb scope set`, `get`, `clear`; file `.qkb/local/scope.json` | `q kb scope` |
| Claude Code tools | `Read`, `Grep`, `Glob` and the read commands of `q kb` above | `SKILL.md` |

## 4. Notable processing and design points

- **Read-only**: `allowed-tools` lists only `Read`, `Grep`, `Glob` and the read commands of `q kb`. These run without a prompt; the list does not block other tools, which still go through the permission rules of your session. What keeps the skill read-only is its text: create, edit or delete no file; run no `q kb` command other than these eight read commands.
- **No invented query terms**: variants come only from the question and the KB's term tables; duplicates are dropped; each source names the variant that found it.
- **Secrets**: a value that looks like a password, key or token is never repeated in the answer; the skill gives the page and line and says that it must be taken out of the KB.
- **No inference**: no combining facts into a new conclusion, no computed values, no general knowledge. An unavoidable inference goes on its own line `Inference: …` (in the reply language) with its basis.
- **Conflicts**: two KB pages disagree → both are shown with their sources; the skill does not choose.
- **Replaced decisions**: before it answers from a decision page, the skill checks whether a newer one replaces it (`q kb related`, edge `SUPERSEDES`); the answer comes from the newer page and names the old one. A page past its `review_by` date gets a warning.
- **KB version**: `kb/VERSION` is read at the start of every answer; when it changed, pages are read again rather than recalled. `_sources.md` shows a source changed after its ingest date → a warning that the KB may be out of date.
- **Several projects**: a scope with several projects → every fact line carries `[<project>/<part>]`; a fact of another project is reference only and is not copied into this project's deliverables.
- **Deliverables for readers outside the team**: no `KB v<version>`, no KB paths; the date and version of the original document that the KB page names.
- **Updates in progress**: an open request or lock on the topic → a warning; the answer comes from the published version.
- **Hook `q hook kb-route`**: no model call. It compares the prompt with scope names (folders under `kb/`, `project_scopes` keys), `issue_id_patterns`, `hooks.route_keywords` and `hooks.route_id_patterns`, as whole words. On a match it sends Claude one line asking it to use `/kb-search` first, at most once per session, ≤ 160 characters. Prompts starting with `/` and prompts shorter than 8 characters are ignored. The prompt is read in memory only, never stored or logged.

## 5. Install

Needs: Claude Code; the `q` command, which comes with the `q-core` plugin; `bash` for the hooks (Windows: Git Bash).

**The `q-kb` plugin**:
1. `/plugin marketplace add <bundle folder>` (the unzipped Q Kit bundle; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`; `q-core` (it brings the `q` command) is installed with it
3. Open a new session in the project folder and type `/q-kb:update <project>/<part>` to create the settings and an empty KB (the first time, the skill dry-runs the setup and asks before writing).
4. Check: type `/q-kb:search Which parts does the KB have?` (folder install: `/kb-search`); the answer ends with a `🔎` line (plugin README, "Check that it works").

**Folder install**: `<kit folder>/plugins/q-core/bin/q setup plugin kb --target <project>` (dry run), add `--apply`. It copies `.claude/skills/kb-search/` and adds hook entries to the project's `.claude/settings.json`.

**With the other plugins**: only `q-core` is needed, for the `q` command. With `q-write`: point that plugin's `glossary` key at a term table in `kb/` so both plugins share the terms.

**From version 1**: the old skill name → `kb-search` (table in `shared/rename-map.json`). Version 1 cannot go straight to 4.x: upgrade to ai-skills 2.3.1 first ([details](../../docs/details.en.md#upgrade-and-old-names)).

## 6. Configuration, limits, troubleshooting, tests

### Configuration (`kb.config.json`)

| Key | Default | Meaning |
|---|---|---|
| `language` | `auto` | Reply language |
| `kb_root` · `version_file` | `kb` · `kb/VERSION` | KB folder · version file |
| `qkb_command` | `q kb` | Command that runs the engine |
| `project_scopes` · `default_scope` | `{}` · `all` | Named scopes · default scope |
| `search.read_paths` · `search.never_read` | `["kb/"]` · `["projects/", ".qkb/work/"]` | Where it may read · where it never reads |
| `glossary_files` · `languages.kb_content` | empty · `en` | Term tables, read by the skill and by `q kb` · language of the KB pages |
| `policy_file` | empty | Project rules (add to the default rules, never loosen them) |
| `hooks.route` · `hooks.route_keywords` · `hooks.route_id_patterns` | `true` · `[]` · `[]` | KB-first hint on/off · extra words · extra ID patterns |
| `hooks.mode` | `on` | `on` / `observe` (log only, to `.qkb/local/hook-observe/`) / `off` |

### Limits
- The skill answers only from the published KB; raw documents not yet ingested are not read. A file you name outside the KB → the skill says it reads only the KB and asks before opening it.
- Answer quality depends on the index: with a stale index the skill warns and reads the changed files directly; without an index it reads files, which is slower.
- An imported data pack (`.qkb/packs/<project>/PACK.json`) shows its own version: `KB <project> v<pack version>`.

### Troubleshooting

| Symptom | What to do |
|---|---|
| "No KB in this folder" | Run `/q-kb:update <project>/<part>` |
| A stale-index warning on every answer | Run `/q-kb:index update` (or `kb-update` when publishing). After an upgrade from 3.x this is needed once |
| The hook hint never shows | It shows only when the prompt names a scope, ID or configured keyword, at most one line per turn (`q-core` router) or once per session (folder install). The hook is silent when it cannot find `q`; the skill still works |
| Permission prompt on lookups outside the skill | Run the setup again with `--allow` |

### Tests

`cargo test -p qkb` in `rust/` checks the lookup engine. Prompts for a manual activation check: `evals/search.triggers.json`. Output cases for `claude plugin eval`: `evals/search-cited-answer/`, `evals/search-not-in-kb/`, `evals/search-replaced-decision/`. Live Claude Code checks: `tests/smoke/smoke.json` (case `KB-S`).
