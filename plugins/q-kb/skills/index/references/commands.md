# qkb commands

Read when: running any engine command. `qkb` = `qkb_command` of `kb.config.json`. Global option before the command:
`--root <dir>` (default `.`). Every command takes `--format json|text`, `--max-chars N`, `--max-tokens N`.
Exit code 0 = done (a stale index is reported in the output, not by the exit code); 1 = `verify` found a problem; 2 = error.

## State and maintenance

| Command | What it does | Main options |
|---|---|---|
| `doctor` | Check Python, SQLite, FTS5 and the configuration; changes nothing | |
| `init` | Preview the scope, or create a missing `.qkb/config.json`; never overwrites | `--dry-run` |
| `build` | Index the configured files; keeps history and approvals | `--full` (reparse all) |
| `update` | Incremental update by file hash | |
| `status` | File hashes against the index: `CURRENT` / `STALE`, changed and deleted files. Re-hashes only files whose size or modification time changed | `--quick` (no folder walk), `--deep` (hash every file; also finds a change that kept size and time) |
| `changes` | Read only: new, changed and deleted files against the index, from the same file hashes as `status`; prints a summary and `next: qkb update` when something changed. `q-kb:update` reads only the files it lists | `--deep` (hash every file) |
| `verify` | Check SQLite, freshness and graph integrity | `--links` (references grouped by resolution, broken ones with file and line), `--top` |
| `backup` | Consistent SQLite copy in `.qkb/backups/` | |
| `migrate` | Upgrade an older index schema: backup, keep proposals / reviews / history, rebuild, verify | `--dry-run` |
| `maintain prune-history` | Remove history rows older than N days, after a backup | `--days 90`, `--apply` |

## Lookup

| Command | What it does | Main options |
|---|---|---|
| `query "<question>"` | Routes one question to search, explore, related, impact or path; shows the route and reason | `--project`, `--top`, `--depth`, `--semantic auto/on/off` |
| `search "<terms>"` | Ranked sections and symbols | `--project`, `--top`, `--semantic` |
| `explore "<terms>"` | Search plus bounded graph context in one answer | `--project`, `--top`, `--depth` |
| `read <ID>` | Exact current text of a chunk, section or node | `--expand N` (neighbouring chunks) |
| `map` | Compact project map and folder groups | `--project`, `--top` |
| `related <node>` | Graph neighbours | `--direction in/out/both`, `--depth`, `--project` |
| `path <from> <to>` | A directed path between two nodes | `--direction`, `--depth` |
| `impact <node>` | What depends on the node (incoming dependency edges) | `--depth`, `--project` |

`--project <name>` keeps only paths whose first segment below a project root (`project_roots`) is that name.
Document references give context, not proof of a runtime dependency.

`search` and `query` answer with a short summary first: one line per hit and `next:` lines with the exact command to run (`qkb read <section id>`, or the same search with a larger `--top`). The full result is `--format json`, which adds the keys `summary` and `next`. `next` is built only from section ids and the caller's own arguments, never from KB text. For `search`, `query`, `explore`, `read` and `changes`, `--max-chars` above 30,000 is refused (exit 2); use `--top` or `read <ID>` instead.

## Configuration (`.qkb/config.json`)

Only known keys are accepted; the rest keep their defaults. Main keys:

- `knowledge_paths` (KB folders, default here `["kb"]`), `source_paths` (code, here `["projects"]`), `project_roots`,
  `exclude_patterns`, `history_paths` (ranked last, no graph edges), `text_formats` (extra suffixes such as `.yaml`).
- `issue_id_patterns`, `id_patterns`, `issue_fields`: IDs that become graph nodes.
- `glossary_paths` + `glossary_columns`: term tables used to widen a query across languages; `common_glossary`
  (built-in list of everyday technical words in EN / JA / VI, default on).
- `languages.kb_content`: `en`, `vi`, `ja` or `mixed`.
- `code_aliases`: short names for code paths used in KB pages.
- `usage_log`: `{"path": "<folder>", "query_text": false}` writes one line per search; empty path = off (default).
- `embedding`: optional local model search, off by default (`backend: "none"`).
- Fixed: `network_enabled` false, `auto_modify_docs` false, `semantic_mode` `approval_required`.

The root itself is never a valid path; paths outside the project are refused. After changing the scope run `update`.

## Optional model search

Off by default. With an ONNX model folder in `.qkb/models/` and `onnxruntime` + `numpy` installed, set
`embedding.backend` to `onnx-local`, then `qkb embed` (dry run) and `qkb embed --apply`. Without the model the engine
uses keyword search only; nothing breaks.
