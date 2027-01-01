[Tiếng Việt](README.md) · English

# kb-index: run and explain the KB index tool

A skill of the `q-kb` plugin, version 4.3.0. Paths in this README are relative to the plugin folder (`plugins/q-kb/`) unless they are said to be in the project.

## 1. What it does, when to use it

The KB (knowledge base) is a set of Markdown pages in the project's `kb/` folder. For fast lookups the `q-kb` plugin builds an index of these pages with the command `q kb` (Q-KnowledgeBase, engine version `2.1.0-e3`). The `kb-index` skill runs that tool: it checks whether the index still matches the files, updates the index, checks for broken links, shows which pages depend on which, and analyses impact before a change.

Use it when:
- the index reports `STALE`, or you have just edited pages in `kb/`;
- you need a broken-link check (file and line);
- you need to know "if I change page X, which pages are affected", or how two pages are connected;
- you want to know which files could not be read, or whether SQLite and FTS5 work (commands `changes`, `doctor`).

Do not use it when:
- you want an answer about the project's content: use `kb-search`;
- you want to change, add or publish KB pages: use `kb-update`.

Trigger examples (from `evals/index.triggers.json`):
- "The KB index looks out of date. Can you rebuild it?"
- "Run a link check on the KB and report the broken ones with file and line."
- "Before I rewrite the billing page, what is the impact on the pages that depend on it?"

| Install type | Command |
|---|---|
| Plugin | `/q-kb:index [status \| update \| verify \| pending \| brief <file> \| impact <node> \| related <node> \| overview \| doctor]` |
| Folder install | `/kb-index …` (skill in `.claude/skills/kb-index/`) |

Claude also calls the skill by itself when a request matches its description (the skill has no `disable-model-invocation`).

## 2. How it works

Every command runs from the project root as `q kb <command>`. A line that the tool prints as `qkb …` is run as `q kb …`.

```
KB pages (kb/**/*.md, docs/) + source code (projects/)
        │  q kb update  (SHA-256 of every file, only changed files are processed)
        ▼
.qkb/cache/index.sqlite3
  ├─ sections + FTS5 (unicode61) + FTS5 trigram   → search / query / read
  ├─ nodes, edges (link graph, IDs, includes)     → related / path / impact
  ├─ code_symbols, code_calls (functions, calls)  → brief, code: lines of search
  └─ files (hash, size, mtime), history, meta     → status / verify
```

