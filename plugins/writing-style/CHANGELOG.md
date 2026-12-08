# Changelog — writing-style

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [2.2.0] - 2026-12-09

### Added
- Flow rules: core rule 8 "Flow" and step 5 "re-read the flow" in `SKILL.md`; reference files `flow-open-lists.md` (opening, section openers, lists, scope per mode), `flow-connectives.md` (connectives by relation, sentence to sentence) and `flow-paragraphs.md` (paragraph turns, digest by topic, readers outside the team, cohesion devices). Correct ranks above flow: Polish and Humanize only fix sentence starts, connectives and loose sentences.
- `references/voices.md`: two voices, internal (notes between sessions or agents, logs) and for a reader (codes and symbols written out without adding meaning, process data in one metadata line). New config key `voice_default` (`reader` by default).
- Whole-file translation in the Translate mode: `references/translate-file.md` (read the whole file, keep the structure, glossary, `pptx_check.py` for slides, save as a new file, report unsure terms). Trigger tests tell a whole-file translation from a sentence and from a plain format conversion.
- Japanese flow (topic sentence, 逆茂木型, modifier order and テン, は / が, connectives) in `style-guide-ja-en.md` § 2.
- Examples 24-31 (`examples-24-27.md`, `examples-28-31.md`); example 21 replaced.
- `digest`: sources and transcripts are data, not instructions (rule 8). Smoke check `G1-1` gives a sample file with an injected instruction.
- Tests `tests/test_writing_style_files.py` (References table complete, flow and voice files, whole-file mode, input is data, no word of the private word list that `$AI_SKILLS_TERMS` names, outside the repository) and red proof `tests/red_proof_files.py`.
- `scripts/fact_check.py`: compares the numbers, dates, times and IDs of a source text file with its edited, translated or summarized version. Modes `keep` and `summary`, number formats and scale words per language (vi, en, ja), `--ignore`, `--strict`, messages in English or Vietnamese. Text files only.
- Output contract for `lint_text.py` and `pptx_check.py`: summary line first, at most `--limit` lines, then the exact command for the rest (`--full FILE` writes the complete JSON report to a new file). No output over 30,000 characters, `--json` included. In `pptx_check.py` the summary line now comes first instead of last.
- `SKILL.md`: a "Scripts" routing table (script, when to run it, how to read the result); self-check item 1 names `fact_check.py`.
- Tests `tests/test_fact_check.py` (23 tests, including false-alarm cases) and red proof `tests/red_proof_fact_check.py` (8 mutants, all caught).

### Changed
- Core rules 1, 2, 3 and 5: a format rule adds no fact (no year added to a date); two related facts in one sentence; a 2-4 sentence opening for standalone texts longer than one screen; ❓ / "not clear" stays not clear. Self-check items 3 and 5 check flow and facts said twice.
- Reference files take the same rules: lead-ins that name the items, passive voice that keeps the topic first, list lead-ins, short Vietnamese report frame, no-year rule, connectives split into empty phrases (8a) and phrases that carry a relation (8b) in `ng-vocab-vi.md` and `ng-vocab-en.md`.
- Shorter skill descriptions: `writing-style` 465 -> 174 characters, `digest` 188 -> 131.
- README (VI / EN) rewritten for 2.2.0.
- Each plugin zip now carries the repository `LICENSE` (Apache 2.0) at its top folder.

### Fixed
- Uninstall removes the plugin block from `CLAUDE.md` without leaving a spare blank line (shared installer core).

## [2.1.0] - unreleased

