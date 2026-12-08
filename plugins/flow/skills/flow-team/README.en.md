[Tiếng Việt](README.md) · English

# flow-team: working rules for several AI sessions

Plugin `flow` · version 2.1.0 · typed by the user only (`disable-model-invocation: true`) · `team` mode only

## 1. What the skill does, when to use it

`flow-team` is the shared rule set for a group of Claude sessions working on one project: each session holds one role,
each file has one writer, and the rules say what a session decides alone, what the lead (LEAD) decides and what needs
the approver; how to hand work over, how to report briefly, QA levels and context thresholds. The skill runs no command;
it is the guidance each session reads when it starts. Project values (session names, models, folders, thresholds, who
the approver is) come from the config. Project rules (`CLAUDE.md`, the policy file) take precedence over the skill.

**Use it** when the config says `mode: team` and several sessions work together. Examples (from
`evals/flow-team.triggers.json`; the skill is manual-only, so these prompts check that the model does **not** call it
on its own):

- "We run several AI sessions on one repo. Which roles do we need and who may write where?"
- "Draft a handoff note from the builder session to the reviewer session with the first-line format and the five-line brief."
- "Which QA level fits a draft doc, and which one needs a full independent review?"

**Do not use it** in `solo` mode (use `/flow-card`), to create a card or run its gate (`/flow-card`), or for the lead's
own work such as the board, INBOX and sprint (`/flow-lead`).

| Install | Command |
|---|---|
| Plugin (`/plugin install flow@ai-skills`) | `/flow-team` (Inference: the skill list shows `flow:flow-team`, the same naming as `flow:flow-card`) |
| Folder install | Only with `--folder --mode team`; type `/flow-team` |

Argument hint: `[roles | approval | handoff | qa]`.

## 2. How it works

```text
Approver ──(request)──> LEAD ──(5-line brief / ticket)──> BUILD ──(part)──> BUILD_M / BUILD_S
    ^                     │                                 │
    │                     │                                 └──(frozen ticket)──> REVIEW ──(PASS/FAIL)──> LEAD
    └── SECRETARY (INBOX, batched reports, relays answers verbatim) <──┘
```

**Roles** (key `team.roles`; full table in `templates/ROLES.md`):

| Role | Does | Writes only |
|---|---|---|
| LEAD | Splits and assigns work, decides routine choices, only release gate, only place the release approval line is typed | `paths.lead`, `CARD.md`, `STATUS.md` |
| SECRETARY (optional) | Channel to the approver, keeps INBOX, batched reports; without it LEAD does this | INBOX, confirm file |
| DOCS | Only writer of shared files (rules, templates, process scripts) | `shared_paths` |
| BUILD | Code, structured files, fixes; hands clear parts to BUILD_M / BUILD_S | `<task>/out/` |
| BUILD_M / BUILD_S | Clear parts / routine parts handed over; no design decisions | `<task>/out/_m/`, `<task>/out/_s/` |
| REVIEW / REVIEW_S | Independent check (full / light); never fixes the deliverable | `<task>/qa/` |
| OPS | Install and environment check | `<task>/qa/install/` |

**Starting a session** (`SKILL.md` § 6):

1. Read the project rules, this skill and the skill of your role; read your `QUEUE_<ROLE>.md` and do the waiting item.
2. Optional step timing: `python .workflow/scripts/flow.py steplog start <task> --step <CODE> --as <session>`, then
   `end`. Step codes: `INTAKE POLICY READ PLAN CONFIRM BUILD SELFCHECK QA FIX KB DELIVER CLEANUP OTHER`.
3. Process ideas go to DOCS as a request of type `improvement`; LEAD brings them to the weekly retro.

**Handoff and reports.** First line of every instruction and report: `[<TASK or card> . PART-NN] <sender> -> <receiver>`.
A brief opens with 5 lines: task and part, write zone, inputs with version, done condition, label (`CLEAR` / `DESIGN` /
`RESEARCH` / `HARD`). The receiver first answers "received: writing to ..., reading ... version ...". Reports are 6 to 8
lines at most: `[DONE <TASK>] result . path . Self-check . Cleanup` or `[BLOCKED <TASK>] reason`. No message only to say
"started", "in progress" or "thanks". Document work uses a `HANDOFF-<TASK>-to-<role>.md` file; code work uses the
tickets of `/flow-card`.

**Creating and naming sessions.** What the files describe:

- Each role is tied to one session. The sample config `config/workflow.config.team.json` sets a session title
  (`session_title`) and a model suggestion per role: LEAD "Lead" (Opus - high), DOCS "Docs" (Opus - medium), SECRETARY
  "Secretary" (Sonnet - medium), BUILD "Build" (Opus - high), BUILD_M "Build 2" (Opus - medium), BUILD_S "Build 3"
  (Sonnet - high), REVIEW "Review" (Opus - high), REVIEW_S "Review 2" (Sonnet - high), OPS "Ops" (Sonnet - high). Change
  them for your project; model names are suggestions, not permissions (`templates/ROLES.md`).
