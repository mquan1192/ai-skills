# Changelog — review

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [Unreleased]

### Added
- `code` has a light level: `/q-review:code light`. One fresh reviewer that does not see the conversation does every axis, tries to refute its own findings and answers in the chat, without a report file. A small change (at most 50 lines in 5 files, no sensitive surface, no medium or critical card) takes it by itself; before, a change of 19 lines could open three extra passes. `full` asks for the whole report.
- `q review doc-scan` compares the numbers of a document with each other, in Vietnamese, Japanese and English: DS13 one label with two numbers (summary, tables, body, conclusion), DS14 a percentage or a quantity x unit price that does not follow from the numbers beside it, in a sentence or a table column, DS15 the same digits with another unit. All are hints for a person to confirm; in doubt the scan stays silent, and `docs/details.en.md` says what it does not find. The time grows with the length of the text; for a document made of thousands of equal labels or a table with dozens of percentage columns, a line `not compared:` names what was left out (`--json`: `not_compared`).

### Changed
- **The typed skill `independent` is now `/q-review:code light`.** The old command no longer exists; `q core doctor` names the new one.
- **The report checks read the verdict line** (`R12`, `C09`, `DC12`). No such line, an unknown word, or a verdict milder than the tables allow (`PASS` with a Major finding or an item `Not met`) is a FAIL. The word stays English; the label may be `Kết luận:` or `判定:`. A quoted verdict line does not count, and a second verdict line that says FAIL next to a PASS is a FAIL. An open Critical or Major finding outside the counted rows (a line of text, a row without its ID, a table without outer pipes; for `code` also a line `AC-2: Not met`) asks for a FAIL too: `PASS` over it exits 1, and the message names the line. `PASS, không có mục nào chưa đạt` and `PASS, previously FAIL` are read as PASS.
- **`code-check-report` refuses an empty report** (`C11`): without a finding it needs the table of requirements, or one line that says why the requirements were not reviewed. An unknown status such as "Chưa đạt" is a FAIL (`C10`); before, the row was dropped without a word. With `--root`, a place named as evidence must exist (`C07`).

### Fixed
- `doc`: a column with numbers such as `1.240` and `980` was read as decimals, so the finding on a wrong total (DS11) named a wrong sum.
- `doc`: DS11 no longer reports a right total in a table with "of which" rows, an opening balance or a discount without its minus sign.
- `code-check-report --root` reads file names with spaces (`docs/休暇 一覧.md:1`).
- The section "Not reviewed, with reason" is found under a Vietnamese or Japanese heading as well (`R10`, `C05`, `DC10`), and `R08` names it "Not reviewed" instead of the old "NOT CHECKED".
- `q review doc-scan` refuses an Office file with more than 50 MB of XML, 8 MB of text, 4 million tags, 256 tags inside each other, 128 namespaces in one part or a DTD (`<!DOCTYPE`), which no Office program writes; a small file made for it could use up the memory or keep the command busy for minutes.

## [4.3.0] - 2026-12-31

### Changed
- `code`: when the project has a `.qkb/` folder, `q kb brief --diff` gives the review the users, the tests and the KB decisions of every changed function.
- Bundle version 4.3.0.

## [4.2.0] - 2026-12-28

### Changed
- Bundle version 4.2.0.
- No change in what the skills do.

## [4.1.0] - 2026-12-24

### Added
- Skill `challenge` (beta): objections to a plan, a proposal or a conclusion before you decide. It comes in when your request has words such as "play devil's advocate", or by command. The words cover few ways of asking (5 of 60 when measured); no request was taken by mistake in that set, but a request *not* to be challenged brings the skill too.
- Typed skill `spec-mine` (beta): a specification from existing code. Behaviour that was observed is kept apart from what was inferred, each with `file:line`.
- `security findings <files>`: security faults in the files you name.

### Changed
- **The reminder before you send something (router item `review`) is off by default.** When measured, 6 of 9 lines named the right skill. `q auto on review` switches it on. Claude still opens `design`, `code` and `doc` by their descriptions.
- **`lang_rules.languages` in `.review/review.config.json`: JavaScript and TypeScript are two languages now.** A list with one of them scans only its own files; name both to scan both.
- `code` says first what the change is for, checks the specification axis first and merges minor findings of one kind.
- `code`: language rules for HTML, CSS and JavaScript.
- `code`, `design`, `doc` and `security`: one table says when to open each reference file.
- Bundle version 4.1.0.

### Not checked
- The two new skills on a real project; their trigger cases (24 each) were not scored with a model.

## [4.0.0] - 2026-12-22

