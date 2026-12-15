[Tiếng Việt](README.md) · English

# flow-lead: the work of the lead and secretary sessions

Plugin `flow` · version 2.1.0 · typed by the user only (`disable-model-invocation: true`) · `team` mode only

## 1. What the skill does, when to use it

`flow-lead` guides the lead session (LEAD) and the secretary session (SECRETARY) through the coordination work: keep the
board, INBOX and backlog; take requests and assign work with short briefs; choose work and QA levels; report to the
approver in one table; run a one-week sprint (plan, weekly report, retro); decide when to clear a session. The lead does
not do other sessions' specialist work and does not edit shared files (that is DOCS's job). The skill assumes
`/q-flow:team` (folder install: `/flow-team`) has been read.

**Use it** when the config says `mode: team` and you are in the LEAD (or SECRETARY) session. Examples (from
`evals/lead.triggers.json`; the skill is manual-only, so these prompts check that the model does **not** call it
on its own):

- "Plan the one-week sprint for the team: priorities, who takes what, and the QA level for each task."
- "Batch the session reports into one hourly summary that only keeps what the approver must see."
- "Prepare the retro: what went well, what did not, and which process changes to propose."

**Do not use it** in `solo` mode, to run the gate or release of a card (`/q-flow:card` (folder install: `/flow-card`)), to look up the shared team rules
(`/q-flow:team`), or only to polish a report's wording (skill `writing-style`).

| Install | Command |
|---|---|
| Plugin (`/plugin install q-flow@qkit`) | `/q-flow:lead` |
| Folder install | Only with `--folder --mode team`; type `/flow-lead` |

Argument hint: `[board | inbox | sprint | retro | clear-session]`.

## 2. How it works

**The lead's files** (folder `paths.lead`, default `lead/`; templates in `templates/lead/`):

| File | Content |
|---|---|
| `board.md` | A "This sprint" block on top, then `TASK . Work . Owner . Status . QA . Write set . Next . Updated`. Status only `todo / doing / waiting / review / done / blocked` |
| `INBOX.md` | Written by SECRETARY (without one: LEAD). Only what needs the approver, 3 groups: approver does, approver answers, for information. One code `INBOX-NN` per line |
| `backlog.md` | `BACKLOG-YYYYMMDD-NN`, only the approver's own words. Nobody works on them unasked; only on request does LEAD research an approach (a plan, no code) |
| `tasks/` | One brief per task (first 5 lines as in `/q-flow:team` § 4) |
| `sprint/` | `SPRINT-YYYY-Www.md` (weekly report), `RETRO-YYYY-Www.md` (retro) |

**Taking and assigning work** (`SKILL.md` § 2):

1. One request of the approver = one TASK; sub-steps are milestones inside it.
2. Before each handoff, measure the receiving session's context. Above `context.warn_tokens` and the new task unrelated:
   that session writes its queue note, asks for a clear and gets the task afterwards.
3. Write a brief of at most 8 lines: the 5-line head (TASK, PART, write zone, inputs with version, done condition) plus
   decisions. The brief points to files and never copies them.
4. Choose the work level (`QUICK` / `DOC` / `CARD`) and the QA level (`NO-QA` / `LIGHT` / `FULL`); note both on the board.
5. Label it: `CLEAR` to BUILD or a cheaper model; `DESIGN` / `RESEARCH` to a research session with the documents named;
   `HARD` to the strongest model. Mechanical work (counting, scanning, running check scripts) goes to a small sub-agent.
6. Before QA, compare the builder's `[DONE]` with the brief; send it back if something is missing. Before anything
   reaches the approver, check file names, versions and cards against the real files with a script that prints a short
   result (counts, sizes, SHA-256).

**Reports to the approver** (`SKILL.md` § 3): one table per report, one row per task; at most 1 to 2 lines after it.

```text
| Task | Work | Progress | To do |
|---|---|---|---|
| TASK-YYYYMMDD-01 | Export the monthly figures | todo -> doing 09:10 -> review 10:40 | Approver: check the file, answer #1 |
```

Progress is the chain of steps with the time each started (`HH:MM`, plus `dd/mm` when older than today), board statuses
only; read the clock first, never guess a time. To do holds only what the approver must do, with its code (`#1`,
`CONFIRM-...`), or `-`.

**One-week sprint** (`SKILL.md` § 4):

```mermaid
flowchart LR
    A["Monday: plan<br/>up to 3 goals"] --> B["Daily: batched reports, INBOX"]
    B --> C["Friday afternoon: ask for retro ideas"]
    C --> D["Friday end of day:<br/>SPRINT-...md + RETRO-...md"]
    D --> E["Approver chooses → one card retro-YYYY-Www,<br/>one approval line, DOCS installs"]
```

**Clear before new work?** (`SKILL.md` § 5): same TASK or same source, keep the session; unrelated and only 1 to 2 tasks
since the last clear, hand over directly; 3 or more different tasks, context already summarised, or above
`context.warn_tokens`, clear first; a session with a `doing` or `waiting` task is not cleared, use another one; urgent
or RED, skip the clear and write "clear skipped (urgent)" on the board.

**Every day** (`SKILL.md` § 6): the first time in a day run `python .workflow/scripts/flow.py trash purge` (removes
trash items older than 7 days) and clear the previous "Done today" in INBOX; a task not updated for a working day, ask
its owner; `flow.py stale` lists tickets waiting too long.

**Proposing a new session.** A new role only when a role leaves work waiting over a day in two sprints in a row, or a
repeated kind of work has no fitting role; try a sub-agent or a model change first. When to propose a session and how to
name it: `/q-flow:team` section 6 (role titles from `team.roles.<ROLE>.session_title`, task sessions
`[<project_name>] <short task>`; the approver creates the session).

## 3. Technologies used

