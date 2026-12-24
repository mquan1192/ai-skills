# Coordinating tasks: split, check, approve, report

## Contents

1 Splitting work · 2 Check levels · 3 Approval · 4 Reports · 5 Decision table · 6 Sessions and context · 7 Clean-up

The coordinating session creates tasks and talks to the approver. It is a habit, not a role: `q flow` treats every
session alike.

Built-in features first where they fit (state on 22/12/2026): in a cloud Project let the coordinator start the threads
and use q-flow only for write sets and receipts; in one session use sub-agents, not tasks; permission modes are what
really blocks an action, `autonomy` is an agreement.

## 1. Splitting work

- One request of the approver = one task family; each part is one task (`task new`) with its own write set. Two tasks
  run in parallel only when their write sets do not overlap.
- Cloud sessions or worktrees: name one task ID in each session's first message (protocol section 6). Free picking from
  the list is only for sessions that share one folder.
- The brief is the task itself. Its 5-line head: `--part`, `--write-set`, `--input <path>@<sha256>` (one per input),
  `--done-when` (checkable, "n of m"), `--label`. Point to files; do not copy them.
- Name the skill whose process fits, if any (`--skill`; in a brief `Use the skill q-code:rust to ...`), and ask for the last
  line `Skills opened: <names, or none>`. `q flow skills <plan>` checks names and marks those only the user can open (give
  the path of their `SKILL.md`); `--runs` counts what was opened.
- Labels: `CLEAR` (do it), `DESIGN` (design first), `RESEARCH` (look outside), `HARD` (two options the spec has not
  settled), or a mechanical label (`scan`, `inventory`, `rename`, `format`), which the tier picker sends to `haiku`.
- Set the tier fields honestly (`--spec-complete`, `--auto-check`, `--irreversible`, `--design-open`,
  `--failed-rounds N`) and read `task tier <ID>` before handing out work. Tier `fable`: its reason line goes in the
  brief.
- Change `CLAUDE.md`, rules or an open task's brief only between phases.
- A search sub-agent answers found, not found, or shown absent (with the command). Counts come from a command, never
  from memory.
- A task that changes code or scripts also gets a card (`--card <card>`): it runs as in the `card` skill, and its
  `gate.json` is the receipt of `task done --check`.
- Name in the task any command that needs the approver's permission, so that the approver is there to allow it.

## 2. Check levels

| `check_level` | Used for | Receipt |
|---|---|---|
| `none` | Drafts, internal documents, text fixes, work the approver reviews | None; the report says "Self-check: ..." |
| `light` | Internal deliverables with an existing check script | One small sub-agent runs the check on the final version; never split over several sub-agents; at most one `light` round |
| `full` | Anything sent outside, clean-up scripts, protected paths, red items | An independent review in a fresh context at tier `opus` |

- Every check has one state: PASS (you ran it now), FAIL, NOT RUN (reason), N/A (reason). Reading code and finding it
  right is not a PASS. Zero tests run is NOT RUN, even with exit code 0.
- Never write a receipt by hand. `--check` names a file that a command wrote for the current files.
- All findings of one review go into ONE fix round (a follow-up task); the coordinator decides each point.
- After two fix rounds on the same problem: stop patching, narrow the task, label it `HARD`. After two failed rounds,
  escalate with three lines: how to reproduce, hypotheses tried, shared assumption nobody checked.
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
- Send with the message tool, addressed `-> LEAD`. The optional hook `flow-donewatch` (`q setup plugin flow --target .
  --donewatch --apply`) reminds once when a report stays in the reply text.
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
- Before handing out work, measure the receiving session's context. `q setup plugin flow --target . --with-compact
  --apply` adds to `CLAUDE.md` what a summary must keep. After a clear or compact, run `task list` and read your task's
  notes first.
- Usage limits: before several sub-agents or a `full` check, look at the 5-hour and weekly usage; at or above
  `usage.warn_percent` (default 80) move the work later or to a lower tier.

## 7. Clean-up and closing

- Before `[DONE]` on a card: `q flow scope-check <card>` and `q flow outscan <files>` on every file that goes outside.
  Any finding: fix or ask first.
- Clean-up: `q flow trash scan` lists candidates and moves nothing; the approver confirms each; then
  `q flow trash move <path>... --reason "<why>"`. Restorable for `trash.keep_days` (7) with `trash restore <id>`.
- `STATUS.md` too long: `task archive` (dry run), then `--apply`.
- Daily report: `q flow daily` (dry run), then `--apply`. It reads the project's logs, never a chat transcript.
- `q flow stale` lists card tickets waiting too long; `task status` lists tasks waiting over 7 days.
