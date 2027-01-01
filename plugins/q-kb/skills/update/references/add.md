# Add: put stated or verified facts into the KB

Read when: mode `add`, a fact / decision / verified result is given, or an open request asks for one.

## 1. Target

- `<kb_root>/<project>/<part>/`, or `<kb_root>/<project>/shared/` for facts of the whole project (IDs, naming,
  teams, policy decisions, templates → `shared/notes.md`).
- Read the target `INDEX.md`, `notes.md`, the default policy + `policy_file`, and `conventions.md`.

## 2. Input types

| Input | Where it goes | Ref written |
|---|---|---|
| Fact or decision the user stated | `notes.md` (+ the related `code/`, `docs/`, `topics/` page) | `User (chat, YYYY-MM-DD)` |
| A decision that rejected at least one real alternative, or that someone will ask "why" about | its own page in `KB/decisions/` (`page-templates.md`); `notes.md` keeps one line that links to it | as for its source (user, document, task) |
| Verified task result | the related `code/` / `topics/` pages; keep the original `path:line` / `(Doc - §)` refs | `Task <folder>, <file>` |
| Issue (request field "Issue IDs") | the owning page, one issue line (`conventions.md` § 3); elsewhere the ID only | the request's source |
| A new document or source folder | copying it into the project is the user's job; then ingest that one path | — |

Request content lines carry a source label: `[USER]`, `[CODE]`, `[DOC]`, `[INFER]` (old `[U]`, `[C]`, `[D]`, `[I]`
mean the same). A line without a label goes back to the requester. Every `[CODE]` ref is re-read before it is written.

## 3. Rules

1. Policy check first; forbidden items are never written.
2. Record only what was said or verified. Inference → `Inference (high|medium):` under "Open points";
   uncertain → `⚠️`. Low-confidence inference is not written.
3. `notes.md` entry, newest first: `- YYYY-MM-DD · <ref> · <fact> → <page updated>`.
4. Issue lines: `**<ID>** · Status: … · Affects: … · Source: …`. A status change edits the definition line in place and
   adds a `notes.md` entry; never a second definition. ID `new` → next free ID of the first pattern.
5. Conflict with existing knowledge: do not overwrite. Add `⚠️ Conflict:` next to the old statement with both sources
   and ask the user which wins. Source priority = the project's policy / `notes.md`; when none is written: provided
   documents > user statements > existing KB text; say so, do not decide silently.
6. Paths per `conventions.md` § 1; superseded content → historical per § 2.
7. Keep pages compact: update the existing line or section instead of adding duplicates. A new page goes into `INDEX.md`.
8. New or edited section: `kb-ask` / `kb-words` (`conventions.md` § 5).
9. A decision about code cites the file or the lines it binds (`path:start-end`): `q kb brief` then shows it before that code is changed.

## 4. Then

Publish (`publish.md`). Report: what was added and where (file + section), new or changed issue IDs, conflicts and
questions for the user.