- The skill is Markdown (`skills/lead/SKILL.md`) and runs no code of its own.
- Commands it uses: `flow.py trash purge`, `flow.py stale`, `flow.py board`, `flow.py steplog report`, `flow.py release`
  (Python 3.8+, standard library only; `scripts/cardflow/`).
- `steplog report [<task>] [--type <type>] [--from yyyy-MM-dd] [--to yyyy-MM-dd] [--csv <path>]` gives the weekly
  figures from `<paths.process_log>/steps/<yyyy-MM>.jsonl` (`scripts/cardflow/steplog.py`).
- Templates: `templates/lead/board.md`, `INBOX.md`, `backlog.md`, `sprint/SPRINT-YYYY-Www.md`, `sprint/RETRO-YYYY-Www.md`,
  copied by `setup/install.py --init-data --mode team`.

## 4. Notable processing points

- **One table per report.** No step or path the approver already received is repeated; a row shows only what changed
  since the last report. LEAD does not report once per `[DONE]` of another session; it waits for the next batch (RED excepted).
- **Batched reports.** SECRETARY batches at minute `team.report.batch_minute` between `report.from` and `report.to`
  (defaults minute 30, 09:30 to 17:30), only when something is new. At most `report.max_waiting_items` (default 3) items
  wait for the approver at once; the rest queue in INBOX.
- **Errors in a report go in a table** right below the report table, one row per error, columns
  `# | Where | Now | Wrong because | To do` (Vietnamese report: `# | Chỗ | Hiện tại | Sai vì | Cần làm`). Example from
  the skill: `| 1 | .workflow/workflow.config.json, key warn_tokens | "x" | not a number | set a number, e.g. 200000 |`.
- **The release approval line** is typed only in the LEAD session. Several cards waiting: LEAD prepares one approval line
  naming every protected path and copies it into each card's Decisions. A task waiting for release says in To do which
  sentence to type and that it must name the manifest digest; production rights stay NO until the approver has typed it.
- **Routine (YELLOW) decisions** such as names, data source or small layout are taken by LEAD and listed in INBOX "for
  information". Ask the approver only on a scope change, a RED risk or sending outside. Questions list options with pros
  and cons, the recommended one first, numbered `#1`, `#2`.
- **Retro.** One card `retro-YYYY-Www` holds every rule or skill change with one approval line `IDEA-...`; at most one
  process change per week (RED excepted); history in `RULES-HISTORY.md`. Unfinished work moves to the next sprint with
  the same TASK code.
- **Compact at about 200,000 tokens:** set `context.warn_tokens` to 200000 in `.workflow/workflow.config.json`; the
  approver types `/compact`.

## 5. Install

**The `flow` plugin alone, team mode.**

1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v2.1.0.zip`; from GitHub: `mquan1192/ai-skills`), then `/plugin install q-flow@qkit`.
2. `python <plugin>/setup/install.py --target <project> --mode team --init-data` (dry run), read the plan, add `--apply`.
   This creates the `lead/` folder with the templates above; existing files are never overwritten.
3. Open the LEAD session (and SECRETARY if used), type `/q-flow:team`, then `/q-flow:lead` (folder install: `/flow-lead`).

Folder install: add `--folder`; the `flow-lead` skill is copied only with `--mode team`.

**With the other plugins.** Reports use the `writing-style` skill when installed. With a `.qkb/` folder, facts are looked
up with `kb-search` first. Without them flow still works in full.

**From version 1.** Skill `q-wf-lead` became `flow-lead` (`setup/rename-map.json`, row with `only_mode: team`). Run
`python setup/migrate.py --target <project>` (dry run), then `--apply`; old names keep working through redirect skills
until 3.0.0.

**Portable package.** `ai-skills-v2.1.0-portable.zip`: `install-all.cmd --target <project> flow --mode team --init-data`
(dry run), add `--apply` to write; `setx AI_SKILLS_PYTHON "<folder>\python\python.exe"` for the hooks to use the bundled Python.

## 6. Configuration, limits, troubleshooting, tests

**Keys it uses** (`.workflow/workflow.config.json`):

| Key | Default | Used for |
|---|---|---|
| `approver` | `owner` | The approver |
| `paths.lead` | `lead` | The lead's folder |
| `context.warn_tokens`, `strong_tokens` | 200,000, 500,000 | Clear / compact decisions |
| `team.report.batch_minute`, `from`, `to`, `max_waiting_items` | 30, `09:30`, `17:30`, 3 | Batched reports |
| `team.sprint.length_days`, `report_day` | 5, `Friday` | Sprint |
| `team.stale.sent_minutes`, `accepted_hours` | 30, 3 | `flow.py stale` |
| `team.steplog.purge_enabled`, `purge_days` | `true`, 90 | `steplog purge` |
| `trash.keep_days` | 7 (`scripts/cardflow/trash.py`; not in the sample config) | Trash restore window |

**Limits.** The sprint calendar, report hours and report length are followed by the model; no timer or script sends
reports on its own. Weekly figures come from a script (`steplog report`) or a small sub-agent.

**Troubleshooting**

| Symptom | Fix |
|---|---|
| No `lead/` folder | Run the installer again with `--init-data --mode team --apply` |
| `stale` lists nothing | `RELEASED` / `CANCELLED` cards are skipped; check the `team.stale` thresholds |
| `trash purge` removes nothing | Items are younger than `trash.keep_days`; `trash list` shows each item's age |

**Tests.** From `plugins/q-flow/`: `python -I -B tests/run_tests.py` (includes `test_skills.py` for skills and templates,
`test_cards_board.py`, `test_cards_stale.py`, `test_cards_steplog.py`, `test_trash.py`); `python -I -B
tests/red_proof_trash.py`. Run on 02/12/2026: 192 tests, OK.