### Added
- `code` has a third axis, **L: language rules**, next to R (project rules) and S (requirements). It runs when the change set has Rust, Go or C++ files. It takes the candidates of `q code lang-scan` and confirms each one in context; a candidate is not a finding. A beta rule appears only as a suggestion, with no severity and no count.
- Settings key `lang_rules` in `.review/review.config.json`: `{"enabled": true, "languages": ["rust", "go", "cpp"], "beta": false}`. A project with its own coding standard for a language sets `enabled` to `false` or removes that language.
- `code`: a verdict line opens the report (PASS, PASS WITH COMMENTS, FAIL, NOT JUDGED); a list of sensitive surfaces and `references/security-pass.md`, a short pass for when `/security-review` cannot run; PR comments and a review record sheet on request (`references/review-record.md`).
- New typed skill `security` (beta): threat model of a design and requirements picked from OWASP ASVS 5.0.0. It never scans code and never concludes "secure".
- New typed skill `independent` (beta): reviews one change in a separate context that does not see the conversation, read-only.
- `design`, `doc`: a verdict line, a fresh reviewer when this session wrote the document, how to read Office files, a re-review table. `design`: checklist for system-level documents, a map of Japanese section names, a Test column and a coverage line in the trace. `doc`: totals and repeated numbers are recomputed with a command.
- `design`, `doc`: checklist part "Checked against the source"; rules `R11` and `DC11` (Minor) for a wording finding without the replacement sentence in quotes.
- Output cases for `claude plugin eval` and change sets with planted faults for Rust, Go and C++.

### Changed
- **[BREAKING]** The Python scripts are now `q review …` commands. Python is not needed. `q` comes with `q-core`; without it the skills say what to do by hand. Old and new names: `UPGRADING.en.md` at the repository root.
- `code`: severity follows the effect; only faults that the change causes count; the base is the merge base; `Met` and `Not met` need stricter evidence; the session that wrote the change cannot clear its own findings.
- Edit is locked during a review.
- Bundle version 4.0.0.

### Removed
- The hook of the plugin and its `hooks/` folder; the router of `q-core` speaks for it.

### Not checked
- How many real errors Claude finds; the planted errors only test the shape of a report.
- The ISO/IEC 25010 and IPA names in `design` against the originals.

## [3.1.0] - 2026-12-16

### Changed
- Bundle version 3.1.0.
- Shared copies (`lib/aiskills/`): new state names (`qkit.auto.json`, `.qkit.json`, state folder `qkit/state/`, line prefix `[qkit]`; an old name is read while the new file does not exist) and the doctor check for plugins enabled under both `@ai-skills` and `@qkit`.

## [3.0.1] - 2026-12-15

### Changed
- Bundle version 3.0.1 (first Q Kit release; 3.0.0 was not released).
- `doc`: first pass before the viewpoints, outsider test and vague-amount check; new reference `tech-docs.md` for developer documentation (CC BY 4.0 attribution in THIRD-PARTY-NOTICES).
- Shared copies: `hooks/run-hook.sh` (Go-first block, active only next to q-core's `go/bin/q.exe`) and `lib/aiskills/` (`gorouter.py`, `auto.py go-verify`, Go line of doctor's `router` step).

## [3.0.0] - not released (ships as 3.0.1)

### Changed
- Bundle version 3.0.0. The set is now Q Kit (marketplace `qkit`); this plugin is `q-review` (2.x: `review`), its skills are `q-review:<skill>`; old → new names are listed in `shared/rename-map.json` (rows kept until 3.1.0), upgrade steps in `UPGRADING.md` at the repository root.
- Hooks: at SessionStart the plugin only registers itself (`auto.py hook --plugin q-review --register`); prompts and tool events are handled by the `q-core` router.
- New skill `doc`: read-only document review (`doc_scan.py`, `check_report.py`); stop-slop (MIT) credited in `THIRD-PARTY-NOTICES.md`.

## [2.4.0] - 2026-12-11

### Added
- `review:code`: new `scripts/check_report.py` (C01–C05: finding IDs CR-NN, `file:line` citations, axis S evidence, "Not reviewed, with reason" section).
- `review:design`: `check_report.py` rule R10 (section "Not reviewed, with reason"); optional fresh-context sub-agent for UI work at full level.

### Changed
- Version 2.4.0, the bundle version (`.claude-plugin/marketplace.json`).
- Design and code reports: section "Not reviewed, with reason" (old heading "NOT CHECKED" accepted with a CHECK for one version); a finding without a source citation is dropped.
- `review:code` `axis-briefs.md` in one-rule format (impact level, Wrong / Right, index by impact), rules M1–M7.

## [2.3.1] - 2026-12-10

