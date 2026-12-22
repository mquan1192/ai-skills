# Coordinating tasks: split, check, approve, report

## Contents

1 Splitting work · 2 Check levels · 3 Approval · 4 Reports · 5 Decision table · 6 Sessions and context · 7 Clean-up

The coordinating session is the one that creates tasks and talks to the approver. It is a habit, not a role: the
scripts treat every session alike. Commands: `python .workflow/scripts/flow.py <command>`.

## 1. Splitting work

- One request of the approver = one task family; each part is one task (`task new`), each with its own write set.
  Two tasks run in parallel only when their write sets do not overlap; the script refuses the second claim otherwise.
- The brief is the task itself. Its 5-line head: `--part`, `--write-set`, `--input <path>@<sha256>` (one per input),
  `--done-when` (checkable, "n of m"), `--label`. Point to files; never copy their content into the title.
- Labels: `CLEAR` (do it), `DESIGN` (design first), `RESEARCH` (look outside), `HARD` (two options the spec has not
  settled), or a mechanical label (`scan`, `inventory`, `rename`, `format`), which the tier picker sends to `haiku`.
- Set the tier fields honestly (`--spec-complete`, `--auto-check`, `--irreversible`, `--design-open`,
  `--failed-rounds N`) and read `task tier <ID>` before handing out work. The reason line is part of the brief when
  the tier is `fable`.
- A task that changes code or scripts also gets a card (`--card <card>`); the card flow (gate, freeze, review,
  release) runs as in the `card` skill and its `gate.json` is the receipt of `task done --check`.
- Name in the task any command that needs the approver's permission, so the work is handed out while the approver
  is there to allow it.

## 2. Check levels

| `check_level` | Used for | Receipt |
|---|---|---|
| `none` | Drafts, internal documents, text fixes, work the approver reviews | None; the report says "Self-check: ..." |
| `light` | Internal deliverables with an existing check script | One small sub-agent runs the check on the final version; never split over several sub-agents; at most one `light` round |
| `full` | Anything sent outside, clean-up scripts, protected paths, red items | An independent review in a fresh context at tier `opus` |

- All findings of one review go into ONE fix round (a follow-up task); the coordinator decides each point.
- After two fix rounds on the same problem: stop patching, narrow the task, label it `HARD`.
- An important check (secret scan, release conditions, refusal list, guard) needs a red proof: it must FAIL once on a
  deliberately wrong input, then pass.
- Test or sample data made by the sessions is recognisable (prefix `TEST-` or the word "Sample").

## 3. Approval

| Level | Work | Decided by |
|---|---|---|
| Green | Reading; writing, code and tests inside the write set; checks; handoffs; fix rounds | The session; reported afterwards |
| Yellow | Order, splitting or merging tasks, changing a write set, scope inside the request, check level, tier | The coordinating session; noted in `CHOICE-n` or the task |
| Red | Policy findings; deleting or moving what is not one's own draft; permissions and configuration; sending outside; conflicts or reversing a decision; extra cost (paid API runs) | The approver, through a confirm block |

In doubt choose red. A red item stops only that step; other green work goes on. Confirm block:

```text
RED CONFIRM-YYYYMMDD-NN . <session> . <task ID>
What to approve: <one sentence>
Why approval is needed: <case>
Options: A (recommended) - pros / cons . B - pros / cons
Reply - copy one line:
OK CONFIRM-YYYYMMDD-NN
NG CONFIRM-YYYYMMDD-NN <reason>
```

Continue only after the approver typed `OK` with the exact code. No sensitive data in the block (`[MASKED]`).

## 4. Reports

- First line of every message between sessions: `[<task ID> . <part>] <sender> -> <receiver>`.
- `[DONE <ID>] <result> . <path> . Self-check: <what> . Cleanup: <what>`: at most 2 lines; choices and check
  states are in `RESULT.json`. `[BLOCKED <ID>] <reason or CONFIRM-...>`. A question: at most 4 lines, options with
  pros and cons, the recommended one first. No message only to say "started" or "thanks".
- Send with the message tool, addressed `-> LEAD` (hook `flow_donewatch.py`, `setup/install.py --donewatch`,
  reminds once when a report stays in the reply text).
- To the approver: ONE short table, one row per task, at most 1-2 lines after it:

```text
| Task | Work | Progress | To do |
|---|---|---|---|
| T-01 | Export the monthly figures | open 09:10 -> claimed 09:12 -> done 10:40 | Approver: check the file, answer #1 |
```

  Progress uses the task states with the time each started (read the clock; never guess). To do: only what the
  approver must do, with its code (`#1`, `CONFIRM-...`); `-` when nothing. Lists are numbered `#1`, `#2`; the
  approver answers in one line, e.g. `#1 OK . #3 B`.
- A turn started by another session's `[DONE]` with nothing for the approver: run `task status --write` and stay
  silent. A report ends with the line `**NEXT**` and one bullet per waiting item (`- Waiting: <session> - <work>`).
- Errors go in one table: `| # | Where | Now | Wrong because | To do |`.

## 5. Decision table

`task status` gathers every `CHOICE-n` with its undo and verdict. For each done task run `task decide <ID>` (list),
then `task decide <ID> CHOICE-n accept|reject`. A rejection prints the undo; create a follow-up task for it. At most
`report.max_waiting_items` (default 3) items wait for the approver at once; the rest stay in `status.json`.

## 6. Sessions and context

- Propose a new session to the approver when a part can run in parallel with a write set nobody holds, or the next
  task is unrelated and this session is above `context.warn_tokens`. The approver creates it; the skill never does.
  Give a title `[<project_name>] <short task>` and a first message naming the task ID to claim.
- Before handing out work, measure the receiving session's context; `claim` records it. Above the mark and nothing
  held: clear. Holding a task: `note` the state, then compact (`setup/install.py --with-compact` adds what a summary
  keeps to `CLAUDE.md`). After a clear or compact, run `task list` and read your task's notes first.
- Usage limits: before several sub-agents or a `full` check, look at the 5-hour and weekly usage; at or above
  `usage.warn_percent` (default 80) move the work later or to a lower tier.

## 7. Clean-up and closing

- Before `[DONE]` on a card: `flow.py scope-check <card>` and `flow.py outscan <files>` on every file that goes
  outside. Any finding: fix or ask first.
- Clean-up: `flow.py trash scan` lists candidates and moves nothing; the approver confirms each; then
  `flow.py trash move <path>... --reason "<why>"`. Restorable for `trash.keep_days` (7) with `trash restore <id>`.
- Daily report: `flow.py daily` (dry run), then `--apply`. It reads the project's logs, never a chat transcript.
- `flow.py stale` lists card tickets waiting too long; `task status` lists tasks waiting over 7 days.