- A local session map `.workflow/sessions.local.json` (key `team.session_map_file`), shaped
  `{ "<ROLE>": { "title": "<session title>", "id": "<session id>" } }`. On `ticket send` in team mode the script prints
  the 4-line "bell" and, when the map has the receiving role, the line `Ring (local map, not stored): <title> <id>`;
  otherwise it says to paste the 4 lines into the receiving session. Session ids are never written into tickets or briefs.
- Another session taking over a role: the old session stops for good, the new one keeps the folders, card and ticket;
  `ticket takeover` needs `--session <new session title>`, and `log.md` gets `<session> as <ROLE> took over <card> at <digest>`.
- Proposing a new session (SKILL.md § 6): when the next task is unrelated and this session is above
  `context.warn_tokens`; when a part can run in parallel with a write set that overlaps no other; or when a role in
  `team.roles` has no session yet. The skill gives a copy block with the title and the first message (the 5-line brief
  head); the approver creates the session, the skill never does.
- Titles: a role session takes `team.roles.<ROLE>.session_title` (` 2`, ` 3` for a second or third one); a task session
  takes `[<project_name>] <short task>` (no `project_name`: the project folder name). The id goes into
  `team.session_map_file`, never into a shared file.
- Proposing a new role (`/flow-lead` § 4): when a role leaves work waiting over a day in two sprints in a row, or a
  repeated kind of work has no fitting role; try a sub-agent or a model change first.

## 3. Technologies used

- The skill is Markdown (`skills/flow-team/SKILL.md`, `references/confirm-and-qa.md`, `references/extra-rules.md`); the skill itself runs no code.
- Helper commands: `python .workflow/scripts/flow.py steplog | ticket | stale` (Python 3.8+, standard library only;
  `scripts/cardflow/steplog.py` uses `datetime`, `json`, `os`, `re`, `time`).
- Step log: one JSON line per event, append-only, in `<paths.process_log>/steps/<yyyy-MM>.jsonl`
  (`{at, event, task, step, type, session, model, result, note}`); never prompt text or file contents.
- Hook `flow_context.py` (`UserPromptSubmit`, started by `hooks/run-hook.sh`, needs bash): in team mode the reminder names
  the `QUEUE_<ROLE>.md` file (`i18n/*.json`, keys `flow.context.warn_team`, `flow.context.strong_team`).
- Templates made by `setup/install.py --init-data --mode team`: `ROLES.md`, `NAMES.md`, `RULES-HISTORY.md`, `POLICY.md`
  (from `POLICY.default.md`) in `paths.process_docs`; `roles/NOTES_ROLE.md`, `roles/QUEUE_ROLE.md`; the `lead/` folder.

## 4. Notable processing points

- **One writer per file.** One request = one task `TASK-YYYYMMDD-NN`, one board line, one brief, written by LEAD. Two
  tasks run in parallel only when their write sets do not overlap. Shared files are changed only by DOCS, on request.
- **Three approval levels** (`references/confirm-and-qa.md` § 3): GREEN, routine work in one's own zone, reported
  afterwards; YELLOW, decided by LEAD (order, assignment, scope inside the request, QA level); RED, decided by the
  approver (policy findings, deleting or moving files that are not one's own drafts, permissions and configuration,
  sending outside, source conflicts, going beyond scope, extra cost). In doubt between YELLOW and RED, choose RED.
- **RED confirm block** `CONFIRM-YYYYMMDD-NN`: what to approve, why, scope, options (recommended first), result if OK /
  NG; the approver answers with one line `OK CONFIRM-...` or `NG CONFIRM-... <reason>`. No sensitive data in the block
  (`[MASKED]`). One block, one decision.
- **Work levels and QA levels.** `QUICK` (no card, about 30 minutes), `DOC` (task folder, `_vNN` files), `CARD` (full
  `/flow-card` flow). QA: `NO-QA`, `LIGHT` (one small sub-agent runs the existing check script on the final version),
  `FULL` (independent REVIEW). All findings of one review go into one fix round; after two rounds on the same problem,
  stop and mark it `HARD`.
- **Context.** Measure before a handoff and at `[DONE]`. Above `context.warn_tokens` (default 200,000): with no work in
  progress, write the queue note and ask for `/clear`; with work in progress, ask for `/compact`. Above
  `context.strong_tokens` (default 500,000): clear or compact right after the current step. Before a clear: at most 10
  lines in `QUEUE_<ROLE>.md`.
- **Guard tools.** If the project has a hook or tool that blocks commands: the first line is a red warning
  `GUARD-<HHMM>: <guard> - <reason> - <what was being done>` without the blocked value; stop that action, no workaround;
  continue only when the approver types `GUARD-OK <HHMM> "<reason>"` in the blocked session.
