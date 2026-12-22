# Card flow: versioning without git, boundaries, receipts

Contents: 1 Versioning · 2 Boundaries · 3 Protected paths · 4 Tests and receipts · 5 Reporting · 6 Other AI tools

## 1. Versioning without git

There is no git requirement. In its place:

- **Manifest**: one line `<sha256>  <relative path>` per file the card adds, changes or removes (removed: hash `-`),
  sorted by path. **Manifest digest**: SHA-256 of the manifest text. It stands for a commit id.
- **Freeze**: the builder puts manifest and digest in the ticket sent to review. The reviewer re-hashes before reading
  and before reporting; a mismatch makes the review `OUTDATED` (the ticket is closed with a note, no verdict).
- **Path lists** (protected paths, risk, digest) always come from comparing the old and new manifests by path. A moved
  or renamed file counts as old path removed plus new path added, so a protected file moved out still shows its old name.
- **Release** (the equivalent of a merge): deliverables copied or already in place; the card becomes `RELEASED`.
  Shared or protected paths in multi mode: LEAD sends the digest to the session taking the DOCS step, which installs
  and re-hashes.
- Status names written by the scripts: `ON-HOLD`, `TAKEN-OVER`, `RELEASED`, `CANCELLED`, phase `BUILD`, results
  `FAIL` / `FIX-VERIFIED`, `OUTDATED`. Older names are still read.

## 2. Boundaries

- One writer per file. `CARD.md` and `STATUS.md` belong to the lead role (solo: the session). Ticket files
  `handoff/H-NN.json` are written only by the party whose turn it is; `log.md` is append-only.
- Never: overwrite, delete or undo another role's work; skip or bypass a check; put secrets or personal data in files,
  tickets, receipts, prompts or chat; install a package, skill or hook without asking; open a network port; send
  anything outside the project.
- "Production" means anything that leaves the project or is installed into a shared path. It needs the approver's typed
  sentence naming the manifest digest. A PASS or a green gate never replaces it.
- If a guard hook or tool blocks an action: show a red warning as the first line, stop that action, do not work around
  it (no other tool, no rewording or splitting, no copy of the data) and continue only when the approver types the
  confirm line in that same session. A confirm never relaxes the data policy.

## 3. Protected paths

Config key `protected_paths` (default: `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.workflow/scripts/`,
`.workflow/workflow.config.json`, `.github/workflows/`,
`hooks/`, `migrations/`). A change to one of them needs two things: the path is listed in the card, and the approver
typed an approval line recorded in the card Decisions as one whole line:
`- <approver> <dd/MM HH:mm>: "<typed sentence>" -> approves <path>[, <path>]`.
A junction or symlink lists its target too. Several cards waiting: one approval line may name all their paths.

## 4. Tests and receipts

- `gate`: secret scan plus the card tests on the frozen files writes `receipts/gate.json` with manifest digest, the list
  of tests run, result and time. A receipt whose digest differs from the current manifest is `OUTDATED` and does not count.
- Declared commands appear in the receipt as `cmd:<name>`; the receipt also holds the SHA-256 of the `gate.tests` list,
  so editing the list after the gate invalidates it.
- Cite a receipt by path and result line; never paste whole logs.
- Red proof: tests of the important checks (secret scan, release refusals) are shown to FAIL once on a deliberately
  wrong input, then pass; the receipt names the red proof. A card that fixes a script bug first adds a test that fails
  on the bug.
- Test data that looks like a secret (a fake key, a `password=` line) is built from parts in the test
  (`"pass" + "word="`), never written whole, so the secret scan does not stop the gate on it. A file copied
  unchanged from a third party gets its exception from LEAD; never weaken a test to pass the scan.
- A card that changes a script, a hook or a shared file format lists who reads that file or format (found by search)
  and the receipt shows one run of at least one reader on the new version.

## 5. Reporting

- The builder's report lists the choices it made alone (`CHOICE-1`, `CHOICE-2` ...); the approver or lead accepts or
  refuses each in Decisions.
- Review findings go into ONE fix round; after two rounds on the same problem stop and treat it as a design problem.
- Multi mode: the other sessions of a card report only to LEAD, in one short message (`[DONE]`, `[BLOCKED]` or one
  question).

## 6. Other AI tools

Only the AI service the project has approved is used for the deliverables. The optional `AGENTS.md` installed with
`--agents-md` carries a copy of these rules for tools that read that file; `CLAUDE.md` does not load it.
