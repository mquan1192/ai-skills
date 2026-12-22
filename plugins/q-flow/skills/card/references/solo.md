# Solo mode: roles, commands, zones, review

Contents: 1 The SOLO role · 2 Commands · 3 Zones · 4 Tests of the gate · 5 Independent review · 6 Release

## 1. The SOLO role

`mode: solo` (default). One session plays every step and passes `--as SOLO`. `ticket send <card> ... --to X --as X`
(sending to oneself) is accepted in solo and refused in multi mode. The review still has to be independent: a different,
read-only sub-agent, never the session that wrote the change. In multi mode `--as SOLO` is refused.

## 2. Commands

Run from the project root as `python .workflow/scripts/flow.py <command> ...` (Python 3.8+; on Windows `py -3` where
`python` is missing); replace `<card>` with `NNN-slug` (or `retro-YYYY-Www`). Output is English.

| Purpose | Command (after `flow.py`) |
|---|---|
| Baseline | `manifest <card> --baseline --as SOLO` |
| Current manifest and digest | `manifest <card>` |
| Checkpoint | `checkpoint <card> --as SOLO --done "..." --doing "..." --next "..." --check "..."` |
| Gate | `gate <card> --as SOLO` |
| Freeze and send to review | `ticket send <card> --as SOLO --to REVIEW --phase REVIEW` |
| Take the review | `ticket accept <card> --as SOLO` |
| Record the sub-agent verdict | `ticket done <card> --as SOLO --agent "subagent:<model>" --note "PASS ..."` (or `FAIL ...`) |
| Verify a fix | after the fix and a new gate: `ticket send <card> --as SOLO --to REVIEW --phase VERIFY-FIX`, then accept / done with `FIX-VERIFIED` |
| Preview of what release would do | `intake <card>` |
| Release dry run | `release <card> --if-safe --as SOLO --dry-run` |
| Release | `release <card> --if-safe --as SOLO` |
| Progress table | `board` |
| Tickets waiting too long | `stale` |
| Move files to the trash | `trash move <path> --reason "..."`, `trash list`, `trash restore <id>` |

`ticket done` in solo refuses a verdict without a `subagent:` agent. Other options: `flow.py <command> --help`; do not
guess options. Only `board` and `stale` are pre-approved in `allowed-tools`.

## 3. Zones

Config `zones.mode`:
- `in-place` (default): the zone is the live path in the project (for example `src/app`). Nothing is copied at release.
- `task-folder`: zone `<paths.tasks>/<YYYY-MM>/<DD_NN-task>/out/<target>`; with `release.apply` true, release copies the
  zone to the target and re-hashes.

Work only inside the card zones; the baseline records their state before the first edit.

## 4. Tests of the gate

The gate runs every `test_*.py` file in the zones with the same Python (`-I -B <file>`, from the project root; exit
code 0 is PASS). The file must run its tests when started (`if __name__ == "__main__": unittest.main()`); with `-I`
it adds its own folder to `sys.path` if it imports neighbours. Without any test the gate fails ("no tests"). Other
runners go in `gate.tests` of the config:

```json
"gate": {"hosts": ["python"], "tests": [
  {"name": "unit", "run": "python -m pytest -q", "cwd": ".", "timeout_s": 600}
]}
```

A command runs through the platform shell (`cmd.exe` on Windows, `/bin/sh` elsewhere) in `<root>/<cwd>`; exit code 0
is PASS. Old `*.Tests.ps1` files still run when PowerShell 7 (`pwsh`) is installed; without it they fail the gate.
Changing the list after the gate makes the receipt stale: run the gate again.

## 5. Independent review

1. Freeze: the ticket carries manifest and digest.
2. Run `manifest <card>` yourself and check that the digest equals the ticket's.
3. Start a read-only sub-agent (Read, Grep, Glob) of the chosen model. Prompt: the card path, the digest, the files in
   the zones, the acceptance list; ask for findings by severity and a final `PASS` or `FAIL`. The sub-agent cannot
   hash files with these tools: the re-hash is your step, before and after the review.
4. Run `manifest <card>` again. Same digest: close the ticket with the verdict. Findings go into one fix round; then
   gate, freeze and verify the fix (`FIX-VERIFIED`).
5. Files changed after the freeze (another digest): close with `OUTDATED`, freeze again at the current digest.

A waiver of the review needs the approver's typed line `-> waives review` in Decisions; the gate is still required.
What else it needs depends on `zones.mode`:

- `in-place` (the default): no changed path is shared or protected.
- `task-folder`: the card is a deliverable only: no real target of the card exists yet, and no changed path is shared
  or protected.

Switching `mode` from `solo` to `multi`: close every open ticket sent to `SOLO` first (`ticket done <card> --as SOLO`).
In multi mode nobody can act as `SOLO`, and release refuses while such a ticket is open. Already switched: set `mode`
back to `solo`, close the ticket, set `multi` again. `mode` is a release rule, so run the gate again before the
release.

## 6. Release

`release --if-safe` checks: gate receipt present, PASS, current digest, `gate.tests` unchanged, release rules of the
config unchanged since the gate (`policy_sha256`: mode, approver, solo, zones, gate.hosts, protected and shared paths,
release); review verdict at the current digest (solo: from the sub-agent); no open ticket; real targets unchanged since
the baseline; protected paths covered by the approver's line. Any failure prints a refusal and writes nothing. Run `--dry-run` first, show the user the
result, then release. Push, merge, deploy and production writes are never part of this flow.