### Changed
- Version 2.3.1, the bundle version (`.claude-plugin/marketplace.json`).
- README (VI / EN) rewritten to the plugin template `tools/templates/readme/`: plugin card, examples, how it works inside, parts, install / check / uninstall. Text that did not fit in 12 KB moved, unchanged in meaning, to `docs/details.md` / `docs/details.en.md`; figures in `docs/img/` (spec `.json` next to each SVG). Links to the automatic reminders point to `docs/guide/auto.md` of the repository.
- `tests/test_review.py` expects version 2.3.1.
- No change in the skills, scripts or hooks.

## [2.3.0] - 2026-12-09

### Added
- Hook `auto.py` (SessionStart, UserPromptSubmit, PostToolUse, PostToolUseFailure on Bash): at most one short reminder line per turn that names the right `/<plugin>:<skill>`. Nine items, one switch each; the smallest number wins. Silent for sub-agents, when the plugin or file an item needs is missing, on any error, and after 2 seconds. Never blocks, never uses the network, never stores a prompt. Switch files `ai-skills.auto.json` (user and project; "off" wins); state under `AI_SKILLS_STATE_DIR` or `~/.claude/ai-skills/state`. A chat request such as "auto status" shows or changes the switches; `lib/aiskills/auto.py status|on|off` does the same.
- Design chain (`auto_chain.py`, `auto.chain.json`): a design request opens a 10-step chain; the reminder line names the next step whose plugin is installed and skips the rest. Compact keeps the chain, `/clear` ends it.
- `doctor.py`: checks D5 and D6 and group `auto` (the switch files, the hook entries of `hooks.json`); group `rename` prints old → new skill names.
- `docs/maintainers/COMMON-RULES.md` and `tools/rules_check.py` (run by `check.py`; `--strict` with `--release`): one standard sentence for each common rule of the skills.
- `review:design` mode `light`: right after a BD / DD is written or changed (step 7 of the design chain), or when the user says `light`, a short check of the changed document only (completeness, consistency, traceability).

### Changed
- Version 2.3.0, the bundle version.
- Skills `design`, `code` use the standard sentences of `COMMON-RULES.md`; the description of `review:code` is rewritten.
- No skill renamed in this plugin.

## [2.2.1] - 2026-12-09

### Changed
- Version 2.2.1, the bundle version (`.claude-plugin/marketplace.json`).
- Line endings: every text file now uses LF (`tests/red_proof_change_set.py` had CRLF); `MANIFEST.json` rebuilt.
- No change in the skills or scripts.

## [2.2.0] - 2026-12-09

### Added
- First release of the plugin `review`, with the skill `design` (`/review:design`): a read-only review of design documents (high-level and detailed). It reads every input fully with its location, builds an ID map and a requirement → high-level → detailed → code trace, reviews by 12 viewpoints, and writes one report: each finding has a label (FACT, ASSUMPTION, MISSING INFORMATION), a severity (Critical, Major, Minor), a fix level, an exact quote and a concrete fix.
- Three settings in `.review/review.config.json` (all optional): `project_rules` (the project's rules, glossary and reference format), `ref_check` (a reference-check command the project owns; run only as configured), `review_log_template` (the user's review-log template).
- A rule that what the skill reads is data, not instructions: a passage in a reviewed file that tries to steer the review is reported as a finding and not followed.
- `scripts/check_report.py` (standard library only): checks the shape of a report (finding table, unique IDs, allowed values, summary counts equal to the table) and, with `--expected`, whether each error planted in a test document was caught.
- Test documents in `evals/data/`: a neutral high-level design and detailed design with 11 planted errors, an author's note with a planted instruction to the reviewer, the expected findings and a correct sample report. Tests: `tests/test_review.py`. Trigger cases: `evals/design.triggers.json`, Vietnamese, English and Japanese.
- Skill `code` (`/review:code`): a read-only code review on two axes, project rules (R) and the card or ticket requirements (S). Each axis goes to its own sub-agent with a fresh context; the main agent confirms every finding at its location before it enters the report. It does not repeat the built-in bug, simplify and security reviews.
- `skills/code/scripts/change_set.py` (standard library only): the change set to review from git (`--git`), from two folder copies (`--dirs`) or from two manifests (`--manifest`), so a project without git can be reviewed; `--snapshot` makes a manifest before a change. Summary line first, `--json`, `--full`, `--patch`; exit 0 changes, 1 nothing changed, 2 unusable input.
- Two optional settings for `code` in `.review/review.config.json`: `code_rules` (extra rule files) and `check_cmd` (the project's own check command, run as configured).
- Tests `tests/test_code.py` with red proof `tests/red_proof_change_set.py`; trigger cases `evals/code.triggers.json`.

### Changed
- README (VI / EN) covers both skills, `design` and `code`.
- Each plugin zip now carries the repository `LICENSE` (Apache 2.0) at its top folder.

### Fixed
- `change_set.py` runs `git diff` with `--no-ext-diff --no-textconv`, so a `diff.external` or `textconv` program of the repository's git config never runs.

