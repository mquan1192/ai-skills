# Approval levels, confirm block, handoff and QA levels

Contents: 1 Confirm block · 2 Work levels and QA levels · 3 Approval levels · 4 Handoff and reports

## 1. Confirm block (RED)

A session that needs a RED decision stops at exactly that step (other GREEN work continues) and sends the block to LEAD
(card work: only to LEAD; other work: shown in its own chat and sent to LEAD). LEAD records it in INBOX and shows it to the
approver at once.

```text
RED CONFIRM-YYYYMMDD-NN . <session> . TASK-...
What to approve: <one sentence: exactly what will happen>
Why approval is needed: <case from section 3>
Scope: <files / recipient / count>
Options: A (recommended) - pros / cons . B - pros / cons
If OK: <result> . If NG: <instead>
Reply - copy one line:
OK CONFIRM-YYYYMMDD-NN
NG CONFIRM-YYYYMMDD-NN <reason>
```

- No sensitive data in the block (`[MASKED]`); a policy finding names only file and place.
- Continue only after an `OK` with the exact code, typed by the approver (or relayed verbatim by LEAD). One block, one decision.

## 2. Work levels and QA levels

| Work level | When | How |
|---|---|---|
| `QUICK` | Text fixes, renames, about 30 minutes | No card; self-check |
| `DOC` | Documents and spreadsheets | Task folder, versioned files `_vNN`, self-check; the approver sees a preview |
| `CARD` | Code, scripts, protected paths, anything sent outside | Full flow (`/q-flow:card` (cài kiểu thư mục: `/q-flow-card`)) |

| QA level | Used for |
|---|---|
| `NO-QA` | Drafts, previews, internal documents, text fixes, work the approver reviews; the author writes "Self-check: ..." |
| `LIGHT` | One small sub-agent runs the existing check script on the final version |
| `FULL` | Anything sent outside, cleanup scripts, protected paths, RED items: independent REVIEW |

- LEAD chooses the QA level per task and notes it on the board. Internal work gets at most one `LIGHT` round.
- `LIGHT` is one small model or one sub-agent running the existing check; it is never split over several sub-agents.
- All findings of one review go into ONE fix round; LEAD decides each point.
- After two fix rounds on the same problem without success: stop patching, narrow the task, mark the problem `HARD`.
- An important check (secret scan, release conditions, refusal list, guard) needs a red proof: show once that it FAILS
  on a deliberately wrong input, then that it passes.
- Test or sample data made by the team must be recognisable (prefix `TEST-` or the word "Sample").

## 3. Approval levels

| Level | Work | Decided by |
|---|---|---|
| GREEN auto | Reading; writing, code and tests in one's own zone; QA reports; handoffs; fixes after a failed QA (at most 2 rounds) | The session, reports afterwards |
| YELLOW lead | Order, assignment, splitting or merging tasks, changing a write set, scope adjustments inside the request, QA level, sub-agent model | LEAD, noted on the board |
| RED approver | Policy findings; deleting or moving files that are not one's own drafts; permissions and configuration; sending anything outside; source conflicts or reversing an earlier decision; going beyond scope; extra cost | The approver, through a confirm block |

In doubt between YELLOW and RED choose RED. Lists sent to the approver are numbered `#1`, `#2` with the code beside; the
approver answers in one line, for example `#1 OK . #3 B`. Questions list options with pros and cons, the recommended
option first and marked "(recommended)".

## 4. Handoff and reports

**Fixed first line** of every instruction and report: `[<TASK or card> . PART-NN] <sender> -> <receiver>`.

**A brief opens with 5 lines:** 1 task or card and part · 2 write zone · 3 inputs and version (file `_vNN`, digest) ·
4 done condition, checkable, "n of total m" · 5 label: `CLEAR` (clear, do it) · `DESIGN` (design first) · `RESEARCH`
(look outside) · `HARD` (two options the spec has not settled).

**Receiver:** the first line repeats "received: writing to ..., reading ... version ..." before the first command. Read
the brief and every file it names; if something is missing ask one question, never guess.

**Document work:** the sender writes `HANDOFF-<TASK>-to-<role>.md` in its own zone (next goal, done and how it was
checked, not done, files, facts with sources, marked assumptions, open points, the receiver's write set) and calls the
receiver in one line. **Card work:** use tickets (`/q-flow:card`, `references/team-card.md`).

**Reports** (details in a file; the fixed first line does not count as a line):
- `[DONE <TASK>] <result> . <path> . Self-check: <what> . Cleanup: <what was moved to trash>`: at most 2 lines; check
  states and `CHOICE-n` go into the result file or receipt.
- A question with options: at most 4 lines: the question, option A with pros / cons, option B with pros / cons; the
  recommended option first and marked "(recommended)".
- A session answering the approver: one short table, one row per item `#n`, at most 1-2 lines after it, nothing
  already reported repeated. A one-sentence answer needs no table.
- LEAD, on a turn started by another session's message when the approver has nothing to do or decide: updates the
  board and writes nothing to the approver; the report table comes only when the approver asks or must act.
- A LEAD report ends with the NEXT block: the line `**NEXT**` and then one bullet per waiting item, one session per
  bullet (`- Waiting: <session> - <work>`).
- A `[DONE]` / `[BLOCKED]` left only in the reply text reaches nobody: send it with the message tool (hook
  `flow_donewatch.py`, `setup/install.py --donewatch`, reminds once).
- `[BLOCKED <TASK>] <reason / CONFIRM-...>`
- BUILD on code or scripts lists the choices it made alone: `CHOICE-1`, `CHOICE-2` ...
- No message only to say "started", report progress or confirm receipt; do not answer a message only to say thanks.

**Queue:** each BUILD, BUILD_M, BUILD_S session (and research when it holds more than one task) keeps its own
`QUEUE_<ROLE>.md` in `paths.roles_docs`. One task `doing` at a time; before switching, write a 3-line checkpoint (done,
stopped at, next step); when resuming, re-read the brief.

**Part folders:** `out/_m/<TASK|card>-<part>/`, `out/_s/<TASK|card>-<part>/`. BUILD merges by COPYING into `out/`, then tells
the part's writer to clean up the part folder.
