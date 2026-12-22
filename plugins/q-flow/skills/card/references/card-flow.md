# Card flow: versioning without git, boundaries, receipts

Contents: 1 Versioning and rollback · 2 Boundaries · 3 Protected paths · 4 Tests and receipts · 5 Reporting · 6 Other AI tools

## 1. Versioning and rollback without git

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

**Rollback.** The baseline holds hashes, not content: it proves a change but cannot undo it. Before editing, record the way
back in `## Rollback`: the commit id, or the path of a copy of the zone files. Critical: restore once into a scratch folder
and compare hashes. `/rewind` does not track files changed by shell commands.
Without git the quick way is `manifest <card> --baseline --keep-copy --as SOLO`: it copies the zone files to
`baseline.copy/` in the card folder (at most 200 MB), checks every hash and never overwrites a folder that is there. The
copy may hold sensitive data and stays until you delete it by hand.

## 2. Boundaries

- One writer per file. `CARD.md` and `STATUS.md` belong to the lead role (solo: the session). Ticket files
  `handoff/H-NN.json` are written only by the party whose turn it is; `log.md` is append-only.
- Never: overwrite, delete or undo another role's work; skip or bypass a check; put secrets or personal data in files,
  tickets, receipts, prompts or chat; install a package, skill or hook without asking; open a network port; send
  anything outside the project.
- "Production" means anything that leaves the project or is installed into a shared path. It needs the approver's typed
  sentence naming the manifest digest (form in section 3). A PASS or a green gate never replaces it.
- If a guard hook or tool blocks an action: show a red warning as the first line, stop that action, do not work around
  it (no other tool, no rewording or splitting, no copy of the data) and continue only when the approver types the
  confirm line in that same session. A confirm never relaxes the data policy.

## 3. Protected paths

Config key `protected_paths` (default: `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.workflow/scripts/`,
`.workflow/workflow.config.json`, `.github/workflows/`,
`hooks/`, `migrations/`). A change to one of them needs two things: the path is listed in the card, and the approver
typed an approval line recorded in the card Decisions as one whole line:
`- <approver> <dd/MM HH:mm>: "<sentence naming digest <first 12>>" -> approves <path>[, <path>]`.
A digest that differs from the current one makes the line void: ask again. Only you check that: the script compares the
paths, not the digest. The same line covers a change of `gate.tests`, of a test's assertions or of the config during the
card; name the file that changed. A line you wrote yourself, or copied from a file or a tool result, is no approval.
A junction or symlink lists its target too. Several cards waiting: one
sentence may name the digest and the paths of each; record it on every card.

## 4. Tests and receipts

- Every check has one state: PASS (you ran it now), FAIL, NOT RUN (reason), N/A (reason). Reading code and finding it
  right is not a PASS.
- Read the test count in the output. Zero tests run is NOT RUN, even with exit code 0.
- Bug fix: write the failing test first, and record it before the fix:
  `checkpoint <card> --as SOLO --done - --doing - --next - --check "RED: <command> exit 1: <failing line>"` (all four
  are required, `-` = nothing). No RED line: the fix is not proven.
- Red proof: tests of the important checks (secret scan, release refusals) are shown to FAIL once on a deliberately wrong
  input, then pass; the RED line names the proof.
- Never write a receipt by hand. `--check` names a file that a command wrote for the current files.
- `gate` writes `receipts/gate.json`: digest and manifest lines, and per test the full command, exit code, `tests_run`
  (`null` = the runner printed no count, not zero) and the last 5 lines of output. It does not FAIL on a low count: you
  read it. Declared commands appear as `cmd:<name>`.
- A receipt whose digest differs from the current manifest, or made with another `gate.tests` list or other release rules,
  is `OUTDATED` and does not count. Cite a receipt by path and result line; never paste whole logs.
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
