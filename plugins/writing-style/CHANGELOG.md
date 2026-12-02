# Changelog — writing-style

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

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
