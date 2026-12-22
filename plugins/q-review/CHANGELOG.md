# Changelog — review

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [4.0.0] - 2026-12-18

### Added
- `q-review:code` has a third axis, **L: language rules**, next to R (project rules) and S (requirements). It runs when the change set has Rust, Go or C++ files and `lang_rules.enabled` is not `false`. It takes the candidates of `q code lang-scan` and confirms each one in context; a candidate is not a finding.
- Settings key `lang_rules` in `.review/review.config.json`: `{"enabled": true, "languages": ["rust", "go", "cpp"], "beta": false}`. A project with its own coding standard for a language sets `enabled` to `false` or removes that language.
- Report: axis L findings share the axis R table and cite a rule code; a beta rule appears only in the new table "Suggestions (beta rules)", with no severity and no count.
- Merge rules M8 to M11 in `skills/code/references/axis-briefs.md`: one concrete failure per finding; an unknown lowers the level and never raises it; a project rule wins over a pack rule; repeats are one row.
- `q-review:code`: a verdict line opens the report (PASS, PASS WITH COMMENTS, FAIL, NOT JUDGED); a list of sensitive surfaces and `references/security-pass.md`, a short pass for when `/security-review` cannot run; PR comments and a review record sheet on request (`references/review-record.md`).
- New typed skill `security` (beta): threat model of a design and requirements picked from OWASP ASVS 5.0.0. It never scans code and never concludes "secure".
- New typed skill `independent` (beta): reviews one change in a separate context that does not see the conversation, read-only.
- `design`, `doc`: a verdict line, a fresh reviewer when this session wrote the document, how to read Office files, a re-review table. `design`: checklist for system-level documents, a map of Japanese section names, a Test column and a coverage line in the trace. `doc`: totals and repeated numbers are recomputed with a command; reads `.xlsx`.
- Three output cases for `claude plugin eval` (`evals/code-ticket-gaps`, `code-language-faults`, `code-clean-change`).
- Eval data `evals/data/lang-rust/`, `lang-go/`, `lang-cpp/`: a change set with five planted faults, one clean file and `expected.json` per language. 12 new trigger cases in `evals/code.triggers.json` (42 in all).

### Changed
- Bundle version 4.0.0.
- `skills/code/SKILL.md`: "two axes" becomes "three axes"; the frontmatter description is unchanged.
- `q-review:code`: severity follows the effect; only faults that the change causes count; the base is the merge base; `Met` and `Not met` need stricter evidence; the session that wrote the change cannot clear its own findings.
- The skills call `q review …` and say what to do by hand when `q` is missing; Edit is locked during a review.
- `design`, `doc`: checklist part "Checked against the source" (three samples of each script-made value, `file:line` / `page:line` for a statement about behaviour, a wording finding carries the replacement sentence in quotes); report format updated.
- `check_report.py`: `R11` (design) and `DC11` (doc), Minor, when a wording finding has no quoted replacement.
- `hooks/hooks.json`: the `SessionStart` command `--register` is gone; the `q-core` router reads the enabled plugins itself.
- Shared copies (`lib/aiskills/`): router reads the enabled plugins itself (no `--register` at session start), reminders 6 and 7 come once per write or edit (K-7), the project's `.writing-style/style.config.json` is read (K-9), 9 new doctor groups.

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

