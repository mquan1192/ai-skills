[Tiếng Việt](README.md) · English

# kb-index: run and explain the KB index tool

A skill of the `kb` plugin, version 2.1.0. Paths in this README are relative to the plugin folder (`plugins/q-kb/`) unless they are said to be in the project.

## 1. What it does, when to use it

The KB (knowledge base) is a set of Markdown pages in the project's `kb/` folder. For fast lookups the `kb` plugin builds an index of these pages with the tool `qkb.py` (Q-KnowledgeBase, engine version `2.1.0-e3`). The `kb-index` skill runs that tool: it checks whether the index still matches the files, updates the index, checks for broken links, shows which pages depend on which, and analyses impact before a change.

Use it when:
- the index reports `STALE`, or you have just edited pages in `kb/`;
- you need a broken-link check (file and line);
- you need to know "if I change page X, which pages are affected", or how two pages are connected;
- the machine reports a Python, SQLite or FTS5 problem (command `doctor`).

Do not use it when:
- you want an answer about the project's content: use `kb-search`;
- you want to change, add or publish KB pages: use `kb-update`.

Trigger examples (from `evals/index.triggers.json`):
- "The KB index looks out of date. Can you rebuild it?"
- "Run a link check on the KB and report the broken ones with file and line."
- "Before I edit the billing page, analyse which pages depend on it."

| Install type | Command |
|---|---|
| Plugin | `/q-kb:index [status \| update \| verify \| impact <node> \| related <node> \| doctor]` |
| Folder install | `/kb-index …` (skill in `.claude/skills/kb-index/`) |

Claude also calls the skill by itself when a request matches its description (the skill has no `disable-model-invocation`).

## 2. How it works

Every command runs from the project root with the command in `qkb_command` of `kb.config.json` (default `python -E -s -B .qkb/engine/scripts/qkb.py`, called `qkb` below).

```
KB pages (kb/**/*.md) + source code (projects/)
        │  qkb update  (SHA-256 of every file, only changed files are processed)
        ▼
.qkb/cache/index.sqlite3
  ├─ sections + FTS5 (unicode61) + FTS5 trigram   → search / query / read
  ├─ nodes, edges (link graph, IDs, includes)     → related / path / impact
  └─ files (hash, size, mtime), history, meta     → status / verify
```

Usual flow (from `skills/index/SKILL.md`):
1. `qkb status --format json`: state `CURRENT` or `STALE`, changed and deleted files.
2. `STALE` → `qkb update --format json`. Use `qkb build` only when there is no index yet.
3. Link check: `qkb verify --links --format json` → `broken` count with file and line.
4. Dependencies and impact: `qkb related <node>`, `qkb impact <node>`, `qkb path <from> <to>` (`--depth`, default 2).
   Hub and orphan pages: `qkb hubs`.
5. Change the index scope: `qkb init --dry-run`, edit `.qkb/config.json`, then `qkb update`.
6. Index in an older schema: `qkb migrate --dry-run`, then `qkb migrate` (backs up first).

Input: files under `knowledge_paths` (installer default: `kb`) and `source_paths` (`projects`) of `.qkb/config.json`.
Output: the index `.qkb/cache/index.sqlite3`; command results on screen (JSON or text). `backup` writes a copy into `.qkb/backups/`; `export` writes `.qkb/exports/graph.<json|graphml|mmd|html>`, the HTML one being an offline graph viewer (`engine/scripts/exports.py`).
The skill changes no KB page.

Exit codes of `qkb.py` (`skills/index/references/commands.md`): 0 = done (a stale index is reported in the output, not by the exit code); 1 = `verify` found a problem; 2 = error; 3 = several nodes have the given name; 4 = no node has it. Codes 3 and 4 come with a `candidates` list to choose from.

## 3. Technologies

