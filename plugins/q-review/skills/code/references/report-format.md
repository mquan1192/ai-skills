# Report format

Contents: [Verdict](#verdict) · [Template](#template) · [Tables](#tables) · [Not reviewed](#not-reviewed-with-reason) · [Self-check](#self-check)

One Markdown file in the user's output folder, `CodeReview_<card or change>_<YYYYMMDD>.md` or the name the user gives, in the language of the request. Quotes stay in the source language. The verdict, severity and `Met` values stay in English, so that `q review code-check-report` can match them.

## Verdict

First line of the report and of the reply:

```text
Verdict: PASS | PASS WITH COMMENTS | FAIL | NOT JUDGED
```

Take the first that applies:

1. **FAIL**: a Critical or Major finding, or a requirement `Not met` or `Partly`.
2. **NOT JUDGED**: an acceptance item is `Not checked`, or a changed source file was not read.
3. **PASS WITH COMMENTS**: only Minor findings. Minor never blocks.
4. **PASS**: none of the above.

- Count only findings this change introduced. "Pre-existing", suggestions and the sensitive surface do not count.
- With PASS and PASS WITH COMMENTS always add: "General bugs and security were not reviewed (/code-review, /security-review)." After a security pass: "General bugs were not reviewed (/code-review); security: only the questions of the fallback pass."
- No requirement source: add "for the rules only, the requirements were not reviewed".

Severity follows the effect: Critical = wrong or unsafe behaviour, data loss, or a broken build; Major = a likely fault, or something a later reader or tester will get wrong; Minor = no change in behaviour, even when the rule says MUST. A severity the project states for a rule wins. Axis L takes the level of the pack: `critical`, `high`, `medium` print as Critical, Major, Minor.

## Template

```markdown
# Code review: <card or change>

Verdict: <value>. <One sentence: why.>

- Change set: <first line of q review change-set> · split: <how, or "no">
- Sources: axis R <files>; axis S <card, section>; axis L <languages, or "not run" and why>
- Purpose of the change: <one sentence>
- Date: <YYYY-MM-DD>

## 1. Requirements (axis S)
| Item | Verdict | Evidence | Note |
|---|---|---|---|
| AC-1 retry on timeout | Met | src/send.py:41; tests/test_send.py:18 | |
| AC-2 alert after 3 failures | Not met | src/send.py:52; searched alert, notify in src/: 0 hits | |

Out of scope: <each changed file or behaviour no requirement asks for, or "none">
Questions: <behaviour the ticket is silent on; a requirement with two readings>

## 2. Findings (axes R and L)
| ID | Severity | Rule | Location | Quote | Fix |
|---|---|---|---|---|---|
| CR-01 | Major | CONTRIBUTING.md § Errors | src/send.py:44 | `except (A \| B):` | <the concrete change> |
| CR-02 | Major | GO-CONC-02 | store.go:31 | `s.mu.Lock()` | <failure: input or sequence, and result>; <fix> |

## 3. Suggestions (beta rules)
| ID | Rule | Location | Quote | Suggestion |
|---|---|---|---|---|

## 4. Pre-existing
<at most 5 lines: file:line, the fault; no severity>

## 5. Dropped at merge
<one line each: location, the reviewer's claim, the check that refuted it>

## 6. Not reviewed, with reason
<see below>

## 7. Counts
<the table that --summary prints>
```

A report without findings still holds: the verdict line with its reason, the axis S table with evidence (or, under section 6, "axis S: not reviewed, no requirement source"), "No findings." in section 2, and section 6. Anything less is refused as empty.

Leave out sections 3, 4 and 5 when they are empty. In a re-review, the table `No. / Earlier finding / Status / Evidence` comes before section 1.

## Tables

- **Pipe character**: inside a cell write `|` as `\|`; everything else in the quote stays exactly as in the file.
- **Axis S**: one row for every requirement or acceptance item: `Met`, `Partly`, `Not met`, `Not checked`. Evidence for `Met` is the code line or the assertion as `file:line`. Evidence for `Not met` is the line where the behaviour should be plus the search and its result; with no such line, `searched <words>: <result>` alone.
- **Findings**: ID `CR-01`, `CR-02` …, unique, worst first. Rule = file and section, the rule code of axis L, or the ASVS code of a security pass (`ASVS v5.0.0-1.2.4`). Location = `file:line` from the root of the changed tree. The quote is the text at that line. An axis L row starts its fix cell with the failure.
- **Suggestions**: `SG-01` …, only for a beta rule of the pack, with its code. No severity, not counted.

## Not reviewed, with reason

One line each: files too large, binary or generated files, project checks not run, axis S without a source, axis L without its commands or lints, the number of rows cut or dropped. Then:

```text
Sensitive surface (a pointer, not a finding):
- <file:line>: <kind>
Security was not reviewed: run /security-review.
```

List each changed file that touches login or permission checks, SQL or shell commands built from input, file paths from input, outgoing requests, deserialisation or XML, cryptography or random tokens, secrets or personal data, uploads, or dependencies. None: say so. Without a git repository that has an `origin` remote, the last line names the fallback pass of `security-pass.md` instead, to run if the user agrees.

## Self-check

`q review code-check-report REPORT.md --root <changed tree> --summary` looks at the shape, the rule codes, the quotes, the places named as evidence, and whether the verdict line follows from the tables. By eye:

- [ ] The verdict also covers what no table shows (a changed file not read); the counts equal the tables.
- [ ] Every finding: six cells, a severity, a rule that exists, `file:line`, the exact quote, a concrete fix.
- [ ] Every requirement has a row; `Met`, `Partly` and `Not met` carry evidence that was opened or searched.
- [ ] No beta rule code in section 2; no credential or personal data anywhere.
- [ ] "Not reviewed, with reason" is there and names the sensitive surface.