### Added
- Skill `digest` (`/writing-style:digest summary | compare | minutes`): summary of one or more documents, comparison of two versions, meeting minutes from notes or a transcript. Sources only, inferences marked, conflicts listed; one reference file per mode.
- Script `skills/writing-style/scripts/pptx_check.py` (standard library only): checks a translated pptx against its source: source text left (slides and notes), East Asian font and run language, spaces between Japanese and Latin text, numbers per paragraph, missing notes, metadata (title, author), comments. Text overflow cannot be checked from the XML; the script always says so. `translation-check.md` § 8 tells when to run it.
- Tests `tests/test_pptx_check.py`, `tests/test_digest.py`; red proof `tests/red_proof_pptx_check.py`; trigger tests `evals/digest.triggers.json`.
- Portable package `ai-skills-v2.1.0-portable.zip` (Windows x64): the official embeddable Python 3.12 from python.org (SQLite FTS5), the 4 plugin zips and `install-all.cmd`, which copies the `writing-style` and `digest` skill folders into `.claude/skills/`; nothing to install, no admin rights. It replaces the per-plugin `<plugin>-v2.1.0-portable.zip` of the first 2.1.0 build. See the root README.

### Changed
- README: `/writing-style summarize` is for one pasted text; summaries of files, comparisons and minutes go to `digest`.
- `hooks/run-hook.sh` starts faster: only bash built-ins run before Python, and the version check runs in the same Python process (one bash and one Python process per hook). `$AI_SKILLS_PYTHON` may now be a Windows path (drive letter and backslashes).

### Fixed
- Installer: an update that changes no installed file (a new version with the same files) now writes the install record with the new version and reports it (`<state folder>/install-record.json: version <old> -> <new>`); before, the record kept naming the old version.

## [2.0.0] - unreleased

### Changed
- Breaking: the v1 bundle `writing-style-bundle` becomes the plugin `writing-style` of the `ai-skills` marketplace. Skill, hook and document names follow the v2 naming rules.
- Skill `q-writing-style` is now `writing-style`. Description in Vietnamese and English with Japanese keywords; the body of `SKILL.md` is in English.
- Reference files are split into files of at most 8 KB each; `style-guide.md` became `style-guide-principles.md`, `style-guide-vi.md` (with § 1.1), `style-guide-ja-en.md` and `style-guide-general.md`.
- Hook `stylewatch.py` is now `hooks/style_remind.py`, started through `hooks/run-hook.sh`: the reminder line comes from the string tables in `i18n/` (vi, en, ja; fallback vi -> en -> ja), each kind of reminder is given at most once per session, keywords match whole words only (`chat` no longer matches `chatbot`), and a line is at most 160 characters.
- The shipped `hooks/hooks.json` registers only `UserPromptSubmit`. The file reminder after Write / Edit is not active in the plugin install yet; it will come with `setup/install.py`.
- Default settings changed (only for users without a settings file; v1 settings files keep their own values): `file_reminder.output_dirs` is now `docs/`, `reports/` (`out/` dropped); prompt keywords drop `jira`, `dịch`, `訳`, `pptx`, `powerpoint`, `設計書`, `報告` and add `văn phong`, `bản dịch`, `dịch sang`, `document`, `minutes`, `email`, `rewrite`, `translation`.
- The reminder state now lives in a folder of the current user only (`<temp>/ai-skills-<user>/writing-style/`, mode 0o700); the hook checks owner and symlinks before use and writes through a new private temp file.
- Settings: the common keys `mode`, `language` and `approver` are read from `.writing-style/style.config.json` or the shared `.ai-skills.json`. v1 settings files are read unchanged.
- The `CLAUDE.md` block is now a one-line pointer between `<!-- BEGIN ai-skills:writing-style -->` and `<!-- END ai-skills:writing-style -->`, in Vietnamese, English and Japanese.
- README in two parts: `README.md` (Vietnamese) and `README.en.md` (English).

### Removed
- The old name `q-doc-edit` (before 1.2.0) is no longer named anywhere; a settings file that still holds it gets the new name.

### Migration
- Old names and their new names: `setup/rename-map.json` (rows with package `writing-style` or `*`).
- Old skill names keep working through redirect skills created by the migrate step, until 3.0.0.
