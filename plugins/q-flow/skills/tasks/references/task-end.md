# Tasks: more commands

Commands that `protocol.md` has no room for. Flags of the other commands, states, lease and stop orders:
`protocol.md`.

## 1. Commands

| Command | Does | Refused when |
|---|---|---|
| `token <ID> --worker <label>` | Prints the `TOKEN` again (read only) | Nobody holds the task; it is `DONE`; the label is not the holder's |
| `close <ID> --reason <t> [--by <label>] [--worker <label>] [--file <path> ...] [--check <receipt.json>]` | The coordinating session ends an `OPEN` or `SUBMITTED` task as `DONE` (work handed in) | The task is held, `DONE` or `CANCELLED`; `--reason` missing |
| `edit <ID> --write-set <path> [...] --reason <t> [--by <label>] [--token <T>]` | Replaces the write set of a task that is not finished; the old `TASK.json` goes to `history/TASK-<time>.json` | `DONE` or `CANCELLED`; `--write-set` or `--reason` missing; a held task without its holder's token; the new write set overlaps a held task |
| `submit <ID> --token <T> --file <path> [...] --report <t>` | Writes `SUBMIT.json`: the task is `SUBMITTED` and waits for a check | Wrong token; a file outside the write set or not on disk; not `CLAIMED` or `EXPIRED`; a stop order is pending (exit 4) |
| `resume <ID> --token <T>` | Goes on with a task that was handed in: `SUBMIT.json` moves to `history/`, the lease starts again; with a pending stop order too (exit 4) | Wrong token; not handed in, `DONE` or `CANCELLED`; the worker holds another task (limits of `claim`) |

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

## 3. Handed in, waiting for a check

`SUBMITTED` stands between `CLAIMED` and `DONE`: `CLAIM.json` and `SUBMIT.json` (worker, submitted_at, files with
SHA-256, report) exist, `RESULT.json` does not.

- The write set stays held; the lease does not run, so the task never becomes `EXPIRED` and is not taken over.
- While it is `SUBMITTED`, the task does not count against `tasks.max_active_per_worker` and `tasks.max_active_total`:
  the worker may claim the next task. `resume` counts the limits again.
- It ends with `done --check <receipt>` of the holder (the old token), with `close` of the coordinating session
  (the files of `SUBMIT.json` unless `--file` names others), or goes back with `resume` or `release`.
- `renew` is refused; `note` writes the line and leaves the lease. `stop` and `cancel` work as on a held task.
- After a `stop` the task is `STOPPED` and counts against the limits again until its holder runs `release`. The holder
  sees the order only at its next command on this task, and may be at work on another one: tell it.
- Handed in, then stopped, and the holder does not come back: `takeover`, `close` and a second `stop` are refused. Take
  the token with `token <ID> --worker <holder>` and run `release` (the task is `OPEN` again), or `cancel` the task.
- The coordinating session sees it in `STATUS.md` under "For the project owner" and, after 7 days, under
  "Waiting over 7 days" (counted from `submitted_at`): have it checked, then the holder runs `done`, or run `close`.
