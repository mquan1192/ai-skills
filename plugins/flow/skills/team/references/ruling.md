# Recorded choices (decide, record, report)

Contents: 1 When to stop · 2 Recording a choice · 3 Sub-agents by file

## 1. When to stop and ask

Stop and ask the approver (through LEAD) in these 4 cases only:

1. **Cannot be undone**: deleting, overwriting without a backup, sending, publishing.
2. **Security or sensitive data**: secrets, personal or customer data, policy findings.
3. **Effect outside the work area**: files, services or people outside the task's write set or the project.
4. **The plan is broken**: the main assumption of the plan turned out wrong.

Anything else is not a question. In doubt between "a choice" and one of the 4 cases, treat it as the case.

## 2. Recording a choice

- Take the sensible option, keep working, and write one line: `CHOICE-n: <what was chosen> . <why> . <how to undo>`.
- The lines go into the working file of the task (progress file, section 3) as they happen, and are collected in the
  final report under "Choices made alone". LEAD accepts or reverses each one; a reversal costs one fix round.
- A choice that touches one of the 4 cases is not recorded: it is asked first.

## 3. Sub-agents by file

- **Brief in a file**: the sender writes the brief (5-line head, `references/confirm-and-qa.md` section 4) to a file and
  gives the sub-agent only its path.
- **Report out as a file**: the sub-agent writes its report to a named file and returns the path and at most 2 lines.
- **Progress ledger as a file**: the task keeps one file listing parts, state (`todo / doing / done`), `CHOICE-n` lines and
  the next step. It survives a compact or clear: after one, read the ledger first, then continue.
