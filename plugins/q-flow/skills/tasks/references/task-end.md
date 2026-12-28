# Tasks: more commands

Commands that `protocol.md` has no room for. Flags of the other commands, states, lease and stop orders:
`protocol.md`.

## 1. Commands

| Command | Does | Refused when |
|---|---|---|
| `token <ID> --worker <label>` | Prints the `TOKEN` again (read only) | Nobody holds the task; it is `DONE`; the label is not the holder's |
| `close <ID> --reason <t> [--by <label>] [--worker <label>] [--file <path> ...] [--check <receipt.json>]` | The coordinating session ends an `OPEN` task as `DONE` (work handed in, then released) | The task is held, `DONE` or `CANCELLED`; `--reason` missing |
| `edit <ID> --write-set <path> [...] --reason <t> [--by <label>] [--token <T>]` | Replaces the write set of a task that is not finished; the old `TASK.json` goes to `history/TASK-<time>.json` | `DONE` or `CANCELLED`; `--write-set` or `--reason` missing; a held task without its holder's token; the new write set overlaps a held task |

## 2. Notes

- Token: a session that lost its token gets it again with `task token`. The token is stored in `CLAIM.json` in plain
  text, so `--worker` is the name a session gives, not a proof of who it is.
- `done --verdict fail`: a check task that found faults ends with it. Its receipt then has `"result": "FAIL"` (the
  files and their SHA-256 are compared as usual) and `RESULT.json` gets `"verdict": "fail"`; the task is `DONE`.
  Without `--check` it is taken only when `check_level` is `none`.
- `DONE` is written by the holder with `done`, or by the coordinating session with `close` (`closed_by` in
  `RESULT.json`). Use `close`, not `cancel`, for work that was done and released. A task with a `check_level` that is
  closed without a receipt says so in `check`.
- `edit` replaces the whole write set, it does not add to it. `TASK.json` then has `edits[]` (`at`, `by`, `reason`,
  `write_set_before`), and its SHA-256 in `STATUS.md` changes: a reader sees that the task changed.
