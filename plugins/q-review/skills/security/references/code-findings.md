# Security findings in named code

Read when the user asks for security findings in files or a change they name. It is reading, not testing: the result is a list of findings with proof in the code, never "the code is secure".

## Method

1. **Scope.** The files or the change, plus the callers you need to follow a value. More than about 30 files: propose the ones that take outside input first; for the whole code base name the plugin `claude-security`.
2. **Ways in.** List every place where a value from outside enters the scope (request, message, file, environment, another system) and what is protected behind it.
3. **Follow each value** to where it is used. Put the questions of [security-pass.md](../../code/references/security-pass.md) to each place. Check what stands in between: validation, a binding, a check in the middleware. Open it; do not assume it.
4. **Try to refute each finding** before it goes in: who can reach this line, with which rights, and does something earlier stop it? A sub-agent with a fresh context does this better; give it the location and the claim, not your reasoning.
5. **Same fault elsewhere.** Search the scope for the same pattern and list the other places in the same finding.

## A finding

| Field | Content |
|---|---|
| ID | `SF-01 (High)`, `(Medium)` or `(Low)`: your reading of the path; highest first |
| Title | What an attacker gets, in one line |
| Place | `file:line` and the exact quote, one line |
| Weakness | `CWE-<number>` and its name; not sure of the number: the name only |
| Path | Where the attacker starts, the steps to the line, what they gain |
| Severity | CVSS v3.1 base vector, all eight metrics, and one sentence for each that is not obvious. v4.0 only when the project uses it (it has `AT`, `VC/VI/VA`, `SC/SI/SA` and no `S`) |
| Fix | The concrete change, and a test that would show it works |
| Confidence | `Confirmed in code` (every step of the path was opened) or `Needs a check: <which step, how>` |

**The vector, then the number.** Choose the metrics from the path: who can reach it (`AV`), how hard it is (`AC`), what they need (`PR`, `UI`), whether it reaches another system (`S`), what they gain (`C`, `I`, `A`). A number is written only when a calculator or a script computed it from the vector; otherwise `score not computed`. Never write a number from memory. A level of the project's own wins.

Example:

| Field | Content |
|---|---|
| ID | SF-01 (High) |
| Title | A signed-in customer reads the orders of others |
| Place | `api/orders.py:42`: `order = db.get(Order, order_id)` |
| Weakness | CWE-639, authorization bypass through a user-controlled key |
| Path | Any customer account; change the id in `GET /orders/{id}`; line 42 loads the order and line 44 returns it, no comparison with the caller (searched `owner`, `customer_id` in `api/`: 0 hits) |
| Severity | `CVSS:3.1/AV:N/AC:L/PR:L/UI:N/S:U/C:H/I:N/A:N`, score not computed |
| Fix | Load by id and customer together, answer 404 otherwise; test: customer A asks for an order of B |
| Confidence | Confirmed in code |

## Leave out

What "Do not report" in the skill names; also a missing header, an old version or a style fault with no path to it: one line under "Notes", no severity.

A secret in the code: the place and the kind, never the value. It has to be replaced; removing the line does not take it back.

## Report

`SecurityFindings_<name>_<YYYYMMDD>.md`, or in the chat when there are fewer than four:

1. Header: scope, revision or date, how it was read, "Read only; nothing was run or tested against a system."
2. Findings, one table each as above.
3. Ways in that were followed with no finding, one line each with what stops the attack (`file:line`).
4. Needs a check, and who can do it. A test on a running system: the owner's written permission first.
5. Not read, with the reason.
