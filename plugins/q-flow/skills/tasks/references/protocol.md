# Task protocol: commands, refusals, lease, stop, takeover

Contents: 1 Commands · 2 States · 3 Claim, lease and token · 4 Stop and cancel · 5 Takeover · 6 Several branches · 7 Formats

All commands: `python .workflow/scripts/flow.py task <command> ...` from the project root. `flow.py task --help`
prints the same list. Exit code 0 done, 1 refused (nothing written), 4 a stop order is pending.

## 1. Commands

| Command | Does | Refused when |
|---|---|---|
| `new <ID> --title <t> --write-set <path> [...] --done-when <t> [--part <t>] [--input <path>@<sha256\|version> ...] [--check-level none\|light\|full] [--label <t>] [--card <card>] [--by <worker>]` | Writes `TASK.json` | The ID exists; a required field is missing (the line names it) |
| `list [--open]` | Tasks and their state | - |
| `claim <ID> --worker <label> --context <tokens\|unknown> [--reason <t>] [--model <id>] [--tier <alias>]` | Writes `CLAIM.json`; prints `TOKEN <32 hex>` at the end of the line | Not `OPEN`; write set overlaps a held task; the worker already holds a task; context above `context.warn_tokens` without `--reason`; a stop order exists |
| `renew <ID> --token <T>` | Extends the lease; prints a pending stop order | Wrong token (the task was taken over) |
| `note <ID> --token <T> --text <t>` | One progress line; also extends the lease | As `renew` |
| `done <ID> --token <T> --file <path> [...] [--check <receipt.json>] [--choice "<what> \| <why> \| <undo>" ...] --report <t>` | Writes `RESULT.json`, frees the task | Wrong token; a file outside the write set; `check_level` not `none` and the receipt missing or not passed; a stop order is pending (exit 4) |
| `release <ID> --token <T>` | Frees an unfinished task, back to `OPEN`; a handled stop order moves to `history/` | Wrong token |
| `stop <ID> --reason <t> [--by <label>]` | Writes `STOP.json` of kind `stop` | The task is not held |
| `cancel <ID> --reason <t> [--by <label>]` | Writes `STOP.json` of kind `cancel`; nobody can claim it again | - |
| `takeover <ID> --worker <label> --context <tokens\|unknown> --checked "<what was looked at>" [--reason <t>]` | Takes an `EXPIRED` task; prints a new `TOKEN` | Lease not expired; `--checked` missing |
| `status [--write]` | Prints the summary; with `--write` builds `STATUS.md` and `status.json` | - |
| `decide <ID> [CHOICE-n accept\|reject] [--by <label>]` | Without a choice: lists the choices with their undo (read only). With one: writes `DECISIONS.json` | Task not `DONE`; the `CHOICE-n` is not in `RESULT.json`; `DECISIONS.json` malformed |
| `tier <ID>` | Prints tier, effort and reason of the tier picker | - |

Tier flags of `new`: `--spec-complete`, `--auto-check`, `--irreversible`, `--design-open`, `--failed-rounds N`.
`--check-level` defaults to `none`. `--input` takes a SHA-256 or a version; the worker compares it before starting.

## 2. States

Read from the files, never stored apart:

| State | Means |
|---|---|
| `OPEN` | Only `TASK.json` (or the claim was released) |
| `CLAIMED` | `CLAIM.json` with a lease still running |
| `EXPIRED` | The lease ran out; only `takeover` can take the task |
| `DONE` | `RESULT.json` written and the check passed for its `check_level` |
| `STOPPED` / `CANCELLED` | `STOP.json` exists |

## 3. Claim, lease and token

- A claim is atomic: one lock for the whole tasks folder (`<tasks.dir>/.lock`, created exclusively). Inside it the
  script checks the state, the write-set overlap and the limits, then writes `CLAIM.json`. Two sessions claiming at
  once: exactly one wins; the other is refused and picks another task. A lock left over 60 seconds is removed.
- Write-set overlap compares path prefixes after normalising (`/`, no `./`, case-insensitive on Windows). Paths and
  folders only, no wildcards: `src/` overlaps `src/a.py`.
- Lease: `tasks.lease_minutes` (default 120). `renew` and `note` extend it. Renew at every stop point; a session that
  goes quiet longer loses the task to a takeover.
- Token: `renew`, `note`, `done`, `release` need the `claim_token`. After a takeover the old token is refused, so a
  late writer can never overwrite the new holder's result.
- Limits: `tasks.max_active_per_worker` (default 1) and `tasks.max_active_total` (0 = none).

## 4. Stop and cancel

- `stop` asks the holder to stop. The holder sees `STOP <ID>: <reason>` at its next `renew`, `note` or `done`
  (exit 4; `renew` and `note` still record). `done` is refused. The holder writes the partial result with `note`,
  then runs `release`; the stop order moves to `history/` and the task is `OPEN` again.
- `cancel` does the same and the task can never be claimed again; `status` lists it under cancelled.
- There is no hook for stop orders: they are seen only at `renew`, `note`, `done`. Renew often.
- An expired task with a stop order can still be taken over; the new holder sees the stop and must `release`.

## 5. Takeover

Only for `EXPIRED` tasks. Before it, look at what the old holder left: its branch, pull request, files in the write
set, last `note` lines. Write what you looked at in `--checked`. The old `CLAIM.json` moves to `history/` with the
time in its name; continue from the files, not from memory.

## 6. Several branches (cloud projects)

When each session works on its own branch, commit `CLAIM.json` right after `claim` and push. A push refused as
non-fast-forward means another session pushed first: pull, run `claim` again; the script sees the task is held
and refuses, so pick another one. Not yet tested against a real remote (4.0.0).

## 7. Formats

- `--choice`: `"<what> | <why> | <undo>"`, may start with `CHOICE-n:`; numbered in order when not given.
- Receipt for `--check`: a JSON file whose `result` is `PASS` or `OK` (a card's `gate.json` qualifies).
- `DECISIONS.json`: `{"task": "<ID>", "decisions": [{"choice", "verdict": "accept"|"reject", "by", "at"}]}`; the last
  entry for a choice is the one in force.
- Times are UTC, `YYYY-MM-DDTHH:MM:SSZ` (`created_at` in `TASK.json`, `lease_until` in `CLAIM.json`).
- `STATUS.md` records `generated_at` and the SHA-256 of each `TASK.json` it was built from.