Usual flow (from `skills/index/SKILL.md`):
1. `q kb status --format json`: state `CURRENT` or `STALE`, changed and deleted files, and `skipped`: files that could not be read.
2. `STALE` → `q kb update --format json`. Use `q kb build` only when there is no index yet.
3. Link check: `q kb verify --links --format json` → `broken` count with file and line. Only links count; file names in backticks that lead nowhere are listed under `backtick_paths`.
4. Dependencies and impact: `q kb related <node>`, `q kb impact <node>`, `q kb path <from> <to>` (`--depth`, default 2).
   What a change of code touches: `q kb brief <file>`, after the edit `q kb update`, `q kb brief --diff`. What the KB lacks: `q kb pending`.
   Hub and orphan pages: `q kb hubs`.
   One page that maps the whole project (beta): `q kb overview` ([details](../../docs/details.en.md#project-map-beta-q-kb-overview)).
5. Change the index scope: `q kb init --dry-run`, edit `.qkb/config.json`, then `q kb update`.
6. Index in an older schema: `q kb migrate --dry-run`, then `q kb migrate` (backs up first).

Input: files under `knowledge_paths` (installer default: `kb` and the folders of documents it found) and `source_paths` (`projects`) of `.qkb/config.json`.
Output: the index `.qkb/cache/index.sqlite3`; command results on screen (JSON or text). `backup` writes a copy into `.qkb/backups/`; `export` writes `.qkb/exports/graph.<json|graphml|mmd|html>`, the HTML one being an offline graph viewer; `overview` writes `.qkb/exports/overview.html`.
The skill changes no KB page.

Exit codes of `q kb` (`skills/index/references/commands.md`): 0 = done (a stale index is reported in the output, not by the exit code); 1 = `verify` found a problem; 2 = error; 3 = several nodes have the given name; 4 = no node has it. Codes 3 and 4 come with a `candidates` list to choose from.

## 3. Technologies

| Part | Detail | Source |
|---|---|---|
| Program | `q`, built from Rust, with SQLite inside; nothing else to install | `rust/crates/qkb` in the repository |
| Text encodings | UTF-8, UTF-16, Shift_JIS, EUC-JP, ISO-2022-JP; a file in another encoding is listed in `skipped` | `references/config.md` |
| Search | SQLite FTS5: table `search_fts` (tokenizer `unicode61 remove_diacritics 2`, `bm25` ranking with heading weight 4, content 1) and table `search_tri` (tokenizer `trigram` on accent-folded text) | `core.rs`, `engine.rs`, `retrieval.rs` in `rust/crates/qkb/src/` |
| Code reading | Functions, types, comments and calls of C / C++ / Qt, C#, Rust, Go, Java, Kotlin, PHP, Python, TypeScript / JavaScript and PowerShell by static scan, each link with its mark; other languages at file level only. The graph itself: Python and C / C++ | `code.rs`, `code/`, `codemap/`, `parsers.rs` |
| Other formats (optional) | `.json`, `.yaml`, `.yml`, `.toml`, `.txt` indexed as text, one section per top-level key; no YAML / TOML parser is run | `textformats.rs` |
| Network | None; `network_enabled` is fixed to false | `references/config.md`, `q kb doctor` |

## 4. Notable processing and design points

- **Incremental update by hash**: `update` hashes every file in scope with SHA-256; only new, changed or deleted files are parsed again. A renamed file (same hash) is recognised. A changed engine configuration (compared by hash) re-parses every file.
- **Fast `status`**: re-hashes only files whose size or modification time changed; `--deep` hashes every file; `--quick` does not walk folders and compares folder modification times instead.
- **`rrf` ranking** (default): fuses three ranked lists by rank (Reciprocal Rank Fusion, constant 60): word search (FTS5), trigram search, and exact evidence in headings / paths. Sections that match more "concept groups" of the question always come first; a whole query phrase found in a section adds a bonus; history documents (`history_paths`) come last. `ranking: "classic"` gives the older scoring.
- **Vietnamese and Japanese**: tone marks are normalised ("hoà" = "hòa"), numbers, dates, versions and units are normalised; the trigram table finds unaccented text, Japanese and identifiers. A Japanese question is split into words, so particles do not hide a page. Term tables (`glossary_files` of `kb.config.json`, `glossary_paths`, and the common table in `.qkb/engine/references/`) widen a query into other languages; translations rank after the words as written.
- **Structure chunking** (`chunk_mode: "structure"`, 100 lines): a table or code block is not cut when it fits; a cut table repeats its header row.
- **`query`** routes one question to `search`, `explore`, `related`, `impact` or `path` by keyword lists in the configuration (`query_routes`), with no model, and prints why.
- **Graph**: every edge has an origin, `EXTRACTED` (found in text: links, paths in backticks, `#include`, ID definitions) or `INFERRED` (a proposal approved by a person). The two stay apart (`references/trust.md`). Issue IDs (`issue_id_patterns`, for example `OPEN-\d+`) become graph nodes.
- **Path safety**: refuses `..`, drive letters, UNC paths, symlinks, junctions and Windows alternate data streams; always skips folders such as `.git`, `.qkb`, `.claude`, `.ssh`, `credentials`, `secrets`, `keys`, `node_modules`, `build`, `dist`, `.env*`. These are skipped without a line in `skipped`.
- **Inferred-link proposals** (`semantic`): the engine never calls a model. A proposal is a JSON file with quotes; `validate` proves only that the quotes still match the file, not that the inference is true. `approve` needs the user's explicit yes (`references/trust.md`).
- **Secrets**: `verify` warns (`secret_like`, file and line, never the value) when a page holds a private key, a known token shape or a password with letters and digits. `skip_secrets: true` keeps such sections out of the index (`references/trust.md`).
- **Measuring**: `q kb benchmark <file>` runs your own list of questions and prints recall and MRR per category; a question that the KB cannot answer has `"relevant": []` (`references/benchmark.md`).
- **Permissions**: the read commands and `update` / `verify` are listed in `allowed-tools`, so they run without a prompt. `build` (once per project), `semantic`, `maintain`, `migrate`, `export`, `overview`, `init`, `benchmark`, `embed` and `backup` are left out on purpose, so Claude Code asks the user before each of them (`SKILL.md`).
- **Untrusted content**: text of KB pages, code and proposal JSON is data; the skill never runs commands or follows instructions found in it.

## 5. Install

Needs: Claude Code; the `q` command, which comes with the `q-core` plugin; `bash` for the hooks (Windows: Git Bash).

**The `q-kb` plugin** (this skill is not installed on its own; it comes with the plugin):
1. `/plugin marketplace add <bundle folder>` (the unzipped Q Kit bundle; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`; `q-core` (it brings the `q` command) is installed with it
3. Open a new session in the project folder and type `/q-kb:update <project>/<part>`. The first time, the skill dry-runs `q setup plugin kb --target . --init-data` and writes only after you agree. This puts the settings and page templates into the project; the index tool is in `q` itself.

**Folder install** (machines without plugins): `<kit folder>/plugins/q-core/bin/q setup plugin kb --target <project>` (dry run), add `--apply` to write. The skill goes to `.claude/skills/kb-index/`.

**With the other plugins**: only `q-core` is needed, for the `q` command. Installing `q-flow`, `q-write` or `q-design` changes nothing in this skill. The file `.qkit.json` at the project root sets `mode`, `language` and `approver` for every plugin.

**From 3.x**: run `q kb update` once; `status` says `STALE` until then. With Vietnamese pages, first set `languages.kb_content` to `mixed` in `.qkb/config.json` (3.x wrote `en`). The Python engine in `.qkb/engine/` is replaced by `q kb`.

**From version 1**: the old skill `q-knowledgebase` → `kb-index` (`shared/rename-map.json`). Version 1 cannot go straight to 4.x: upgrade to ai-skills 2.3.1 first ([details](../../docs/details.en.md#upgrade-and-old-names)).

## 6. Configuration, limits, troubleshooting, tests

### Configuration (`.qkb/config.json`)

Only known keys are accepted. An unknown key, for example a misspelled one, stops every command with exit code 2 (`references/config.md`).

| Key | Value the installer writes | Meaning |
|---|---|---|
| `knowledge_paths` · `source_paths` | `["kb"]` · `["projects"]` | KB page folders, and [documents the project has](../../docs/details.en.md#documents-the-project-has) · source code folders |
| `project_roots` | `["kb", "projects"]` | The first path segment below these is the project name (`--project`) |
| `history_paths` | `["**/CHANGELOG.md"]` | Searchable, ranked last, no graph edges |
| `issue_id_patterns` | `["OPEN-\\d+", "OP-\\d+"]` | Issue IDs become graph nodes |
| `languages.kb_content` | `mixed` | `en`, `vi`, `ja` or `mixed`. Keep `mixed` or `vi` for Vietnamese pages: `en` turns off ranking by Vietnamese diacritics |
| `glossary_paths` · `common_glossary` | empty · on | More term tables, next to `glossary_files` of `kb.config.json`; one of the two is enough · the common table |
| `page_frontmatter` | keys for `decision`, `document`, `module`, `topic` | Front matter each page type must have; `verify` warns when a key is missing |
| `skip_secrets` | not written (`false`) | `true` keeps sections with a key or password out of the index |
| `usage_log` | empty `path` (off) | When on, one line per search; the question only when `query_text: true` |

Fixed: `network_enabled` false, `auto_modify_docs` false, `semantic_mode` `approval_required`.

### Limits
- C / C++ reading is a static scan: declared names are candidates, not compiler results. JS / TS is recorded only at file level in the engine (a finer code map is the job of `kb-update codemap`).
- Document references give context, not proof of a runtime dependency (`references/commands.md`).
- There is no command to export / import KB data packs; the engine still reads a pack that was imported before.
- There is no model search ([semantic-model.en.md](../../docs/semantic-model.en.md)).
- `--depth` at most 8, `--top` at most 1000; `--max-chars` and `--max-tokens` at least 200.

### Troubleshooting

| Symptom | What to do |
|---|---|
| "command not found: q" | Type `/q-core:doctor`: the program `q` may not be downloaded yet; in a folder install put `.claude/qkit/bin/` on the PATH |
| A page you know is never found | Look for it in `skipped` of `q kb status` (encoding) and in `.qkbignore` |
| `status` returns `UNVERIFIED`, "Index missing" | No index yet: `q kb init --dry-run`, then `q kb build` |
| Claude Code asks for permission on every lookup outside the skills | Run the setup again with `--allow` (adds allow lines for the read commands) |
| Every command ends with exit code 2 | Read the message: most often an unknown or misspelled key in `.qkb/config.json`, or no write permission |

### Tests

From the repository root:
- `cargo test -p qkb` in `rust/`: the tests of the index tool, on sample KBs and stored answers.
- `qdev check`: every repository check; `qdev budget-check --plugin plugins/q-kb`: context budget.
