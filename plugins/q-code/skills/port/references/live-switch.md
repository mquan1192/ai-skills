# Switching a live system to the port

Read when the code being ported is in use. The port is finished when the old code can be turned off, not when the tests pass. Everything here that touches a running system is done by the user or their team: write the plan, the checks and the commands; do not deploy, route traffic or change a setting there.

Ask at the inventory, in one round: is the source in use; can its work be split (last table); must the old code read what the port writes; who decides the way back. The answers set the order of the modules and the data formats. No answer: write the assumption in the gate table and go on.

## Gates

A gate is closed until its proof exists. Fill the table at the inventory and keep it in the report.

| Gate | Opens when | Proof |
|---|---|---|
| G1 Behaviour is locked | The behaviour tests pass on the unmodified source, twice in a row | The command, its result, the revision of the source |
| G2 The port matches | The same tests and golden inputs pass on the target; every intended difference is agreed | `golden-diff` result; the list of differences with who agreed |
| G3 A way back exists | The way back was tried once in a test environment, with data written by the new code | Date, who, how long it took |
| G4 Small share | The way-back conditions below are written and one person is named | The filled block |
| G5 Everything | Each earlier share ran its full time with no condition met | Numbers of each share |
| G6 Old code off | The agreed time at 100 % passed with no condition met; nothing calls the old code | A search of the callers, the access log |

A test that has to change to pass G1 means the behaviour was not understood: find out, do not adjust it. A fault found in the source: keep the behaviour and write it down; the fix is a separate change. The target cannot reproduce it (memory fault, undefined behaviour) or it is a security hole: an intended difference, for the user to agree (G2).

## Way back

Written before the first real user reaches the port, with numbers:

```text
Go back when: <error rate above X % for Y minutes> | <a wrong amount or lost record, once> | <answer time above Z>
Measured by: <dashboard, query or log search>
Who decides: <one name>, and <name> when they cannot be reached
How: <switch or command>, takes <minutes>
Data written by the port meanwhile: <the old code reads it | converted by ... | lost, accepted by ...>
Not possible any more after: <date or step>
```

"We roll back if there are problems" is not a condition. No answer to the data line: G3 stays closed.

## Shares

The usual steps for traffic that can be split: 5 %, 25 %, 50 %, 100 %. At each: hold long enough to see a full cycle of the work (a day; a month end when the code runs then), compare errors, answer time and a few business counts between old and new, then go on. Split by a stable key (customer, shop), so that one user does not change sides between two requests.

Work that cannot be split:

| Kind | Instead |
|---|---|
| Nightly job, batch | Run both on the same input; the new one writes to its own place and sends nothing; use the old result, compare for several cycles |
| Reads only | Send a copy of the requests to the port and compare the answers; never copy requests that write or pay |
| Writes | One side is the owner of the data at any time; never let both write the same record |
| Command-line tool, library | Release under a second name or version; move the callers one by one |

## Report

The gate table, the way-back block, what each share showed, what still calls the old code.
