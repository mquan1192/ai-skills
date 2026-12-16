---
name: lead
description: "Việc của phiên trưởng nhóm và thư ký: board, INBOX, báo cáo gom, giao việc, mức QA, sprint và retro. Dùng ở chế độ team khi là LEAD. | Lead and secretary work: board, INBOX, batched reports, assignment, QA level, weekly sprint and retro. Use in team mode as LEAD. | 調整役, スプリント"
argument-hint: "[board | inbox | sprint | retro | clear-session]"
disable-model-invocation: true
---

# q-flow:lead

Team mode only. Read the `team` skill first. The lead's folder is `paths.lead` in `.workflow/workflow.config.json`; file
templates are in `templates/lead/` of the plugin (copied by `setup/install.py --init-data --mode team`). The lead does not
do other sessions' specialist work and does not edit shared files (those go to DOCS). "The approver" is config `approver`.

## 1. The lead's files

| File | Content |
|---|---|
| `board.md` | A "This sprint" block on top, then `TASK . Work . Owner . Status . QA . Write set . Next . Updated`. Status uses only `todo / doing / waiting / review / done / blocked` |
| `INBOX.md` | Written by SECRETARY (without one: the lead). Only what needs the approver, in 3 groups: approver does . approver answers . for information (lead's routine decisions). One code `INBOX-NN` per line; done items move to "Done today" |
| `backlog.md` | `BACKLOG-YYYYMMDD-NN`, only the approver's own words (verbatim and date). Nobody works on them unasked; only on request the lead researches an approach (a plan, no code) |
| `tasks/` | A brief per task (first 5 lines as in the `team` skill, section 4) |
| `sprint/` | `SPRINT-YYYY-Www.md` (weekly report), `RETRO-YYYY-Www.md` (retro) |

## 2. Receiving and assigning work

- One request of the approver = one TASK; sub-steps are milestones inside it.
- Before each handoff measure the receiving session's context: above `context.warn_tokens` and the new task unrelated:
  the session writes its queue note, asks for a clear, and gets the task afterwards. Compact at about 200,000 tokens:
  set `context.warn_tokens` to 200000 in `.workflow/workflow.config.json` (or `context.window_tokens` with
  `warn_percent`, as the window differs by model); the approver types `/compact`. `setup/install.py --with-compact`
  adds the Compact instructions (what a summary keeps) to `CLAUDE.md`.
- Usage limits: before handing work to several sub-agents or starting a `FULL` review, look at the 5-hour and weekly
  usage (desktop app: its usage tool; elsewhere the usage screen of your version, or ask the approver). At or above
  `usage.warn_percent` (default 80) move the work later or give it a smaller model, and say so on the board.
- A brief is at most 8 lines: the 5-line head (TASK, PART, write zone, inputs with version, done condition) plus the
  decisions. It points to files and never copies their content. It names any command that needs the approver's
  permission, so the work is handed out while the approver is there to allow it.
- A new card gets its first ticket at once (`flow.py ticket send <card> --as LEAD --to <ROLE> --phase <PHASE>`);
  without an open ticket `ticket done` and `checkpoint` refuse.
- Choose work level (`QUICK` / `DOC` / `CARD`) and QA level (`NO-QA` / `LIGHT` / `FULL`) per task; note both on the board.
- Label each brief: `CLEAR` goes to BUILD or a cheaper model; `DESIGN` / `RESEARCH` to a research session with the
  documents named; `HARD` to the strongest model; `MECHANICAL` (counting, scanning, running check scripts) to a small
  sub-agent. The brief names the model of each part, taken from config `models` (`CLEAR`, `DESIGN`, `HARD`,
  `MECHANICAL`; never from memory), and gives the reason whenever the strongest model is used.
- Choices the lead or a session makes alone are recorded, not asked: `references/ruling.md` of the `team` skill.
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
- `[DONE]` from the lead to the approver is at most 2 lines: what was done and where the file is, what the approver
  does. Details go in a file, linked from the row. Lengths for every session: `references/confirm-and-qa.md` section 4 of the `team` skill.
- A turn started by another session's message (a `[DONE]`, a question), with nothing for the approver to do or
  decide: the lead updates the board and stays silent: no table, no NEXT block. It writes to the approver only when
  asked, when the approver must act or decide, or on a RED item.
- When the lead does write a report, it ends with the NEXT block: the line `**NEXT**`, then one bullet per waiting
  item, one session per bullet, never several items joined on one line:

```text
**NEXT**
- Waiting: <session> - <work>
- Waiting: <session> - <work>
```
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
over a day in two sprints in a row, or a repeated kind of work has no fitting role; try a sub-agent or a model change first. Titles: the `team` skill, section 6.

## 5. Before new work: clear the session?

| Situation | Action |
|---|---|
| Same TASK or same source | Keep the session |
| Unrelated, only 1-2 tasks since the last clear | Hand over directly |
| Unrelated, 3 or more different tasks, context already summarised, or above `context.warn_tokens` | Clear first |
| The session has a task `doing` or `waiting` | Do not clear; use another session |
| Urgent or RED | Skip the clear, write "clear skipped (urgent)" on the board |

Before a clear the session writes at most 10 lines into its `QUEUE_<ROLE>.md`; the lead clears only after it confirms.
The desktop app's clear tool may clear only the calling session (`session_id` "self"; hook `flow_clearguard.py`,
config `clearguard.enabled`, off by default). In the CLI the approver types `/clear` in that session.

