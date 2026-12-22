# Team mode: one KB manager

Read when: `mode` is `team` in `kb.config.json`.

## Who writes

- One person, the KB manager, writes the KB. Their checkout is marked by `.qkb/local/kb-manager.json`
  (written by `q setup plugin kb --target . --init-data --mode team --manager --apply`; it is per machine and not shared).
- Everyone else writes only request files, with `/q-kb:request` (a manual-only skill; folder install: `/kb-request`). Raw sources are
  added by the user.
- Without the marker, q-kb:update stops before any write and points to `/q-kb:request`.

## Folders (all under `work_folder`, default `.qkb/work/`)

| Folder | Content | Who writes |
|---|---|---|
| `requests/` | one file per request: `<prefix>YYYYMMDD-HHMM-<topic>.md`, prefix = first of `request_prefixes`; files with any listed prefix are read | anyone (`/q-kb:request`) |
| `locks/` | one file per document being updated: `<doc path with / replaced by __>.lock` | the manager |
| `staging/` | draft copies, same relative path as the target; `_rollback/` holds the state saved before a publish | the manager |

Request template: `.qkb/engine/templates/request.md`. Status values: `open`, `in-progress`, `done`, `rejected`
(type `improvement`: `open`, `chosen`, `rejected`, `parked`).

## Procedure

1. Collect open requests; group them by target document. One document = one work item.
2. Lock before touching a document (who, request IDs, start time). A locked document is never taken by another agent;
   a lock whose last line starts with `released` is free. Different documents may run in parallel (subagents).
3. Work in staging only; review every staged file (refs, policy, paths, conflicts). A `[CODE]` ref is re-read; a
   content line without a source label goes back to the requester.
4. Publish (`publish.md`), then set each request `Status: done` with the version and files.
5. An improvement idea (type `improvement`) is never applied directly: rate it (priority, cost, conflicts) and let the
   user choose; a chosen idea becomes a normal request.

Stale locks (older than one working day, nobody working) are reported to the user, not removed silently.
