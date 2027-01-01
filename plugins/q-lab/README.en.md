[Tiếng Việt](README.md) · English

# q-lab: the skill workshop, to create, check, test, import and pack a skill or a plugin

Version 4.3.0 · Apache License 2.0 · One of the 13 plugins of Q Kit; the `q` command is in `q-core`, installed with it automatically. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| 🎯 What it does | Takes a skill author through the whole loop: build a skill folder from a template, check it, test whether Claude calls the right skill, check the code and licence of an outside source before using it, then pack a plugin into one zip that can be verified |
| 👍 Good for | You write or change your team's skills and plugins; you want to use a skill downloaded from GitHub and need to know whether it is safe and whether you may copy it |
| 🚫 Not for | You only use skills and do not make them: you do not need this plugin. Judging the quality of a skill's content needs a person; the plugin checks only what a machine can check |
| ⌨️ Runs by itself when | Never. All 5 skills run only when you type the command, so they cost no context when you do not use them |
| 💾 Writes where | `new` writes the skill folder with `--apply`; `import copy` writes the target folder and a `NOTICES-<tag>.md` file with `--apply`; `pack` writes the zip and `SHA256SUMS.txt` with `--apply`; `lint`, `eval validate`, `eval plan`, `score-pair` and `import scan` write nothing (except the report file you name with `--out`) |
| 🔧 Needs | Claude Code and the `q` command of the q-core plugin (Windows x64, Linux x64); without `q` the skill names the checks to do by hand and says which ones did not run. `eval run` needs the `claude` command, signed in |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/q-lab:new invoice-check` | A dry run of building the skill folder from the template; nothing written | `new_skill: DRY RUN (nothing written), 1 file(s)` then the file list |
| `/q-lab:lint plugins/q-lang` | A read-only check of the skills and the plugin | `skill_lint: OK (0 error(s), 12 warning(s) in 12 skill(s); descriptions the model may call: 0 characters)` |
| `/q-lab:eval plan plugins/q-lab --lang en --skill lint` | Lists the `claude -p` commands and the cost estimate; runs nothing | `plan: 8 case(s) x 3 run(s) = 24 claude run(s); about 600,000 input tokens at 25000 per run (estimate; measure one run first)` |
| `/q-lab:import scan source.zip` | Scans an outside source for 5 kinds of risk and for its licence; extracts nothing, runs nothing | `import_source: REVIEW (source: 18 file(s); HIGH 0, MEDIUM 1, LOW 0; licence: Apache-2.0 = permissive)` |
| `/q-lab:pack build plugins/q-lab` | Checks 5 conditions, then says which zip it would write; writes nothing | `pack_plugin: DRY RUN (nothing written) dist/q-lab-v4.3.0.zip (… file(s), … bytes, SHA-256 …, new)` |

## 🔬 How it works inside

Technology: the `q lab …` commands of one Rust program; no extra packages, no network calls. The skill loop is `new` → `lint` → `eval` → `import` → `pack`; one command per skill, and for `eval` a second one that compares two versions.

1. 🧱 **new** (`q lab new-skill`): checks the name (lower case, digits, hyphens), builds the file list, refuses if the folder or a file exists, writes only with `--apply`. 💡 The skeleton holds placeholder queries on purpose, so `eval validate` does not pass until you write real ones. What goes wrong without the skill is saved as a test case (`evals/<case>/`); a skill that keeps a discipline also gets pressure cases: no time, work half done, a person with authority says to skip it. A personal skill in `.claude/skills` takes less: the skill folder and `lint`; test cases are optional. A step that cannot be undone (send, delete, publish) stands behind an OK in the same run, so Claude can still open the skill by itself.
2. 🩺 **lint** (`q lab skill-lint`): reads SKILL.md (frontmatter, description, size), each file below it (do named files exist, secrets, line endings, Python script syntax) and plugin.json. 💡 Hard part: **one code per rule, from `QL01` to `QL34`**; serious findings first, each with its code and the fix (rule table: [lint-rules.md](skills/lint/references/lint-rules.md)). With the `claude` command it also runs `claude plugin validate`, the platform's own check.
3. 🧪 **eval** (`q lab trigger-eval`, `score-pair`): checks the test files (per language 5 should-trigger and 3 should-not cases), then scores. 💡 Hard parts:
   - **A stable 60 / 40 train / test split**: the group of a case comes from the SHA-256 hash of its id, with no random numbers, so splitting again gives the same result.
   - **Cost estimate before running**: `plan` prints the number of `claude -p` runs and the estimated tokens (25,000 per run); `run` is refused without `--yes`.
   - Each run starts in a **new empty folder**; each case is written as soon as it is done, so `--resume` can continue.
   - **Two versions compared case by case**: `score-pair OLD.jsonl NEW.jsonl` lists the cases that went from pass to fail and back, then runs an exact test on the changed cases (McNemar) to say whether the difference is more than chance.
4. 📥 **import** (`q lab import-source`): reads a zip or folder in place; extracts nothing, runs nothing. 💡 Hard parts:
   - **5 code checks** (secrets, network and installs, dangerous commands, binaries and obfuscation, instructions aimed at the agent) plus **licence detection**; the result is **PASS** / **REVIEW** (a person reads, then decides) / **FAIL** (not used; exit 0 / 3 / 1).
   - The report names the files read without a finding and the files not read; PASS means no known pattern, not "safe".
   - A zip path with `..` or a drive letter counts as unsafe; only the first 1 MiB of each file is read.
   - `copy` refuses on FAIL, on REVIEW without `--reviewed`, or on a copyleft or restricted licence (CC BY-NC, CC BY-ND, source-available: ideas only, no copy); it keeps every byte and adds a notice row with the commit or tag and the address of the source.
5. 📦 **pack** (`q lab pack-plugin`): checks the plugin (P1–P5), then builds the zip. 💡 Hard parts:
   - **Reproducible zip**: files in a fixed order, a fixed time stamp (1980-01-01), fixed file modes; the same content gives the same zip, byte for byte.
   - Writes `SHA256SUMS.txt`; `verify` reads the zip again and checks member names, version, MANIFEST and hashes.
   - Warns when the plugin has a top-level `bin/` folder: claude.ai and Cowork cannot install such a plugin.
6. 🔒 **Dry run first, write after**: `new`, `import copy` and `pack` write only with `--apply`; `new` and `import copy` never overwrite, `pack` only with `--replace`.

## 🧱 Components

| Type | Component | Job | Details |
|---|---|---|---|
| ⌨️ Typed | skill `new` | Create a skill folder from a template | [SKILL.md](skills/new/SKILL.md) · [skill-anatomy.md](skills/new/references/skill-anatomy.md) |
| ⌨️ Typed | skill `lint` | Read-only check of skills and plugins | [SKILL.md](skills/lint/SKILL.md) · [lint-rules.md](skills/lint/references/lint-rules.md) |
| ⌨️ Typed | skill `eval` | Trigger tests, scoring, description tuning | [SKILL.md](skills/eval/SKILL.md) · [trigger-format.md](skills/eval/references/trigger-format.md) |
| ⌨️ Typed | skill `import` | Check the code and licence of an outside source, copy one skill | [SKILL.md](skills/import/SKILL.md) · [import-policy.md](skills/import/references/import-policy.md) |
| ⌨️ Typed | skill `pack` | Pack and verify the zip of a plugin | [SKILL.md](skills/pack/SKILL.md) · [pack-checks.md](skills/pack/references/pack-checks.md) |
| 📜 Command | `q lab new-skill`, `skill-lint`, `trigger-eval`, `score-pair`, `import-source`, `pack-plugin` | One command per skill, two for `eval`; `--json` for programs | `q lab <command> --help` |

## 📦 Install, check, remove

1. `/plugin marketplace add <bundle folder>` (the folder where you unpacked the zip of the Q Kit bundle; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-lab@qkit`
3. Look in `/plugin`: if the plugin is off, turn it on (`claude plugin enable q-lab@qkit`), then open a new session.