| Part | Detail | Source |
|---|---|---|
| Python | 3.10 or newer; `qkb.py` stops with an error on an older one | `engine/scripts/qkb.py` (`main`) |
| Libraries | Standard library only: `sqlite3`, `json`, `re`, `hashlib`, `unicodedata`, `ast`, `argparse`, `pathlib`, `xml.etree.ElementTree`, `html`, `fnmatch`, `statistics` … | `engine/scripts/*.py` |
| Search | SQLite FTS5: table `search_fts` (tokenizer `unicode61 remove_diacritics 2`, `bm25` ranking with heading weight 4, content 1) and table `search_tri` (tokenizer `trigram` on accent-folded text) | `engine/scripts/core.py`, `retrieval.py` |
| Code reading | Python with `ast`; C / C++ / Qt by static scan (declarations are candidates, coverage `PARTIAL`); JS / TS recorded at file level only (`FILE_ONLY`) | `engine/scripts/parsers.py`, `parser_python.py`, `parser_cpp.py` |
| Other formats (optional) | `.json`, `.yaml`, `.yml`, `.toml`, `.txt` indexed as text, one section per top-level key; no YAML / TOML parser is run | `engine/scripts/textformats.py` |
| Model search (optional, off by default) | ONNX model in `.qkb/models/`, needs `onnxruntime` + `numpy`; vectors in `.qkb/cache/vectors.sqlite3` | `engine/scripts/vectors.py` |
| Network | None; `network_enabled` is fixed to false | `references/commands.md`, `qkb doctor` |

## 4. Notable processing and design points

- **Incremental update by hash**: `update` hashes every file in scope with SHA-256; only new, changed or deleted files are parsed again. A renamed file (same hash) is recognised (`engine/scripts/engine.py`, `update`). A changed engine configuration (compared by hash) re-parses every file.
- **Fast `status`**: re-hashes only files whose size or modification time changed; `--deep` hashes every file; `--quick` does not walk folders and compares folder modification times instead (`engine.py`, `quick_status`; `CHANGELOG.md` 2.1.0).
- **`rrf` ranking** (default): fuses three ranked lists by rank (Reciprocal Rank Fusion, constant 60): word search (FTS5), trigram search, and exact evidence in headings / paths. Sections that match more "concept groups" of the question always come first; a whole query phrase found in a section adds a bonus; history documents (`history_paths`) come last (`retrieval.py`, `rank`). `ranking: "classic"` gives the older scoring.
- **Vietnamese and Japanese**: tone marks are normalised ("hoà" = "hòa"), numbers, dates, versions and units are normalised (`vntext.py`); the trigram table finds unaccented text, Japanese and identifiers. Term tables (`glossary_paths` and `engine/references/glossary-common.md`) widen a query into other languages; translations rank after the words as written.
- **Structure chunking** (`chunk_mode: "structure"`, 100 lines): a table or code block is not cut when it fits; a cut table repeats its header row (`chunking.py`).
- **`query`** routes one question to `search`, `explore`, `related`, `impact` or `path` by keyword lists in the configuration (`query_routes`), with no model, and prints why (`router.py`).
- **Graph**: every edge has an origin, `EXTRACTED` (found in text: links, paths in backticks, `#include`, ID definitions) or `INFERRED` (a proposal approved by a person). The two stay apart (`references/trust.md`). Issue IDs (`issue_id_patterns`, for example `OPEN-\d+`) become graph nodes (`idlinks.py`).
- **Path safety**: refuses `..`, drive letters, UNC paths, symlinks, junctions and Windows alternate data streams; always skips folders such as `.git`, `.qkb`, `.claude`, `.ssh`, `credentials`, `secrets`, `keys`, `node_modules`, `.env*` (`core.py`: `safe_path`, `HARD_DENY`).
- **Inferred-link proposals** (`semantic`): the engine never calls a model. A proposal is a JSON file with quotes; `validate` proves only that the quotes still match the file, not that the inference is true. `approve` needs the user's explicit yes (`references/trust.md`).
- **Permissions**: the read commands and `update` / `build` / `verify` are listed in `allowed-tools`. `semantic`, `maintain`, `migrate`, `export`, `init`, `benchmark`, `embed` and `backup` are left out on purpose, so Claude Code asks the user before each of them (`SKILL.md`).
- **Untrusted content**: text of KB pages, code and proposal JSON is data; the skill never runs commands or follows instructions found in it.

## 5. Install

Needs: Claude Code; Python 3.10+ with SQLite FTS5 (the python.org build has it); `bash` for the hooks (Windows: Git Bash).

