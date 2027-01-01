# qkb commands

Read when: running any engine command. Files that are not read and the keys of `.qkb/config.json`: `config.md`. Every command below is `q kb <command>`; the engine prints them as `qkb <command>`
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
| `update` | Incremental update by file hash. Run it once after an upgrade from 3.x (`text_format_old: true`) or from before 4.3 (`link_rules_old: true`, `code_index_old: true`); no `build` needed | |
| `status` | File hashes against the index: `CURRENT` / `STALE`, changed and deleted files. Re-hashes only files whose size or modification time changed | `--quick` (no folder walk), `--deep` (hash every file; also finds a change that kept size and time) |
| `changes` | Read only: new, changed, deleted files against the index; `not ingested`: sources that no `_sources.md` names; `next: qkb update` when the index is old | `--deep` (hash every file) |
| `verify` | Check SQLite, freshness and graph integrity. Also lists `warnings` by `check`: `unlisted` (page not named in the README.md, else INDEX.md, of its folder), `duplicate_id`, `undeclared_id_prefix`, `frontmatter` (a key that `page_frontmatter` requires is missing), `review_overdue` (`review_by` is past), `secret_like` (path and line, never the value), `glossary_empty`, `glossary_column` (term table or column not read). Warnings never change the exit code. `sources`: stamped pages against the files of today (`current`, `moved`, `changed`, `gone`) and quotes that the source does not hold | `--links` (references by resolution, broken links with file and line; `backtick_paths`: names only), `--top` |
| `pending` | Read only: folders of code that no page describes, the most used first; pages whose sources changed since they were written | `--asks` (sections without a `kb-ask` line), `--top` |
| `stamp <page>...` | Keep, at the end of a page, a hash of every source it cites; `verify` and `pending` compare them later. Only for a page just compared with its sources | `--apply` (without it: a report) |
| `backup` | Consistent SQLite copy in `.qkb/backups/` | |
| `migrate` | Upgrade an older index schema: backup, keep proposals / reviews / history, rebuild, verify | `--dry-run` |
| `maintain prune-history` | Remove history rows older than N days, after a backup | `--days 90`, `--apply` |
| `embed` | Not in 4.0: writes nothing, exit code 2 | `--apply` (same) |
| `export` | Bounded graph export in `.qkb/exports/` | `--kind json/graphml/mermaid/html`, `--node`, `--top`, `--depth` |
| `overview` | Beta: the whole project on one offline page: `overview.md` | `--worksheet` |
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
| `brief [<file[:line]>\|<folder/>\|<symbol>]` | Before a change of code: who uses it, its tests, what the KB says about it (decisions and risks first). `--diff`: the same for the functions, types and constants that differ from `--base` | `--diff`, `--base <commit or A..HEAD>` (default HEAD) |
| `read <ID>` | Exact current text of a chunk, section or node | `--expand N` (neighbouring chunks) |
| `map` | Compact project map and folder groups | `--project`, `--top` |
| `hubs` | Where to start reading and what is not connected: `hubs` = pages linked from the most other pages (`inbound`, `outbound`), `orphans` = pages no other page links to. README / INDEX links and glossary pages do not count for the hub ranking; a page listed in a README / INDEX is not an orphan | `--project`, `--top` |
| `related <node>` | Graph neighbours | `--direction in/out/both`, `--depth`, `--project`, `--top` |
| `path <from> <to>` | A directed path between two nodes | `--direction`, `--depth` |
| `impact <node>` | What depends on the node (incoming dependency edges) | `--depth`, `--project`, `--top` |

`--project <name>` keeps only paths whose first segment below a project root (`project_roots`) is that name.
Document references give context, not proof of a runtime dependency.

Links between functions come from the text of the code, without a compiler. `brief` marks each place: `sure` (right in at least 95 of 100 cases measured for
Rust, Go, Java, PHP, TypeScript / JavaScript, Python), `likely` (the only fitting function, or a value named after its type; the best mark for C / C++, C#, Kotlin, PowerShell), and counts the places that share only the name.
`same contract` names interfaces, traits, base classes and types bound to the same signature: a call through them is not in the list of users, so open them before you change the signature.
`also in N file(s), as a word only`: files that hold the name without a call that could be followed (a type in a signature, a constant, a handler passed on, a comment), and pages that are not in the index but call code (`.vue`, `.svelte`, `.html`, `.jsp`, `.twig`, `.cshtml` …); open them. `not followed`: types and constants of a file that have such places; ask for one by its name.
`note: N file(s) … changed since the last update`: run `q kb update` first when they may matter. Reflection, configuration and other repositories are not seen: grep the name too before you remove or rename something.

`search` and `query` answer with a short summary first. Line 1 has, when there is a hit, `match: 2 of 4 terms`: how many terms of the question the best hit covers (JSON: `coverage.best`, `coverage.concepts`). Then one line per hit and `next:` lines with the exact command to run (`qkb read <section id>`, or the same search with a larger `--top`). With 15 hits or fewer a `> …` line under a hit quotes one sentence of the section: it helps to pick what to `read`; it is not a source to cite. Functions and types whose name, signature, comment or body fits come under `code:` with `path:line`; use a name or English key terms, and grep as well when you only have a description. The full result is `--format json` (`results[].gist` is null when the source changed), which adds the keys `summary` and `next`. `next` is built only from section ids and the caller's own arguments, never from KB text. For `search`, `query`, `explore`, `read` and `changes`, `--max-chars` above 30,000 is refused (exit 2); use `--top` or `read <ID>` instead.
