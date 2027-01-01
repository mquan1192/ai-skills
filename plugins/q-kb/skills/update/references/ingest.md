# Ingest: build or refresh a part's KB from its sources

Read when: mode `ingest`, or a source path is given, or the no-argument run finds new or changed sources.
Only new or changed sources are read. One document = one lock = one staged file.

## 1. Paths

- Sources: `<projects_root>/<project>/<part>/docs/` and `src/`, the `document_folders` of `kb.config.json`, or the file /
  folder the user names (any path inside the project). Target: `<kb_root>/<project>/<part>/`, written via `<staging_folder>/<kb_root>/<project>/<part>/`.
  `<project>` alone → `<kb_root>/<project>/shared/` (sources given by the user).
- Below, `KB/` = the target folder.

## 2. Read first

1. Default policy + `policy_file`.
2. `KB/INDEX.md`, `KB/_sources.md`, `KB/notes.md` (source priority and decisions the user already gave).

## 3. Scan (no content reading yet)

- Run `q kb changes` first; it writes nothing. `not ingested <path>`: a source that no `_sources.md` names yet, `src/<tree>/`
  for a source tree (`--format json`: the whole list in `not_ingested`). `new` / `changed` / `deleted`: files of the index
  scope, by sha256 (`--deep` when a file may have changed without a new size or date). `0 file(s)` is about the index alone.
- `q kb changes` does not see that an ingested document outside the index scope changed: compare its size and date with its
  row in `_sources.md`. Nothing not ingested and nothing changed → no source to ingest.
- A file in `skipped`: the engine could not read its text (not UTF-8, UTF-16, Shift_JIS, EUC-JP or ISO-2022-JP). Report the
  path and offer two ways: the user saves it as UTF-8, or its path goes into `.qkbignore`. Never convert a source yourself.
- For `_sources.md`: `docs/`: one row per file (path, size, modified date). `src/`: one
  row per source tree and per module folder (path, file count, total size, newest modified date).
- `q kb pending --format json` → pages whose sources changed or are gone since they were written, function by function:
  update these pages first. `moved` alone = only the line numbers are old.
- Compare with `_sources.md` → new, changed, removed, unchanged. Unchanged sources are not read again. `_sources.md`
  is written as before (§ 6); after publish, `q kb update` (the `next:` line) brings the index to the new state.
- A newer version of a document or tree replaces an older one → the old one becomes historical (`conventions.md` § 2).
- Large repositories may be split across subagents (one module group each, same templates, checked before writing).

## 4. Policy check (before and while reading)

- Skip and report: personal data, credentials (never copied; `[MASKED]` + `path:line` in the report), anything the
  policy file forbids.
- Skip: binaries, build output, generated files, UI-only images, `.git/`.
- Third-party code or data the policy file names → ask before extracting knowledge.

## 5. Write

- Language: `languages.kb_content` (setup writes the language the user chose; missing → `en`). Keep official terms, UI strings, IDs and original-language terms
  unchanged. Facts only, each with a ref. Never invent.
- Page shapes and front matter: `page-templates.md`; set `verified` to today on every page you compared with its source. Paths: `conventions.md` § 1. Markers: `conventions.md` § 4.
- Module pages: `q kb brief <folder>/` gives who calls the module and what it calls; fill `Dependencies` from it and keep the marks
  (`likely`). `q kb brief` finds nothing → write what the source shows.
- Every section: `kb-ask`, where needed `kb-words` (`conventions.md` § 5). Edited section → read its old questions again.
- Open points: one issue line per point (`conventions.md` § 3) when `issue_id_patterns` is set; else a plain `⚠️` bullet.
- Topics (`KB/topics/<topic>.md`): cross-source synthesis; conflicts list every version and the priority rule; never
  pick one silently.

## 6. Index files

- `INDEX.md`: one row per page (file, source, version / date, State, content in at most 15 words); update "Last sync".
- `_sources.md`: path, size, modified, ingested date, pages, State, result of the policy check.
- Removed sources: mark their pages `(source removed YYYY-MM-DD)`; never delete a page.

## 7. Then

Publish (`publish.md`) in the same run unless the user asked for staging only. Report: sources read (new / changed /
skipped + reason), pages created / updated, policy findings, conflicts and open points, proposed terms, documents moved
to historical.
