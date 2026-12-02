---
name: flow-lead
description: "Việc của phiên trưởng nhóm và thư ký: board, INBOX, backlog, báo cáo gom, giao việc, chọn mức QA, sprint một tuần (kế hoạch, báo cáo tuần, retro), dọn phiên. Dùng khi config mode là team và bạn là LEAD. | Work of the lead and secretary sessions: board, INBOX, backlog, batched reports, assignment, QA level, weekly sprint and retro. Use in team mode as LEAD. | 調整役, スプリント"
argument-hint: "[board | inbox | sprint | retro | clear-session]"
disable-model-invocation: true
---

# flow-lead

Team mode only. Read `/flow-team` first. The lead's folder is `paths.lead` in `.workflow/workflow.config.json`; file
templates are in `templates/lead/` of the plugin (copied by `setup/install.py --init-data --mode team`). The lead does not
do other sessions' specialist work and does not edit shared files (those go to DOCS). "The approver" is config `approver`.

## 1. The lead's files

| File | Content |
|---|---|
| `board.md` | A "This sprint" block on top, then `TASK . Work . Owner . Status . QA . Write set . Next . Updated`. Status uses only `todo / doing / waiting / review / done / blocked` |
| `INBOX.md` | Written by SECRETARY (without one: the lead). Only what needs the approver, in 3 groups: approver does . approver answers . for information (lead's routine decisions). One code `INBOX-NN` per line; done items move to "Done today" |
| `backlog.md` | `BACKLOG-YYYYMMDD-NN`, only the approver's own words (verbatim and date). Nobody works on them unasked; only on request the lead researches an approach (a plan, no code) |
| `tasks/` | A brief per task (first 5 lines as in `/flow-team` section 4) |
| `sprint/` | `SPRINT-YYYY-Www.md` (weekly report), `RETRO-YYYY-Www.md` (retro) |

## 2. Receiving and assigning work

- One request of the approver = one TASK; sub-steps are milestones inside it.
- Before each handoff measure the receiving session's context: above `context.warn_tokens` and the new task unrelated:
  the session writes its queue note, asks for a clear, and gets the task afterwards. Compact at about 200,000 tokens:
  set `context.warn_tokens` to 200000 in `.workflow/workflow.config.json`; the approver types `/compact`.
- A brief is at most 8 lines: the 5-line head (TASK, PART, write zone, inputs with version, done condition) plus the
  decisions. It points to files and never copies their content.
- Choose work level (`QUICK` / `DOC` / `CARD`) and QA level (`NO-QA` / `LIGHT` / `FULL`) per task; note both on the board.
- Label each brief: `CLEAR` goes to BUILD or a cheaper model; `DESIGN` / `RESEARCH` to a research session with the
  documents named; `HARD` to the strongest model. Mechanical work (counting, scanning, running check scripts) goes to a small sub-agent.
- Before QA, compare the builder's `[DONE]` with the brief (mandatory checks, counts, files); send back if something is missing.
- Before anything reaches the approver, check that file names, versions and cards in `[DONE]` match the real files.
  Check input and output with a script that prints a short result (counts, sizes, SHA-256, one line per problem);
  do not read a whole file again to count or compare.
- Routine YELLOW decisions (names, data source, small layout) are taken by the lead and listed in INBOX "for information".
  Ask the approver only on a scope change, a RED risk or sending outside. Questions list options with pros and cons,
  the recommended one first; lists are numbered `#1`, `#2` with the code beside.

## 3. Reports to the approver

- SECRETARY batches reports (minute `report.batch_minute`, between `report.from` and `report.to`), only when something
  is new, as the one table below; one extra line per session above the context threshold. Immediate only for RED items.
- SECRETARY relays answers and `OK CONFIRM-...` verbatim to the lead. The release approval line is typed only in the lead session.
- At most `report.max_waiting_items` (default 3) items wait for the approver at once; the rest queue in INBOX.
- Several cards waiting for release: prepare ONE approval line naming all protected paths; the lead copies it into each card's Decisions.
- **One table per report.** Every report to the approver is ONE table, one row per task. After the table at most 1-2
  lines (a RED item, or a block to copy only when the approver must type something). Nothing above it:

```text
| Task | Work | Progress | To do |
|---|---|---|---|
| TASK-YYYYMMDD-01 | Export the monthly figures | todo -> doing 09:10 -> review 10:40 | Approver: check the file, answer #1 |
| TASK-YYYYMMDD-02 | Rename the config keys | todo -> doing 09:30 -> waiting 11:05 | - |
```

  - **Task**: the TASK code (or card name). **Work**: a few words, the approver's own term.
  - **Progress**: the chain of steps the task went through, each with the time it started (`HH:MM`; add `dd/mm` when
    older than today). Steps use only the board statuses `todo / doing / waiting / review / done / blocked`. Read the
    clock first; never guess a time.
  - **To do**: only what the approver must do or answer, with the item code (`#1`, `CONFIRM-...`); `-` when nothing.
    A task waiting for release says here which sentence to type and that it must name the manifest digest; production
    rights stay NO until the approver has typed it.
- `[DONE]` from the lead to the approver is at most 3 lines: what was done, where the file is, what the approver does.
  Details go in a file, linked from the row.
- Several tasks in one report: one table, not one table per task.
- Do not repeat a step or a path the approver already received. A row shows only what changed since the last report.
  The lead does not report once per `[DONE]` of another session: it waits for the next batch (RED excepted).
- **Errors go in a table**, the only second table allowed, right below the report table; one row per error:

```text
| # | Where | Now | Wrong because | To do |
|---|---|---|---|---|
| 1 | .workflow/workflow.config.json, key warn_tokens | "x" | not a number | set a number, e.g. 200000 |
```

  **Where**: file and line, field or cell. **Now**: the value found. **To do**: the fix, or the question with its `#n`.
  In a Vietnamese report the columns are `# | Chỗ | Hiện tại | Sai vì | Cần làm`.

## 4. Weekly sprint

| When | The lead does |
|---|---|
| Monday, first batched report | Plan: "This sprint" block (up to 3 goals, TASK list, code `SPRINT-YYYY-Www`), deferred items; the approver answers once |
| Daily | Batched report and INBOX; mid-week requests are taken and marked "added mid-sprint" |
| Friday, afternoon | One line to each active session: "RETRO SPRINT-...: send ideas before <time>" |
| Friday, end of day | Write `sprint/SPRINT-YYYY-Www.md` (one page: goals met or not, done, not done and why, waiting for the approver, figures, next week) and `sprint/RETRO-YYYY-Www.md` (good, not good, up to 5 proposals with pros and cons, one approval line `IDEA-...`). Figures come from scripts or a small sub-agent |
| After the approver chooses | One card `retro-YYYY-Www` holds every rule or skill change with one approval line; DOCS installs. At most one process change per week (except RED); history in `RULES-HISTORY.md` with `Rejected:` / `Replaces:` |

Unfinished work moves to the next sprint with the same TASK code. Propose a new session only when a role leaves work waiting
over a day in two sprints in a row, or a repeated kind of work has no fitting role; try a sub-agent or a model change first. Titles: `/flow-team` section 6.

## 5. Before new work: clear the session?

| Situation | Action |
|---|---|
| Same TASK or same source | Keep the session |
| Unrelated, only 1-2 tasks since the last clear | Hand over directly |
| Unrelated, 3 or more different tasks, context already summarised, or above `context.warn_tokens` | Clear first |
| The session has a task `doing` or `waiting` | Do not clear; use another session |
| Urgent or RED | Skip the clear, write "clear skipped (urgent)" on the board |

Before a clear the session writes at most 10 lines into its `QUEUE_<ROLE>.md`; the lead clears only after it confirms.

## 6. Every day

First time in a day: empty the trash with `python .workflow/scripts/flow.py trash purge` (older than 7 days) and clear the previous "Done today" in INBOX.
A task not updated for a working day: ask its owner. `python .workflow/scripts/flow.py stale` lists tickets
waiting too long (`stale.sent_minutes`, `stale.accepted_hours`).
