# Task protocol: commands, refusals, lease, stop, takeover

## Contents

1 Commands · 2 States and files · 3 Claim, lease and token · 4 Stop and cancel · 5 Takeover · 6 Cloud sessions and worktrees · 7 Receipts and formats · 8 Autonomy commands

All commands: `q flow task <command> ...` from the project root; `q flow task --help` prints the list. Each that
writes adds one line to `tasks.log` in `paths.process_log`. Exit code 0 done, 1 refused (nothing written), 4 a stop
order is pending.

## 1. Commands

| Command | Does | Refused when |
|---|---|---|
| `new <ID> --title <t> --write-set <path> [...] --done-when <t> [--part <t>] [--input <path>@<sha256\|version> ...] [--check-level none\|light\|full] [--label <t>] [--card <card>] [--skill <plugin:skill> ...] [--by <worker>]` | Writes `TASK.json` | The ID exists; a required field is missing (the line names it); a `--skill` that does not exist |
| `list [--open]` | Tasks and their state | - |
| `claim <ID> --worker <label> --context <tokens\|unknown> [--reason <t>] [--model <id>] [--tier <alias>]` | Writes `CLAIM.json`; prints `TOKEN <32 hex>` at the end of the line | Not `OPEN`; write set overlaps a held task; the worker already holds a task; context above `context.warn_tokens` without `--reason`; `--context unknown` without `--reason` when `context.require_tokens` is on; a stop order exists |
| `renew <ID> --token <T>` | Extends the lease; prints a pending stop order | Wrong token (the task was taken over); `SUBMITTED`, `DONE` or cancelled |
| `note <ID> --token <T> --text <t>` | One progress line; also extends a running lease | Wrong token; `DONE` |
| `done <ID> --token <T> --file <path> [...] [--check <receipt.json>] [--verdict pass\|fail] [--choice "<what> \| <why> \| <undo>" ...] --report <t>` | Writes `RESULT.json`, frees the task | Wrong token; a file outside the write set; `check_level` not `none` and the receipt missing, not passed or not for these files (section 7); a stop order is pending (exit 4) |
| `release <ID> --token <T>` | Frees an unfinished task | Wrong token |
| `stop <ID> --reason <t> [--by <label>]` | Asks the holder to pause | The task is not held |
| `cancel <ID> --reason <t> [--by <label>]` | Withdraws the task for good | - |
| `takeover <ID> --worker <label> --context <tokens\|unknown> --checked "<what was looked at>" [--reason <t>]` | Takes an `EXPIRED` task; prints a new `TOKEN` | Lease not expired; `--checked` missing; cancelled; handed in |
| `status [--write]` | Prints the summary; with `--write` builds `STATUS.md` and `status.json`. One line warns when `STATUS.md` passes `limits.start_file_kb` (default 10) | - |
| `archive [--days N] [--apply]` | Moves the folders of tasks done or cancelled over N days ago (default 14) to `<tasks.dir>-archive/`. Dry run without `--apply` | Keeps, with the reason, a task still held or with an undecided `CHOICE-n`. An archived ID cannot be used again |
| `decide <ID> [CHOICE-n accept\|reject \| --all accept\|reject] [--by <label>]` | Without a choice: lists the choices with their undo (read only). With one: writes `DECISIONS.json`; `--all`: every choice without a verdict | Task not `DONE`; the `CHOICE-n` is not in `RESULT.json`; `DECISIONS.json` malformed |
| `tier <ID>` | Prints tier, effort and reason of the tier picker | - |

More commands (`token`, `close`, `edit`, `submit`, `resume`): `task-end.md`.

Tier flags of `new`: `--spec-complete`, `--auto-check`, `--irreversible`, `--design-open`, `--failed-rounds N`.
Give `--tier` and `--model` at `claim` when you know them: `claim` and `done` add a line (tier wanted and used) to
`models.jsonl` in `paths.process_log`. `--check-level` defaults to `none`.

## 2. States and files

Read from the files, never stored apart:

