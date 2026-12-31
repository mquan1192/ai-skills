# KB conventions

Read before the first write of a session. Shared by ingest, add, publish and asks.

## 1. Paths

The index resolves a written path in this order: (1) relative to the writing file, (2) from the project root, (3) from
each parent folder up to the KB root, (4) from each configured source root, (5) a unique file name inside the same
project. `q kb verify --links` reports a link that finds nothing as broken, and a `.md` name in backticks that finds nothing
under `backtick_paths` (information, no error). Write every path so that (1) or (2) finds it.

**Project boundary**: a page links only inside its own project or to a shared part the project declares (for example
`<kb_root>/common/`). A link to another project is reference only and says so (`(reference, project <other>)`).

- **KB → KB**: relative to the page (`../topics/x.md`) or root-relative (`kb/<project>/<part>/topics/x.md`).
- **KB → raw document**: root-relative, `projects/<project>/<part>/docs/<file>` (or wherever the source really is).
- **KB → code**: `path:line` or `path:start-end` in backticks, root-relative, or a short path declared once on the page:
  `` `SRC/` = `projects/<project>/<part>/src/<tree>/` `` (folder alias, both end with `/`) or a file alias
  (`` `w.cpp` = `<full path>/worker.cpp` ``). Project-wide aliases go to `code_aliases` in `.qkb/config.json`.
- A path with a space is read in a link only: `[x](<../src/a b/x.go#L3>)`, not in backticks.
- Several spans of one file: `` `a.cpp:10-12, 40-45` ``.
- No absolute paths, no drive letters, no `..` above the project root.

## 2. Current and historical

- Each row in `_sources.md` and `INDEX.md` has a `State`: `current` or `historical (YYYY-MM-DD, replaced by <path>)`.
- A superseded source keeps its page; the page gets a first line `> Historical since YYYY-MM-DD — replaced by <path>.`
  and moves to `<KB>/history/` when the project's `history_paths` covers that folder (still searchable, ranked last).
- Never delete a page because its source was removed: mark it `(source removed YYYY-MM-DD)`.

## 3. Issue lines

IDs follow `issue_id_patterns` (also set in `.qkb/config.json`, so the index builds issue nodes). One definition per
issue, as a list item or heading that starts with the ID, in the page that owns it (usually `notes.md` § Open points or
the topic page):

```text
- **OPEN-012** · Status: open · Affects: `projects/<p>/<part>/src/<tree>/a.cpp:10-20`, `kb/<p>/<part>/topics/x.md` · Source: REQ-20990105-0930
```

- Field labels in English or Vietnamese (`Status` / `Trạng thái`, `Affects` / `Ảnh hưởng`, `Source` / `Nguồn`); the index
  reads both.
- Status values: `open`, `in progress`, `closed`, `dropped` (or the project's own list in its policy file).
- Other pages mention the ID only; never repeat the definition.
- New issues use `OPEN-NNN` and continue the number sequence; existing IDs of a project are kept (no mass rename).

## 4. Markers

`✅` verified · `⚠️` conflict / to confirm · `Inference (high|medium):` only under "Open points".
Request source labels become refs: `[USER]` → `User (chat, YYYY-MM-DD)`, `[CODE]` → `path:line`,
`[DOC]` → `(<ShortID> - §)`, task results → `Task <folder>, <file>`.

## 5. Hidden lines for the engine

HTML comments, each on its own line under the heading it belongs to. No reader of the page sees them; `q kb read` and quotes leave them out.

```text
## Cancel an order
<!-- kb-ask: how do I cancel an order after payment? | hủy đơn đã thanh toán thế nào? -->
<!-- kb-words: refund, void, hoàn tiền -->
```

- `kb-ask`: 2–4 questions that **this section answers**, split by `|`, in the words of a user, at least one in the language of the user when the page has another. A question that the
  section does not answer sends every search the wrong way: leave it out.
- `kb-words`: names people use that the text does not have (old name, abbreviation, other language). Not needed for terms of the term tables.
- Sections of two lines or more; not in `README.md`, `INDEX.md`, `_sources.md`, `notes.md` § Open points or generated pages (`code-map/`).
- Changed the section → read its questions again. No credentials, no personal data: they are text of the KB like any other.
- `kb-sources` (end of the page) is written by `q kb stamp` only, never by hand.
- An exact quote stands on a `>` line with its source on the same line: `> "At most 50 lines." — ` + the path in backticks. `q kb verify` looks it up in the source.
