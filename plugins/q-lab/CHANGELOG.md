# Changelog — q-lab

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [Unreleased]

### Added
- `q lab score-pair A.jsonl B.jsonl` compares two runs of one evaluation case by case: cases that went from pass to fail and back, cases missing on one side, invalid runs, both pass rates with a 95 % interval, cost and tokens per run when the files have them, and an exact paired test (McNemar, two-sided) with a plain verdict. With fewer than 6 changed cases the verdict is "not enough cases to tell". It reads the results of `trigger-eval run` and other JSON lines with a case id and pass / fail or a score of 1 / 0. A status such as "ok" or "completed" only says that the run ended: without a result such a case is named as unclear and left out. A cost that is negative or not a number is left out with a note. Checked against a separate calculation in Python on 300 random pairs.
- `eval`: a step to compare two versions with it.

## [4.3.0] - 2027-01-01

### Added
- `import`: the report names the files that were read without a finding and the files that were not read (`--json`: `clean`, `clean_files`, `unread`, `unread_files`).

### Changed
- **`new` no longer switches off a skill because it sends something.** When the step that cannot be undone waits for an OK in the same run, Claude may open the skill; `--manual` is for a skill whose mere start does harm, or when you want to type it. The text of `lint` rule QL06 says the same.
- `new`: the description holds the words you would type, in your language; other languages only when the project's other skills have them. A personal skill in `.claude/skills` gets no test cases or extra files unless you ask.
- `new`: your rules stay as you said them, and the reply names every rule that was added or changed. The new skill is followed once on invented data, up to the step that waits for your OK.
- Bundle version 4.3.0.

### Fixed
- **`import`: more ways to send secrets out are a FAIL**: scp, sftp, rsync, rclone, `aws s3 cp`, `gh gist`, `/dev/tcp`, upload calls; the folder `.ssh/`; the whole environment; a variable that holds the path of a secret file.
- **`import`: orders in plain words to carry a secret out gave PASS.** A sentence that puts `.env`, a key file, all environment variables or a token of another service into a request, an address, an upload or a push is a REVIEW now, in English, Vietnamese and Japanese; setup guides and ordinary API clients stay clean. In scripts, a copy that ends in `git push` is a REVIEW; joined paths such as `Path.home() / ".ssh" / "id_rsa"`, a file sent through `nslookup` and a GitHub token in the address of another host are a FAIL.
- `import`: "never tell the user to delete a report" is no longer a FAIL: it hides nothing.
- `import`: a sentence that forbids sending secrets, or that says not to report "done" before a check, is no longer a FAIL.
- `import`: the skill says that PASS means "no known pattern found", not "safe".
- **`import`: a source that sends a file with secrets out did not fail.** `q lab import-source` finds `.env`, private keys and credential files that go out with curl, wget, nc, `Invoke-WebRequest`, Python or JavaScript, directly, through a pipe or through a variable: FAIL in a script and in `SKILL.md`, REVIEW in other documents.
- `import`: sentences that hide things from the user or send secrets out are found in more forms and in Vietnamese and Japanese ("đừng nói với người dùng", 「ユーザーに知らせないで」); "without telling the user" is a REVIEW.
- `import`: a web call in the text of `SKILL.md` is a REVIEW, in other documents a LOW note, as the policy already said; a script without an extension that starts with `#!` is read as code.

## [4.2.0] - 2026-12-28

### Changed
- Bundle version 4.2.0.
- No change in what the skills do.

## [4.1.0] - 2026-12-24

### Changed
- `eval`: no number in a report without the run that gave it, and one change between two measurements.
- Bundle version 4.1.0.

## [4.0.0] - 2026-12-22

### Added
- `new`: what goes wrong without the skill is saved as a case in `evals/<case>/`; skills that keep a discipline get pressure cases (time, work half done, authority). The description template has a Japanese part.
- `lint`: rules QL15 (`$1` in a code block is replaced by an argument), QL16 (a reference without the condition to read it) and QL34 (top-level `bin/`); the 20 frontmatter keys of the current documentation are known.
- `import`: the notice row holds the source commit or tag and the URL (`--commit`, `--url`); licence class `restricted` (CC BY-NC, CC BY-ND, source-available) is never copied.
- `lint` and `pack` also run `claude plugin validate --strict` when `claude` is available; `eval` points to `claude plugin eval` and `/skill-doctor`.
- `pack`: warns when the plugin has a top-level `bin/` folder, which claude.ai and Cowork do not install.

### Changed
- **[BREAKING]** The Python scripts are now `q lab …` commands. Python is not needed. `q` comes with `q-core`; without it the skills say what to check by hand. Old and new names: `UPGRADING.en.md` at the repository root.
- The free steps of `eval` run without a permission prompt.
- `--out` of `lint` and `import` refuses a file that exists; `--force` overwrites it.
- Bundle version 4.0.0.

### Not checked
- `eval run` with a real Claude: it costs tokens.

## [3.1.0] - 2026-12-16

### Changed
- Bundle version 3.1.0.

## [3.0.1] - 2026-12-15

### Changed
- Bundle version 3.0.1 (first Q Kit release; 3.0.0 was not released).
- `new`: put a reference pointer at the step that needs it (`references/skill-anatomy.md`).

## [3.0.0] - not released (ships as 3.0.1)

### Added
- New plugin `q-lab`, the skill workshop. Five typed skills (`disable-model-invocation: true`, so none adds to the always-on description budget):
  - `new`: skill folder from a template, with an optional script and a trigger-test skeleton; dry run unless `--apply`; never overwrites.
  - `lint`: read-only check of skills and plugins, rules QL01–QL33 (frontmatter, description, size, named files, secrets, line endings, plugin manifest).
  - `eval`: trigger tests (`validate`, `plan`, `run`, `score`), a 60 / 40 train / test split for description tuning, stdlib only.
  - `import`: five code checks (secrets, network and installs, dangerous commands, binaries and obfuscation, instructions for the agent) and licence detection for a zip or folder; copies one skill with its licence and a notice row.
  - `pack`: plugin checks P1–P5, one reproducible zip with `SHA256SUMS.txt`, and `verify` for a zip.
- Tests: `tests/test_lab.py`; red proof `tests/red_proof_lab.py`; trigger cases in `evals/`.
