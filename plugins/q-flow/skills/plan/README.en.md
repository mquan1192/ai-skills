[Tiếng Việt](README.md) · English

# q-flow:plan: the project plan and the weekly issue table

Plugin `q-flow` · version 4.3.0 · runs only when the user types it (`disable-model-invocation: true`)

## 1. What the skill does, when to use it

| You need | Type | You get |
|---|---|---|
| A plan from a specification | `/q-flow:plan make spec.md` | A CSV file: WBS, owners, effort with a low and a high value, dates, predecessors; the reply gives the end date, what drives it, the load of each person and the assumptions to confirm |
| A check of a plan you have | `/q-flow:plan check plan.csv` | A list of faults by task; the file is changed only when you ask |
| The weekly table of issues and risks (課題管理表) | `/q-flow:plan weekly issues.csv` with the meeting notes | This week's table, last week's stays as it was; a summary of new, closed, moved and overdue items |

This plan is for **people** who work over weeks. Several AI sessions that share work: `/q-flow:tasks`. One code change with proof: `/q-flow:card`. A Gantt picture from the same CSV file: `/q-design:chart`.

It comes with the plugin install only (`/plugin install q-flow@qkit`); a folder install does not include it.

## 2. The two checks

The `q` program does the sums, not Claude; both commands only read. Column names in Vietnamese, English and Japanese are recognised.

- `q flow plan-check`: ids used twice, loops, a start before the predecessor ends, wrong totals, no owner or effort, work that does not fit its dates, a person with too much work, holidays, a missed deadline. It also prints the critical path, the slack, the total effort and the end date.
- `q flow raid-check`: rows gone since last week, moved due dates, overdue, not updated for long, open again, closed without a result, no owner or due date.

FAIL is a certain fault, CHECK is a place for a person to look at. The codes: [docs/details.en.md](../../docs/details.en.md#checks-of-a-plan-and-an-issue-table).

## 3. Good to know

- **Holidays come only from a file you give** (`date,name,who`, and `until` for the last of several days), one for each country. Without a file only weekends are known, and the command says that holidays were not checked.
- **The critical path counts people too**: a person does their tasks one after the other. `--links-only` gives the classical result, from the links between tasks alone.
- **Half-time work** has to be stated with `--capacity "Hoa=0.5"`; otherwise a full day is assumed.
- **Start an id with a letter** (`A1.10`): Excel turns 1.10 into 1.1.
- Templates: [plan.csv](assets/plan.csv), [issues.csv](assets/issues.csv).

## 4. What was tried, and the limits

Tried with a real Claude model on one specification with four people and a tight deadline, 4 runs with the skill and 3 without. All 7 plans said correctly that the deadline cannot be met. The differences:

- Of 15 jobs that are often forgotten (waiting for the customer, fixes after review, translating the fixes, UAT support, handover, …) the runs with the skill named 14 to 15, the runs without it 6 to 7. The list is part of the skill text, so some of this is expected.
- Only the plans with the skill gave a low and a high value and the basis of an estimate.
- A person over capacity in some week, not mentioned: 2 of 3 plans without the skill (135 % and 137 %), 1 of 4 with it (108 %).
- One run cost about 0.31 to 0.39 USD with the skill, 0.24 to 0.27 USD without.

Limits:

- **The skill does not make estimates more accurate.** The end dates of the runs lie many weeks apart, with or without it. Correct the numbers from your team's experience.
- The commands cannot know which work is missing; Claude reads for that.
- A status word that is not on the list counts as open and is named; `--closed` adds a word.
- Not supported: `.xlsx` (save as CSV first), WBS levels in separate columns (大項目, 中項目), effort in hours or months, start-to-finish links.
- Not tried on Windows or on the real files of a project.
