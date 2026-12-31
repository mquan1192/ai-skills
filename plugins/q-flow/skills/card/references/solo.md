# Solo mode: tiers, commands, zones, tests, review, release

Contents: [1 Tiers](#1-tiers) · [2 Commands](#2-commands) · [3 Zones](#3-zones) ·
[4 Tests of the gate](#4-tests-of-the-gate) · [5 Independent review](#5-independent-review) · [6 Release](#6-release)

`mode: solo` (default): one session plays every step with `--as SOLO` and may send a ticket to itself. The review still
comes from a different, read-only sub-agent. In `multi` mode `--as SOLO` is refused.

## 1. Tiers

The key `risk_class` of the card. Take the highest tier that matches.

| Tier | When | Do |
|---|---|---|
| none | One small reversible edit; no protected path; no public interface or file format | No card: `q-code:change` or `q-code:debug` |
| `low` | One zone, up to about 200 changed lines, easy to undo | Baseline, gate, freeze, one reviewer (`sonnet`), release |
| `medium` | More zones or lines, or a public interface, shared format, script or hook | `low` plus: one reader run on the new version, reviewer `opus`, dry run shown to the user |
| `critical` | Protected path, migration, deletion, permission, secret handling, a change to the gate | `medium` plus: tested rollback note, approver line with digest, separate reviewers for requirements and rules |

Unsure between two tiers: take the higher one. The work grows: say so and move up; never move down after a failed gate or
review. Over about 1000 changed lines, or two unrelated goals: split into several cards.

## 2. Commands

As `q flow <command>` from the project root; `<card>` is `NNN-slug` or `retro-YYYY-Www`. R = only reads, W = writes: this
column lists both. Options: `--help`; do not guess them.

| Purpose | Command | |
|---|---|---|
| Baseline | `manifest <card> --baseline --as SOLO` (`--keep-copy`: card-flow.md section 1) | W |
| Current manifest and digest | `manifest <card>` | R |
| Files changed outside the zones | `scope-check <card>` (`--ignored`: also those git ignores) | R |
| Checkpoint | `checkpoint <card> --as SOLO --done "..." --doing "..." --next "..." --check "..."` | W |
| Gate | `gate <card> --as SOLO` | W |
| scope-check, gate, send, accept in one | `review start <card> --as SOLO` (after a `FAIL`: phase `VERIFY-FIX`) | W |
| scope-check, verdict, release checks in one | `review done <card>` with the options of `ticket done` | W |
| Freeze, send to review | `ticket send <card> --as SOLO --to REVIEW --phase REVIEW` | W |
| Take the review | `ticket accept <card> --as SOLO` | W |
| Record the verdict | `ticket done <card> --as SOLO --agent "subagent:<model>" --report receipts/review-NN.md --note "PASS ..."` (`FAIL ...`, `OUTDATED ...`: no report needed) | W |
| Verify a fix | `review start`, then done with `FIX-VERIFIED` and a new `--report` | W |
| What release would do | `intake <card>`; `release <card> --if-safe --as SOLO --dry-run` | R |
| Release | `release <card> --if-safe --as SOLO` | W |
| Progress table | `board` (rewrites `PROGRESS.md`) | W |
| Tickets waiting too long | `stale` | R |
| Trash, look | `trash list` | R |
| Trash, move or take back | `trash move <path> --reason "..."`, `trash restore <id>` | W |

`scope-check` skips the files Q Kit itself writes (the task folder, `STATUS.md`, `status.json`, `PROGRESS.md`) and, in a git
project, new files that git ignores (`target/`); one line counts them. An ignored file still shows when it was in the
baseline, is a protected path or is named in `CARD.md`. Look at every OUTSIDE line: `review start` and `review done` stop on
them, `release` does not look, and a weakened test outside the zones shows only here.

## 3. Zones

`zones.mode` `in-place` (default): the zone is the live path; release copies nothing. `task-folder`: the zone is
`<paths.tasks>/<YYYY-MM>/<DD_NN-task>/out/<target>`; with `release.apply` true, release copies it to the target and
re-hashes. The card folder is never a zone.

## 4. Tests of the gate

`gate.tests` empty and no `test_*.py` in the zones: find the project's own command (CI file, README, `Cargo.toml`,
`package.json`, `go.mod`, `Makefile`), run it once, show the user its result line and write it to `gate.tests` before the
baseline. No tests at all: say so; never add an empty test to turn the gate green.

```json
"gate": {"hosts": ["python"], "tests": [
  {"name": "unit", "run": "cargo test --workspace", "cwd": ".", "timeout_s": 600}
]}
```

A command runs through the platform shell (`cmd.exe` on Windows, `/bin/sh` elsewhere) in `<root>/<cwd>`; exit code 0 is
PASS. The gate also runs every `test_*.py` in the zones with the Python 3 on PATH (`-I -B <file>`), so the file must start
its own tests (`if __name__ == "__main__": unittest.main()`). `-I` leaves the folder of the file off the import path: a test
that imports the file next to it first runs `sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))`.
No Python 3 on the machine: such a file FAILs the gate; run those tests through `gate.tests` or on another machine. Old `*.Tests.ps1` files need PowerShell 7 (`pwsh`).

## 5. Independent review

- Give the reviewer: card path, digest, changed files, and the old copy or diff. Give no reasoning, and never
  write "do not flag" or "this is only minor".
- The reviewer reads only, starts no sub-agent, and returns: one row per acceptance item (Met / Not met / Cannot verify,
  with `file:line`); findings Critical / Important / Minor with `file:line`; `Not judged` with the reason; last line PASS
  or FAIL. It cannot hash files.
- A brief that names a skill for other work of the card (`Use the skill q-code:rust to ...`) asks for the line `Skills
  opened: <names, or none>` before the last line; `q flow skills <brief>` checks the names. The reviewer above has no Skill
  tool: name none.
- For a pass the command refuses a report with another verdict, an item `Not met`, `Partly` or `FAIL`, an open Critical
  or Major finding, or no `file:line`. A `WARN` names an unclear line: open it. It skips prose: read that. Never edit the
  report: record `FAIL`, or review again.
- Save the answer unchanged as `receipts/review-NN.md` for `--report`. No file: no PASS. The session writes this file: a
  record to open, not machine proof.
- Resolve every `Cannot verify` before closing: no command stops on it.
- `/q-review:code <card>` gives the same table: separate reviewers for medium and critical cards, `/q-review:code light` for
  a low one.

`--report` is required for `PASS` and `FIX-VERIFIED`; the ticket keeps its hash. It refuses a file inside the zones and a
report already used for another ticket; a relative path is looked up in the card folder first. With a `subagent:` agent the
ticket also names the run that the sub-agent log of Q Kit shows; no such line: it says there is no machine proof.
The same line names the skills it opened; `q flow skills --runs` counts them over the last runs.

A waiver needs the approver's typed line `-> waives review`; the gate is still required, and no changed path may be shared
or protected. In `task-folder` mode no real target of the card may exist yet. A recorded review is never waived.

`solo` to `multi`: close every open ticket sent to `SOLO` first, or release refuses. `mode` is a release rule: gate again.

## 6. Release

`release --if-safe` checks: manifest not empty; gate receipt PASS at the current digest, same `gate.tests` and release
rules; review verdict at the current digest, its report still there and unchanged (not asked of a card from 3.1.0); no open ticket; targets unchanged since
the baseline; protected paths covered by the approver's line. Any failure prints a refusal and writes nothing. No option
skips a check, and an empty manifest cannot be waived.

`gate.tests` and the release rules (mode, approver, zones, protected paths) are stored at the baseline in
`baseline.policy.json`. Changed since then, or a card from 3.1.0 without that file: release asks for a line
`-> approves .workflow/workflow.config.json` from the approver named at the baseline, and still prints what differs.
A baseline taken over edited files (git only) prints a warning and is listed again by `intake` and `release`.
The baseline is written once: taken too late, restore the old state and start a new card.
