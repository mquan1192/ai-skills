# Mode `docs`: steps and finding format

Answer from the documents the user named, every statement traceable to a file and a place in it. Tools: Read, Grep, Glob. No web page, no query.

## Steps

1. **Question and scope.** Restate the question in one line and list the folders or files you will read. Only what the user named; never widen the scope to a whole drive. If the question or the scope is unclear, ask one question and wait.
   A question about a library or a tool: [library-docs.md](library-docs.md) comes before the inventory. Read the version the project resolves from the lock file, not the range in the manifest, and state it in the answer.
2. **Inventory.** List the candidate files, with name, type and, when shown, date or version. Files you cannot read (format, size, access) go to "not read".
3. **Sensitivity stop.** A file that holds personal, medical or customer-identifying data or credentials: stop, report the file and the place only, never the value, and wait for the user. Never copy a credential into a note; write `[MASKED]`.
4. **Read and extract.** Search by term and read the parts that matter. For each finding note the file and the place. Numbers, dates, IDs, names and terms exactly as written.
5. **Conflicts.** Two places disagree: list both with file, place and date or version. Name the newer or the more authoritative one only if the documents say so; otherwise leave it open and ask.
6. **Gaps.** "Not found in the files read" is not "does not exist". List what you looked for and did not find, and what you could not read.

Rules: never edit, move, rename or delete a source file; write a note file only when the user asks, never inside the source folder. Several versions of one document: say which one each finding comes from. General knowledge is an Assumption, "not from the files". A missing number or date: write "not stated", do not guess.

## Output

Write in the user's language. Keep file names, IDs and quoted terms as they are in the source.

1. **Answer**: two or three sentences, only what the findings support. Say how sure you are (high, medium, low) and why.
2. **Scope**: files read, files not read with the reason, files named but not found.
3. **Findings**: a table.
4. **Conflicts**: one block per conflict.
5. **Gaps**: what was searched and not found.
6. **Recommendations**: your advice, labelled, each tied to findings by number.

## Findings table

Labels: **Fact** (a source says it; cited) · **Inference** (derived; name the facts it rests on) · **Assumption** (no source shows it) · **Recommendation** (your advice).

| # | Finding | Label | Source (file: place) |
|---|---|---|---|
| 1 | The retention period is 24 months | Fact | `policy/retention.md`: section 3.2 |
| 2 | The 2025 copy of the policy may be out of date | Inference | from #1 and the file date |
| 3 | The archive team follows the same period | Assumption | no file shows it |

- Place: a section heading, a page number, `Sheet!Cell`, or a line number; whichever lets a reader find it in under a minute.
- One finding per row. A row with the label Fact always has a source; an Inference names the rows it rests on; an Assumption says that no file shows it.
- Quote at most one short sentence per finding, in quotation marks.

## Conflict block

```
Conflict C1: retention period
- A: 24 months (`policy/retention.md`: 3.2, version 2.1)
- B: 36 months (`handbook/ch4.md`: 4.7, undated)
Open: the files do not say which one governs. Ask the owner.
```

## Gaps

List each term or topic searched, where, and the result "not found in the files read". Add the files that could not be read. This section may be empty only when nothing was left out; say so.
