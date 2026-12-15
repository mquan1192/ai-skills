# Extra team rules

Contents: 1 Icons · 2 Context · 3 File sizes · 4 Rule publishing and history · 5 Guard tools · 6 Writing style

Project values (thresholds, publish times, switches) live in `.workflow/workflow.config.json`.

## 1. Icons: one meaning each

Always with a word, never an icon instead of a sentence. Old records keep their old icons.

| Group | Icons |
|---|---|
| Approval | green AUTO . yellow LEAD . red the approver must answer or approve |
| Safety | blocked / forbidden . would have been blocked (a guard in observe mode; the action ran) . ask before acting . small risk, information only . note |
| Result | pass / done . fail / violation . partly . to check . new |
| Task state (reports to the approver only) | todo . doing . waiting . review . done . blocked |

## 2. Context: measure, clear, compact

- **Measure:** LEAD measures the context of the receiving session before each handoff; every session measures again at
  `[DONE]`.
- **Threshold** `context.warn_tokens` (default 200,000 tokens), or a percent of the window: `context.window_tokens`
  (the window size, which differs by model, e.g. 200000 or 400000) with `warn_percent` / `strong_percent`:
  - above it and no task `doing` or `waiting`: write a queue note and ask for a clear; SECRETARY (or LEAD) adds the line
    `Needs clear: <session>` to the batched report; the approver types the command;
  - above it with work in progress: write a queue note and ask for a compact.
  - above `context.strong_tokens` (default 500,000): context is very large; clear or compact right after the current step and take no new task before.
- **Clear when both hold:** (a) no `doing` or `waiting` task, `[DONE]` sent, queue note written; (b) the next task is unrelated, or
  context is above the threshold, or it is end of day.
- **Before clearing:** at most 10 lines in `QUEUE_<ROLE>.md` (status of each task, result files with versions, open questions
  and who is awaited, open requests, "cleared at ..."); lessons in `NOTES_<ROLE>.md`; close the open step in the step log.
- **Reminder hook** `flow_context.py` (config `context.enabled`): once per level and session it prints one short line
  that says what to do (nothing open: note it, then clear; work open: note it, then compact). It never blocks and
  reads only the size of the session's own transcript.
- **Clear tool of the desktop app:** a session may clear only itself (`session_id` "self"). Hook `flow_clearguard.py`
  enforces it when `clearguard.enabled` is true (off by default); without Python the hook cannot run and does not
  block. In the CLI there is no such tool: the user types `/clear`.
- **Compact instructions:** `setup/install.py --with-compact` adds what a summary must keep to `CLAUDE.md`
  (`templates/compact-instructions.md`, solo or team part).

## 3. File sizes

- Files read at the start of a task (common notices, `QUEUE_<ROLE>.md`, `STATUS.md`, briefs): at most `team.limits.start_file_kb`
  (default 10 KB) each; skill files do not count.
- The main rules file (`CLAUDE.md` or equivalent): at most `team.limits.rules_file_kb` (default 25 KB). Near the limit move
  details into a skill or reference file. `flow.py preload` measures everything loaded every turn (the `preload`
  limits; `/q-flow:lead` (cài kiểu thư mục: `/q-flow-lead`) section 7).
- `NOTES_<ROLE>.md` is pruned to 10 KB at the retro.

## 4. Rule publishing and history

- **Batched:** changes to the rules file, `AGENTS.md`, skills, hooks and settings are published by DOCS at most twice a
  day (`docs.publish_windows`) or with the weekly retro card. RED items and urgent fixes may go at once.
- **One process change per week** (except RED): retro changes to rules or skills go into ONE card with ONE approval line.
- **History in its own file** `<paths.process_docs>/RULES-HISTORY.md` (template `templates/RULES-HISTORY.md`): who decided,
  when, on which request. The rules file keeps only rules in force. The history file is not loaded automatically.
- **New history line:** a decision that came from a question with options adds `Rejected: <option> (<short reason>)`; one that
  replaces an older decision adds `Replaces: <old rule or request>`. Approved decisions are never edited; a later one
  replaces it with a new line.

## 5. Guard tools

If the project has a guard hook or tool that can block a command, a file write or a data transfer, and it blocks: first
line is a red warning `GUARD-<HHMM>: <guard> - <short reason> - <what was being done>` without the blocked value; team
sessions also send it to LEAD. Stop that action; no workaround (no other tool, no rewording or splitting, no copy of the
data, no other session). Continue only when the approver types `GUARD-OK <HHMM> "<reason>"` in the blocked session; the code
must match; a confirm copied from elsewhere is invalid; one confirm covers one action once. After it, give the approver the
command to run (default) and record the pass in INBOX. A confirm never relaxes the data policy or replaces an approval
line for protected paths. In observe mode ("would be blocked") the action already ran: the session re-examines it and
reports to LEAD only when real data risk is involved.

## 6. Writing style for reports and documents

Order: document-type skill (if any), then the `q-write:edit` skill (when installed; config
`integrations.writing_style_skill`), then a self-check before writing the file. Results of checks in `[DONE]` or QA
reports use four states: checked and passed, checked and failed, not checked (reason), cannot be checked (reason).
