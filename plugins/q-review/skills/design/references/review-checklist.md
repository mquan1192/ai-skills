# Review checklist (viewpoints)

## Contents

1 completeness · 2 consistency · 3 business logic · 4 input validation · 5 exceptions · 6 interfaces · 7 SQL and transactions · 8 diagrams · 9 traceability · 10 non-functional · 11 requirement quality · 12 document form · checked against the source

Used in step 6 of `SKILL.md`. Go through every viewpoint that applies to the document type. Mark a viewpoint "n/a" in the report only when the document has no such content (for example no database processing). Each check names what to compare; a failed check becomes a finding.

## 1. Completeness

- Every requirement in scope has a section in the high-level design; every function or module that needs detail has a detailed design.
- Every screen item, input item, parameter and output of the high-level design appears in the detailed design with type, length or range, unit and default.
- Every branch has both outcomes written (if / else, OK / NG, found / not found, 0 / 1 / many records).
- Every message or alarm the text mentions has an ID and a text in the message list; every listed message is used somewhere.
- Template sections that are empty are either really not applicable (write "n/a" and why) or missing.
- Open items (`TBD`, "to be confirmed") are listed with an owner; none is left in a section marked final.

## 2. Consistency

- The same item has the same name, ID, type, length, range, unit, default and message ID in every place: text, tables, diagrams, message list, code constants.
- The same rule has the same condition everywhere. A limit written "≤ 20" in one place and "< 20" or "≤ 30" in another is a contradiction (FACT, quote both places).
- Numbering, section references and cross-references point to sections that exist and say what the reference claims.
- State names, status codes and flags have one meaning across documents.
- Version, date and revision history agree with the cover and the content.

## 3. Business logic

- The processing order matches the requirement: what happens first, what blocks what.
- Conditions are exhaustive and do not overlap. Boundary values: equal, minimum, maximum, empty, zero, negative, maximum + 1.
- Calculations: formula, rounding, unit conversion, overflow and precision are written; a worked example is recomputed with a command.
- Concurrency: two users or processes on the same data, re-entry, double click, retry.
- Time: time zone, date boundary, timeouts, ordering of events.

## 4. Input validation

For every input item (screen, file, API parameter, device reply):

- required or optional; type and format (digits, date, e-mail, encoding); length (minimum and maximum; bytes or characters for multi-byte text); range; allowed values;
- cross-item checks (start ≤ end, password matches its confirmation, dependent fields);
- existence and uniqueness checks against data (duplicate key, referenced record exists);
- the order of checks, and whether the user sees the first error or all errors;
- the message ID shown for each failed check, and what happens to the entered data.

A validation that the requirement or the high-level design names but the detailed design does not implement (or the reverse) is at least Major.

## 5. Exceptions and error handling

- Each external call (database, file, network, device, other module) has a failure path: error code, retry count and interval, timeout value, rollback, log entry, message to the user, state after the error.
- No silent failure: an error is either handled or passed up with a defined code.
- Recovery: what the user or operator does next; the system is left consistent (no half-written file, half-moved device or partial update).
- Device control: safe state on error (stop, hold position), limits and interlocks written.

## 6. Interfaces

- Each interface: direction, caller and callee, parameters (name, type, unit, range, required), return value or codes, sync or async, timeout, thread or context.
- Both sides describe the same contract: high-level vs detailed design, detailed design of module A vs module B, detailed design vs code signature.
- Data formats: encoding, byte order, field length, CSV or JSON layout, file naming.
- Every error code of the callee is handled by the caller.

## 7. SQL and transactions (only when the document has database processing)

- Tables and columns exist in the data definition, with the same type and length.
- WHERE and JOIN conditions match the business rule; NULL handling; sort order for lists.
- Insert, update, delete: key, which columns, audit columns (who, when).
- Transaction boundary: what is one unit, the commit point, rollback on each error path, locks, isolation, deadlock and timeout handling.
- Performance notes when the requirement names volumes (index on search columns, paging).

## 8. Diagrams and text

- Every step, branch, actor and message in a diagram appears in the text, and the reverse; numbering matches.
- Names on the diagram equal the names in the text and tables.
- Arrow direction and order match the described sequence; error branches are drawn when the text has them.
- The diagram is readable: labels not cut, a legend for symbols.

## 9. Traceability

- Requirement → high-level design → detailed design → code → test, in both directions (step 5 of `SKILL.md`).
- Code check (a detailed design reviewed with source): the function or class named in the design exists at the referenced place; constants and limits in code equal the values in the design; branches in code that the design does not describe are reported (the code is not changed).

## 10. Non-functional items

For a high-level design, go through the list below and [system-level.md](system-level.md) even when the requirements are silent: a silent item that the function clearly needs is a MISSING INFORMATION finding with one question, not an invented target. For a detailed design: only the items the upstream names.

- Performance targets, capacity, logging (what, level, where), security (authentication, authorisation, masking of personal data), operability (settings, maintenance), portability (operating system, fonts).
- Personal data or credentials in examples: stop and follow the project's data rules; never copy them into the report.

## 11. Requirement quality (requirement and high-level lines)

- One obligation per requirement line; a line that joins two obligations with "and" is split or questioned.
- IDs are stable and never reused for a different meaning.
- Vague words ("fast", "enough", "suitable", "stable") have a number or a definition.
- Each requirement has a check that gives pass or fail.
- Edge states are considered where they apply: empty, loading, error, no permission, concurrent use.

## 12. Document form

- The template the project requires is followed; the cover and the history are filled.
- Terms come from the project's glossary when one is configured; the first use of a domain term is explained; references use the project's format.
- Wording problems that do not change the meaning are Minor, grouped in one finding per section.

## Checked against the source (with every viewpoint)

- **Generated values** (counts, sizes, hashes, IDs, tables or numbers a script or tool wrote): take 3 samples of each kind (all when fewer) and recompute them or find them in the source. List the samples and the result under "Tools run". One mismatch is a FACT finding for the whole kind; then check every value of that kind.
- **Behaviour sentences** (what the program, device or script does: exit code, retry, file written, refusal, limit): each one points to the place that proves it, `file:line` of code or spec, `p.N L.M` of a PDF. A sentence with no such place is a finding: MISSING INFORMATION when the source was not given, FACT when the source says otherwise.
- **Wording findings**: the fix proposal holds the replacement sentence in quotes, ready to paste; never only "reword" or "clarify".