| State | Means |
|---|---|
| `OPEN` | Only `TASK.json` (or the claim was released) |
| `CLAIMED` | `CLAIM.json` (worker, token, lease, context, tier, notes) with a lease still running |
| `SUBMITTED` | `SUBMIT.json`: handed in, waits for a check, no lease (`task-end.md` section 3) |
| `EXPIRED` | The lease ran out; only `takeover` can take the task |
| `DONE` | `RESULT.json` (files with SHA-256, receipt, choices, report) written |
| `STOPPED` / `CANCELLED` | `STOP.json` (kind, reason, by, at) exists |

## 3. Claim, lease and token

- A claim is atomic: one lock for the whole tasks folder. Two sessions claiming at once: exactly one wins; the other
  picks another task. A lock left over 60 seconds is removed.
- Overlap compares path prefixes (`/`, no `./`, case-insensitive on Windows). Paths only, no wildcards:
  `src/` overlaps `src/a.py`.
- Lease: `tasks.lease_minutes` (default 120). A session that goes quiet longer loses the task to a takeover.
- Token: `renew`, `note`, `submit`, `resume`, `done`, `release` and `edit` of a held task need it. After a takeover the
  old token is refused: a late writer never overwrites the new result.
- Limits: `tasks.max_active_per_worker` (default 1) and `tasks.max_active_total` (0 = none).

## 4. Stop and cancel

No hook announces a stop order: the holder sees `STOP <ID>: <reason>` (exit 4) only at its next `renew`, `note` or
`done`, so renew often. `done` is refused. The holder stops writing files at once, records the partial result with
`note`, then runs `release`.

- `stop`: after `release` the order moves to `history/` and the task is `OPEN` again.
- `cancel` is final: after `release` the task stays `CANCELLED`; no `claim` or `takeover` is accepted. `note` still
  records (exit 4) without extending the lease. The write set stays held until the `release` or the end of the lease:
  hand out no overlapping write set before the old holder has answered.
- An expired task with a `stop` can be taken over (the new holder sees the stop and must `release`); one that was
  handed in cannot: `task-end.md` section 3.

## 5. Takeover

Only for `EXPIRED` tasks. Check first, in this order: result file, branch and pull request, last note,
session state, then one question to that session. Write what you looked at in `--checked`. The old `CLAIM.json` moves
to `history/`; continue from the files, not from memory.

## 6. Cloud sessions and worktrees

- A claim locks only sessions that share one `.workflow/` folder.
- Cloud sessions and worktrees: the coordinating session gives each session one task ID in its first message. The claim
  is then a record, not a lock. Take no other task from the list.
- Free picking across branches: push every claim to one shared branch. Only an accepted push is a claim; one to
  your own branch proves nothing.
- Local worktrees: run the task commands with `--root <main checkout>`, so all sessions use one task folder. Card
  commands need the files of the worktree: commit `.workflow/`, or work in the main checkout.
- Without `--root`, `q flow` warns on stderr when it runs in a linked worktree and uses another checkout's `.workflow/`.
- Commit and push before you go idle: a reclaimed cloud machine loses unpushed work.
- Tested with local git clones and worktrees; not yet from cloud sessions against a hosted remote.

## 7. Receipts and formats

- `--check` takes a JSON file whose `result` is `PASS` or `OK`: a card's `receipts/gate.json`, or the receipt of another
  check: `{"result": "PASS", "command": "npm run lint", "files": [{"path": "src/a.py", "sha256": "<64 hex>"}]}`.
  Every `--file` must be listed with its current SHA-256, at every `check_level`; otherwise `done` is refused. A receipt
  from before the last edit does not count: run the check again.
- `--choice` may start with `CHOICE-n:`; else numbered in order.
- `DECISIONS.json`: the last entry for a choice is the one in force.
- Times are UTC, `YYYY-MM-DDTHH:MM:SSZ`.
- `STATUS.md` records `generated_at` and the SHA-256 of each `TASK.json` it was built from.

## 8. Autonomy commands

Read-only; exit 0 `GO`, 1 `ASK`, 2 wrong arguments. `q flow autonomy write | command | merge` take the 4 stop cases as
flags `--irreversible`, `--sensitive`, `--outside`, `--plan-broken`: any of them gives `ASK`. `merge` says `GO` only at
level `standard` with required checks on the repository. `level` prints the level in force, `env` prints
`environment.kind`.