### ✅ Checks that were run

- [x] In `rust/`: `cargo test --locked -p qopt` → 103 tests pass (shared by `q-lab`, `q-motion`, `q-research`, `q-video`; Linux, 31/12/2026).
- [x] `claude plugin validate plugins/q-lab --strict` exits 0 (22/12/2026).
- [ ] `eval run` was not tried with a real Claude (it costs tokens and needs your agreement).

### Remove

`/plugin uninstall q-lab@qkit`. The plugin creates no data in the project; files you wrote with `--apply` or `--out` are yours and stay.

## 📏 Context cost

| Layer | Size | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 0 (all 5 skills set `disable-model-invocation: true`) | `q lab skill-lint plugins/q-lab` prints the characters of the descriptions the model may call |
| When you type a command (`SKILL.md` body) | about 2,800 to 4,600 bytes per skill | `wc -c plugins/q-lab/skills/*/SKILL.md` |
| Hook | No hook | |

## 🔒 Safety

- Network: no command calls the network by itself. Only `eval run` starts your `claude` command (it sends the queries to the model); it needs `--yes` and runs only after you saw the cost estimate of `eval plan`.
- Where it writes: only with `--apply` (or `--out`); an existing folder is never overwritten, an existing file only when you ask for it (`--force` for a report, `--replace` for a zip).
- An outside source is data: `import` does not extract, does not run, does not follow the install steps in the source; secret values are never printed.
- A pattern check cannot prove that a source is safe; PASS only means no sign was found.

## ⚠️ Known limits

- `lint` is a floor: it does not judge wording or whether the steps are right.
- `import` scans only the first 1 MiB of each file, does not open nested zip files or Office files; documents about hooks or defences can raise REVIEW and need a person to read them.
- The licence is recognised from characteristic text (MIT, Apache-2.0, BSD, ISC, CC0, CC BY, GPL, MPL, BUSL...); unfamiliar text is reported as "unknown" for a person to read.
- `score-pair` counts cases, not runs: a case that runs several times is still one case. With fewer than 6 changed cases it always answers that there are not enough cases to tell. A case with only a status such as "ok", or with a score other than 1 and 0, is named as unclear and left out. It was not tried on a results file of `claude plugin eval`.
- `eval` only measures whether a skill is called. To compare quality with and without the plugin: `claude plugin eval` of Claude Code (costs model calls).