- **Data.** Check files and pasted text against the policy file; never write passwords, API keys, tokens or private
  keys anywhere (`[MASKED]`). Test data made by the team must be recognisable (prefix `TEST-` or the word "Sample").
- **Batched rule publishing.** Changes to the rules file, skills, hooks and settings are published by DOCS at most twice
  a day (`team.docs.publish_windows`, default 12:00 and 17:30) or with the weekly retro card; at most one process change
  per week (RED excepted). History in `RULES-HISTORY.md` with `Rejected:` / `Replaces:` fields.

## 5. Install

**The `flow` plugin alone, team mode.**

1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v2.2.0.zip`; from GitHub: `mquan1192/ai-skills`), then `/plugin install flow@ai-skills`.
2. Run the installer in team mode: `python <plugin>/setup/install.py --target <project> --mode team --init-data` (dry
   run), read the plan, add `--apply` to write. The installer merges the keys of `config/workflow.config.team.json`
   into `.workflow/workflow.config.json`; existing values are never overwritten.
3. Edit `team.roles` (session titles, models, write zones) and, for the `Ring` line, create `.workflow/sessions.local.json`.

Folder install: add `--folder`; the skills `flow-team` and `flow-lead` are copied only with `--mode team`.

**From solo to team.** First close every ticket sent to `SOLO` (`ticket done <card> --as SOLO`); in team mode nobody can
use `--as SOLO`, and release refuses while such a ticket is open. `mode` is a release rule, so run the gate again before
the release.

**With the other plugins.** Reports and documents use the `writing-style` skill when installed
(`integrations.writing_style_skill`); otherwise check five points: figures and ids exact, facts separated from
assumptions, a source for each conclusion, short sentences, readable by an outsider.

**From version 1.** Skill `q-wf-team` became `flow-team` (`setup/rename-map.json`, row with `only_mode: team`);
`references/quy-tac-bo-sung.md` became `references/extra-rules.md`, `references/xac-nhan-va-qa.md` became
`references/confirm-and-qa.md`. Run `python setup/migrate.py --target <project>` (dry run), then `--apply`. Old names
keep working through redirect skills until 3.0.0.

**Portable package.** As for `flow-card`: `ai-skills-v2.1.0-portable.zip` (embedded Python 3.12.10). With one plugin
name, `install-all.cmd` passes the other options to `setup\install.py`, so
`install-all.cmd --target <project> flow --mode team --init-data` works (dry run); add `--apply` to write. Set
`AI_SKILLS_PYTHON` for the hooks to use this Python (`PORTABLE.txt` in the package).

## 6. Configuration, limits, troubleshooting, tests

**`team.*` keys** (`config/workflow.config.team.json`):

| Key | Default | Meaning |
|---|---|---|
| `team.roles.<ROLE>` | 9 roles, each with `session_title`, `session_id`, `model`, `writes` | Session title, model suggestion, write zone |
| `team.session_map_file` | `.workflow/sessions.local.json` | Local session map (relative path inside the project) |
| `team.shared_paths`, `shared_paths_except` | `docs/process/`, `docs/cards/README.md`, `docs/cards/_TEMPLATE/`; except `STATUS.md`, `PROGRESS.md`, `roles/` | Files only DOCS writes |
| `team.report` | minute 30, 09:30 to 17:30, at most 3 waiting items | Batched reports |
| `team.sprint` | 5 days, report on Friday | Sprint |
| `team.docs.publish_windows` | `12:00`, `17:30` | Rule publishing times |
| `team.stale` | sent 30 minutes, accepted 3 hours | Waiting-ticket thresholds (`flow.py stale`) |
| `team.steplog` | purge on, 90 days | Step log cleanup (`steplog purge`) |
| `team.limits` | 10 KB · 25 KB | Largest start-of-task file (`start_file_kb`) and main rules file (`rules_file_kb`) |
| `team.policy_file` | empty | The project's data policy file; empty: the skill asks once |

The last two keys are read by the skill while it works; no script checks them.

**Limits.** `--as` is logged, not proven. The scripts send no messages between sessions: the bell must be pasted into the
receiving session. Rules such as one `doing` task per session, report length and approval levels are followed by the
model; no script enforces them.

**Troubleshooting**

| Symptom | Fix |
|---|---|
| `--as SOLO` refused | The config is in `team` mode; use the real role (`--as BUILD` ...) |
| Release refuses because a ticket to `SOLO` is open | Set `mode: solo` for a moment, close the ticket, set `team` again, run the gate again |
| No `Ring` line | `.workflow/sessions.local.json` missing or without the receiving role; paste the 4 bell lines by hand |
| `session_map_file ... must be a relative path` | Use a relative path without `..` or a drive letter |

**Tests.** From `plugins/flow/`: `python -I -B tests/run_tests.py` (includes `test_skills.py` for skills and templates,
`test_cards_ticket.py`, and `test_cards_config.py` for the session map). Run on 02/12/2026: 192 tests, OK.