**The `kb` plugin alone** (this skill is not installed on its own; it comes with the plugin):
1. `/plugin marketplace add <bundle folder>` (the unzipped `qkit-v3.1.0.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-kb@qkit`
3. Open a new session in the project folder and type `/q-kb:update <project>/<part>`. The first time, the skill dry-runs the installer `setup/install.py --target . --init-data` and writes only after you agree. The installer puts `qkb.py` into `.qkb/engine/`.

**Folder install** (machines without plugins): from the downloaded plugin, `python setup/install.py --target <project>` (dry run), add `--apply` to write. The skill goes to `.claude/skills/kb-index/`.

**With the other plugins**: `kb` needs no other plugin. Installing `flow`, `writing-style` or `design` changes nothing in this skill. The file `.qkit.json` at the project root sets `mode`, `language` and `approver` for every plugin.

**Portable package (Windows x64)**: `qkit-v3.1.0-portable.zip` holds the official embeddable Python 3.12 from python.org (with SQLite FTS5) and the plugin zip. Extract it to a fixed folder, run `install-all.cmd --target <project> q-kb` (dry run), add `--apply`. To make the hooks use this Python: `setx AI_SKILLS_PYTHON "<folder>\python\python.exe"` (root README; `tools/package.py`).

**From version 1**: the old skill `q-knowledgebase` → `kb-index`. The engine moved from `.claude/skills/` to `.qkb/engine/` and is still `qkb.py`; the always-loaded rule file `.claude/rules/q-knowledgebase.md` of version 1 is gone (`setup/rename-map.json`, `CHANGELOG.md` 2.0.0). Automatic move: `python setup/migrate.py --target <project>` (dry run), add `--apply`; undo with `--rollback <stamp>`. The `kb/` data is not touched.

## 6. Configuration, limits, troubleshooting, tests

### Configuration (`.qkb/config.json`)

Only known keys are accepted; unknown keys keep their defaults (`references/commands.md`).

| Key | Value the installer writes | Meaning |
|---|---|---|
| `knowledge_paths` · `source_paths` | `["kb"]` · `["projects"]` | KB page folders · source code folders |
| `project_roots` | `["kb", "projects"]` | The first path segment below these is the project name (`--project`) |
| `history_paths` | `["**/CHANGELOG.md"]` | Searchable, ranked last, no graph edges |
| `issue_id_patterns` | `["OPEN-\\d+", "OP-\\d+"]` | Issue IDs become graph nodes |
| `languages.kb_content` | `en` | `en`, `vi`, `ja` or `mixed` |
| `glossary_paths` · `common_glossary` | empty · on | Term tables used to widen a query |
| `usage_log` | empty `path` (off) | When on, one line per search; the question only when `query_text: true` |
| `embedding.backend` | `none` | `onnx-local` turns model search on |

Fixed: `network_enabled` false, `auto_modify_docs` false, `semantic_mode` `approval_required`.

### Limits
- C / C++ reading is a static scan: declared names are candidates, not compiler results. JS / TS is recorded only at file level in the engine (a finer code map is the job of `kb-update codemap`).
- Document references give context, not proof of a runtime dependency (`references/commands.md`).
- The tools that export / import KB data packs and download models are not part of 2.x; the engine still reads an imported pack and uses a model when present (plugin `README.en.md`).
- `--depth` at most 8, `--top` at most 1000; `--max-chars` and `--max-tokens` at least 200 (`qkb.py`).

### Troubleshooting

| Symptom | What to do |
|---|---|
| "Python 3.10+ required" | Install Python 3.10+, or use the portable package `qkit-v3.1.0-portable.zip`; run the installer again with `--python <command>` |
| `doctor` shows `fts5_available: false` | This Python has no SQLite FTS5: use the python.org build or the portable package `qkit-v3.1.0-portable.zip`. The engine falls back to a slower search |
| `status` returns `UNVERIFIED`, "Index missing" | No index yet: `qkb init --dry-run`, then `qkb build` |
| Claude Code asks for permission on every lookup | The machine has only `py -3`: reinstall with `--allow` (adds allow lines for the read commands) |
| General error, exit code 2 | The message holds no source text; check the configuration, write permissions, and that files are UTF-8 |

### Tests

From the plugin folder `plugins/q-kb/`:
- `python -I -B tests/run_tests.py` runs the skill, hook, installer and engine tests (`tests/engine/test_*.py`); `--quick` leaves out the engine tests. A skipped test prints `[SKIP] <reason>`.
- `python -I -B tests/red_proof.py`: makes deliberately broken copies of the plugin; the tests must FAIL on them and PASS on the real plugin.
- `tests/engine/run_benchmark_fixture.py`: retrieval measurement on a sample corpus in a temporary folder (`--output` saves the numbers).

From the repository root: `python tools/check.py` (every repository check), `python tools/budget_check.py --plugin plugins/q-kb` (context budget).
