# Changelog — review

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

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

