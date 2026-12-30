# qkb commands

Read when: running any engine command. Every command below is `q kb <command>`; the engine prints them as `qkb <command>`
(run those as `q kb <command>`). Global options before the command: `--root <dir>` (default: this folder, or the nearest parent with `.qkb/config.json`; `init`: this folder), `--version` (engine version).
Every command takes `--format json|text`, `--max-chars N`, `--max-tokens N`. Exit code 0 = done (a stale index and unreadable files are reported in the output, not by the exit code); 1 = `verify` found a problem; 2 = error;
3 = the name given to `related`, `path`, `impact`, `read` or `export --node` fits several nodes; 4 = no node has that name.
With 3 and 4 the answer holds `code` (`AMBIGUOUS` / `NOT_FOUND`), `name`, `candidates` (at most 10: `id`, `type`, `label`, `path`, `start`)
and `candidate_count`: run the command again with the `id` or `path` of the right candidate, never guess one. A `search` or `query` without hits still ends with 0.

## State and maintenance

| Command | What it does | Main options |
|---|---|---|
| `doctor` | Check SQLite, FTS5 and the configuration; changes nothing | |
| `init` | Preview the scope, or create a missing `.qkb/config.json`; never overwrites | `--dry-run` |
| `build` | Index the configured files; keeps history and approvals | `--full` (reparse all) |
| `update` | Incremental update by file hash. Run it once after an upgrade from 3.x (`text_format_old: true`) or from before 4.3 (`link_rules_old: true`); no `build` needed | |
| `status` | File hashes against the index: `CURRENT` / `STALE`, changed and deleted files. Re-hashes only files whose size or modification time changed | `--quick` (no folder walk), `--deep` (hash every file; also finds a change that kept size and time) |
| `changes` | Read only: new, changed and deleted files against the index, from the same file hashes as `status`; prints a summary and `next: qkb update` when something changed | `--deep` (hash every file) |
| `verify` | Check SQLite, freshness and graph integrity. Also lists `warnings` by `check`: `unlisted` (page not named in the README.md, else INDEX.md, of its folder), `duplicate_id`, `undeclared_id_prefix`, `frontmatter` (a key that `page_frontmatter` requires is missing), `review_overdue` (`review_by` is past), `secret_like` (path and line, never the value), `glossary_empty`, `glossary_column` (term table or column not read). Warnings never change the exit code | `--links` (references by resolution, broken links with file and line; `backtick_paths`: names only), `--top` |
| `backup` | Consistent SQLite copy in `.qkb/backups/` | |
| `migrate` | Upgrade an older index schema: backup, keep proposals / reviews / history, rebuild, verify | `--dry-run` |
| `maintain prune-history` | Remove history rows older than N days, after a backup | `--days 90`, `--apply` |
| `embed` | Model search is not in 4.0: writes nothing, ends with exit code 2 | `--apply` (same answer) |
| `export` | Bounded offline graph export in `.qkb/exports/` | `--kind json/graphml/mermaid/html`, `--node`, `--top`, `--depth` |
| `benchmark <questions.json>` | Lookup quality on your own questions: `benchmark.md`; writes `.qkb/exports/benchmark.json` | |

## Semantic proposals

| Command | What it does | Main options |
|---|---|---|
| `semantic <action> [<file|ID>]` | Inferred relations wait for a human review. Actions: `import` (a proposal file), `list`, `show`, `validate`, `approve`, `reject` | `--reviewer`, `--reason`, `--human-approved`, `--ack-conflicts` |

## Lookup

