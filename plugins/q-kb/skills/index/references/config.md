# Scope and settings of the index

Read when: a file does not turn up, or `.qkb/config.json` changes.

## Files that are not read

Text may be UTF-8, UTF-16 with BOM, Shift_JIS, EUC-JP or ISO-2022-JP. A file in another encoding is left out and named in
`skipped: [{path, reason}]` of `init`, `build`, `update`, `status` and `changes`; the state stays `CURRENT`. Tell the user its
path and offer two ways: the user saves it as UTF-8, or its path goes into `.qkbignore`. Never convert a source file yourself.

- `.qkbignore` (project root or any folder): same rules as `.gitignore`, which the engine also follows.
- Left out without a message: folders such as `build`, `dist`, `target`, `keys`, `secrets`, `credentials`, `node_modules`,
  `venv` and names that start with `.env`. A page that never turns up: check its folder names first.

## Configuration (`.qkb/config.json`)

A missing key keeps its default; an unknown key stops every command (exit 2). Main keys:

- `knowledge_paths` (folders or files of pages; installer: `["kb"]` and the documents it found), `source_paths` (code: `["projects"]`), `project_roots`,
  `exclude_patterns`, `history_paths` (ranked last, no graph edges), `text_formats` (extra suffixes such as `.yaml`).
- `issue_id_patterns`, `id_patterns`, `issue_fields`: IDs that become graph nodes.
- `page_frontmatter`: `{"<type>": ["owner", ...]}`, front matter keys each page `type` must have.
- Term tables widen a query across languages. List a file once, in `glossary_files` of `kb.config.json`: the skills and
  the engine read it (`glossary_paths` here: the engine only). Column headers `en`, `ja`, `vi` (or English, Japanese,
  Vietnamese; `VN`), at least two; `JP` or `Tiếng Nhật` is not read until you add it to `glossary_columns`. A table made with
  `q-write:glossary` fits. `common_glossary`: built-in everyday technical words, default on.
- `languages.kb_content`: `mixed` (default), `vi`, `ja`, `en`. `en` turns off ranking by Vietnamese diacritics.
- `skip_secrets`: default false; see `trust.md`. `code_aliases`: short names for code paths used in KB pages.
- `skip_code_index`: true leaves functions and calls out of the index (default false); `search` then has no `code` hits and `brief` answers with an error.
- `usage_log`: `{"path": "<folder>", "query_text": false}` writes one line per search; empty path = off (default).
- Fixed: `network_enabled` false, `auto_modify_docs` false, `semantic_mode` `approval_required`.

The root itself is never a valid path; paths outside the project are refused. After changing the scope run `update`.

## Documents used directly

A project that keeps its documents in `docs/` needs no copy of them in `kb/`: the index reads them where they are.

- New setup: `q setup plugin kb` finds such folders and takes this way; `--docs kb` is the other one. The user decides.
- Set up already: `q setup plugin kb --target . --init-data --docs direct` (dry run, then `--apply`) adds the folders it finds.
  In a config file that the user edited only the keys of this choice change; a file that cannot be read stops the command with "was not applied". Other new values wait in `.qkb/pending/`: show the difference, take it over after a yes.
  By hand: add the folder to `knowledge_paths` here and, with `/` at its end, to `search.read_paths` of `kb.config.json`.
  Then `q kb update`.
- Read: `.md`, and what `text_formats` adds. Word, Excel and PDF files are not: `/q-kb:update ingest` writes a page from them.
- Pages that `kb/` made from such a document stay: after a switch both turn up. Ask the user which one to keep.
