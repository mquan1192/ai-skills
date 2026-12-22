# Card flow in multi mode

Use only when config `mode` is `multi` (old value `team`). Sessions have no roles (skill `tasks`), but the card scripts
keep their role labels LEAD, DOCS, BUILD, REVIEW, OPS: each command names, with `--as <ROLE>`, the step a session is
taking on this card. LEAD is the session coordinating the card. Commands as in `solo.md`
(`python .workflow/scripts/flow.py ...`), with `--as <ROLE>` instead of SOLO. A card may belong to a task
(`task new ... --card <card>`); its `gate.json` is then the receipt of `task done --check`.

| Step | Who | Command or work |
|---|---|---|
| Create card | LEAD | Copy `_TEMPLATE/`; fill zones, protected paths, Acceptance, Takeover |
| Send | LEAD | `ticket send <card> --as LEAD --to BUILD --phase BUILD --session <name>` |
| Accept and baseline | BUILD | `ticket accept <card> --as BUILD`; `manifest <card> --baseline --as BUILD` |
| Work | BUILD | Inside the zones only; `checkpoint` at stop points |
| Gate | BUILD | `gate <card> --as BUILD` |
| Freeze | BUILD | `ticket done <card> --as BUILD --note ...`; `ticket send <card> --as BUILD --to REVIEW --phase REVIEW --freeze --note ...` |
| Review | REVIEW | Re-hash first; `ticket done <card> --as REVIEW --note "PASS ..."` (or FAIL, FIX-VERIFIED, OUTDATED) |
| Fix (once) | BUILD | Phase FIX, gate, freeze again; REVIEW verifies (phase VERIFY-FIX) |
| Release | LEAD | `intake <card>`; `release <card> --if-safe --as LEAD` |

One open ticket per card (`SENT`, `ACCEPTED`, `ON-HOLD`, `TAKEN-OVER`). Only the receiver may accept, finish, hold or take
over; a ticket file is never overwritten. The release approval line and protected-path lines are typed in the lead session.
`flow.py steplog` records step timing. The scripts report `OUTDATED` when files changed after the freeze.