## 6. Every day

First time in a day: empty the trash with `python .workflow/scripts/flow.py trash purge` (older than `trash.keep_days`,
default 7) and clear the previous "Done today" in INBOX.
A task not updated for a working day: ask its owner. `python .workflow/scripts/flow.py stale` lists tickets
waiting too long (`stale.sent_minutes`, `stale.accepted_hours`).

- **PART table per task**: on every `[DONE]` one Decisions line, then
  `flow.py board part <task> <PART> --session <name> --state <status> [--result <file>] [--next <t>]`, then the next
  handoff. The table (`<process_docs>/PARTS.md`) is read first after a compact or clear.
- **Check round** (optional schedule, once an hour at minute 00): run it only when the board has a session `doing`
  or `blocked`; otherwise skip it and write nothing. Order: `flow.py stale` -> sessions past their "check at" time
  (read their last events) -> context only of a session about to get work. Nothing found: write nothing. A schedule
  made inside the session ends when the app closes; set it again after reopening.
- **Before the machine is turned off** (30 minutes before): list the sessions that wait for a permission prompt
  and tell the approver in one line (allow or refuse now); hand out no work that needs a permission after that.

## 7. Where rules live

Everything below is read by Claude Code at the start of every turn, so it costs tokens in every turn:
`CLAUDE.md`, every `@import` in it, and each `.claude/rules/*.md` without a `paths:` key. Keep there only what most
turns need (safety, approval, language, who writes what). A rule for some files only goes into `.claude/rules/` with a
`paths:` list (loaded after a matching file was read; check your Claude Code version with `/context`). Detail for one
role or procedure goes into a skill or its references (loaded when used). Measure with
`python .workflow/scripts/flow.py preload` (limits `preload.claude_md_warn_kb` 26, `claude_md_max_kb` 30,
`total_max_kb` 40; optional line limits per file: `claude_md_max_lines`, `import_max_lines`, `rule_max_lines`, 0 = off) before and after a rule change.

## 8. Clean-up, daily report, closing a task

Each command prints a short summary and writes the full list to a file; read the summary, open the file only when needed.

- **Clean-up** (when a task ends, or once a week): `python .workflow/scripts/flow.py trash scan` lists candidates
  (old task folders, temp files, extracted archives; settings: config `trash.scan`) and moves nothing. The approver
  confirms each item (`#1 OK . #3 NO`). Then `python .workflow/scripts/flow.py trash move <path>... --reason "<why>"` for the
  confirmed items only. Never move an item nobody confirmed. Items stay restorable for `trash.keep_days` (7):
  `trash restore <id>`. Stop on any refusal and report it.
- **Daily report**: `python .workflow/scripts/flow.py daily` is a dry run that shows what it would write; run it again
  with `--apply` to write the report into `daily.folder`. It reads the project's own logs, never a chat transcript.
- **Before `[DONE]`**: `python .workflow/scripts/flow.py scope-check <card>` (files outside the write set) and
  `python .workflow/scripts/flow.py outscan <files>` (words that must not leave the project; list in `outscan.words_file`)
  on every file that goes outside. Any finding: fix or ask first; no `[DONE]` while one is open.
