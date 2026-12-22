# Compact instructions (q-flow plugin)

`q setup plugin flow --with-compact` adds ONE of the two parts below to the flow block of `CLAUDE.md` (solo or multi, by
the project's mode; the multi part keeps its old marker `team`). `--no-compact` takes it out again; the rest of `CLAUDE.md` is never touched. Claude Code reads a
section named "Compact instructions" in `CLAUDE.md` when it summarises a session (`/compact` or the automatic compact).
Edit the text here (in the installed plugin copy) before installing.

<!-- solo -->
## Compact instructions

When you summarise this session, keep:
- the card or task being worked on, its current step and the files it may write;
- open work: what is half done, the last check run and its result;
- decisions still waiting for the owner, with their exact wording;
- result files with their version or digest;
- the next step, in one line.
Drop: file contents already saved, long tool output, finished side questions.
<!-- /solo -->

<!-- team -->
## Compact instructions

When you summarise this session, keep:
- the task ID this session holds (`.workflow/tasks/<ID>/`), its part (PART-NN), its write set and its claim token;
- open work: what is half done, the last `task note`, the last check run and its result, who is waited for;
- decisions still waiting for the approver or the coordinating session, with their exact wording and codes;
- result files with their version or digest; the open card ticket and its state;
- the next step, in one line. After the compact run `task list` and read the task's notes first.
Drop: file contents already saved, long tool output, finished side questions, other sessions' messages already handled.
<!-- /team -->