| Command | What it does | Main options |
|---|---|---|
| `query "<question>"` | Routes one question to search, explore, related, impact or path; shows the route and reason | `--project`, `--top`, `--depth`, `--semantic auto/on/off` (all three: keyword search) |
| `search "<terms>"` | Ranked sections and symbols | `--project`, `--top`, `--semantic` |
| `explore "<terms>"` | Search plus bounded graph context in one answer | `--project`, `--top`, `--depth`, `--semantic` |
| `read <ID>` | Exact current text of a chunk, section or node | `--expand N` (neighbouring chunks) |
| `map` | Compact project map and folder groups | `--project`, `--top` |
| `hubs` | Where to start reading and what is not connected: `hubs` = pages linked from the most other pages (`inbound`, `outbound`), `orphans` = pages no other page links to. README / INDEX links and glossary pages do not count for the hub ranking; a page listed in a README / INDEX is not an orphan | `--project`, `--top` |
| `related <node>` | Graph neighbours | `--direction in/out/both`, `--depth`, `--project`, `--top` |
| `path <from> <to>` | A directed path between two nodes | `--direction`, `--depth` |
| `impact <node>` | What depends on the node (incoming dependency edges) | `--depth`, `--project`, `--top` |

`--project <name>` keeps only paths whose first segment below a project root (`project_roots`) is that name.
Document references give context, not proof of a runtime dependency.

`search` and `query` answer with a short summary first. Line 1 has, when there is a hit, `match: 2 of 4 terms`: how many terms of the question the best hit covers (JSON: `coverage.best`, `coverage.concepts`). Then one line per hit and `next:` lines with the exact command to run (`qkb read <section id>`, or the same search with a larger `--top`). With 15 hits or fewer a `> …` line under a hit quotes one sentence of the section: it helps to pick what to `read`; it is not a source to cite. The full result is `--format json` (`results[].gist` is null when the source changed), which adds the keys `summary` and `next`. `next` is built only from section ids and the caller's own arguments, never from KB text. For `search`, `query`, `explore`, `read` and `changes`, `--max-chars` above 30,000 is refused (exit 2); use `--top` or `read <ID>` instead.

## Files that are not read

Text may be UTF-8, UTF-16 with BOM, Shift_JIS, EUC-JP or ISO-2022-JP. A file in another encoding is left out and named in
`skipped: [{path, reason}]` of `init`, `build`, `update`, `status` and `changes`; the state stays `CURRENT`. Tell the user its
path and offer two ways: the user saves it as UTF-8, or its path goes into `.qkbignore`. Never convert a source file yourself.

- `.qkbignore` (project root or any folder): same rules as `.gitignore`, which the engine also follows.
- Left out without a message: folders such as `build`, `dist`, `target`, `keys`, `secrets`, `credentials`, `node_modules`,
  `venv` and names that start with `.env`. A page that never turns up: check its folder names first.

## Configuration (`.qkb/config.json`)

A missing key keeps its default; an unknown key stops every command (exit 2). Main keys:

- `knowledge_paths` (KB folders, installer: `["kb"]`), `source_paths` (code: `["projects"]`), `project_roots`,
  `exclude_patterns`, `history_paths` (ranked last, no graph edges), `text_formats` (extra suffixes such as `.yaml`).
- `issue_id_patterns`, `id_patterns`, `issue_fields`: IDs that become graph nodes.
- `page_frontmatter`: `{"<type>": ["owner", ...]}`, front matter keys each page `type` must have.
- Term tables widen a query across languages. List a file once, in `glossary_files` of `kb.config.json`: the skills and
  the engine read it (`glossary_paths` here: the engine only). Column headers `en`, `ja`, `vi` (or English, Japanese,
  Vietnamese; `VN`), at least two; `JP` or `Tiếng Nhật` is not read until you add it to `glossary_columns`. A table made with
  `q-write:glossary` fits. `common_glossary`: built-in everyday technical words, default on.
- `languages.kb_content`: `mixed` (default), `vi`, `ja`, `en`. `en` turns off ranking by Vietnamese diacritics.
- `skip_secrets`: default false; see `trust.md`. `code_aliases`: short names for code paths used in KB pages.
- `usage_log`: `{"path": "<folder>", "query_text": false}` writes one line per search; empty path = off (default).
- Fixed: `network_enabled` false, `auto_modify_docs` false, `semantic_mode` `approval_required`.

The root itself is never a valid path; paths outside the project are refused. After changing the scope run `update`.
