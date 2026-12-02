# Changelog — design

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [2.1.0] - unreleased

### Changed
- The installer also tries `$AI_SKILLS_PYTHON` (an absolute path to an existing file) after the command the project already uses, before `python`, `python3` and `py -3`.

### Added
- Portable package `ai-skills-v2.1.0-portable.zip` (Windows x64): the official embeddable Python 3.12 from python.org (SQLite FTS5), the 4 plugin zips and `install-all.cmd` (all plugins or some, dry run first); nothing to install, no admin rights. It replaces the per-plugin `<plugin>-v2.1.0-portable.zip` of the first 2.1.0 build. See the root README.

### Fixed
- Installer: an update that changes no installed file (a new version with the same files) now writes the install record with the new version and reports it (`<state folder>/install-record.json: version <old> -> <new>`); before, the record kept naming the old version.

## [2.0.0] - unreleased

### Changed
- Breaking: the v1 bundle `webdesign-skill-bundle` becomes the plugin `design` of the `ai-skills` marketplace. The skill `q-webdesign` is now the skill `web` of that plugin: `/design:web` after a plugin install, `/design-web` after a folder install (`setup/install.py` writes the folder name into the `name` line of the installed `SKILL.md`). Skill, hook and document names follow the v2 naming rules.
- The plugin is a group of design skills, each called on its own (`/design:<skill>`) and loading only its own files; this release has `web` and `report`.
- The CSS class prefix `q-fx-*` and the custom properties `--q-*` in `tokens/`, `examples/` and `references/` stay unchanged: they are names in your own code, not the skill name.
- `SKILL.md`: English body of 6.1 KB (was 7.8 KB); frontmatter description in Vietnamese, English and Japanese keywords (442 characters); the mode table lists what to read first and what to read next.
- Script commands now work from the project root: `python "<skill dir>/scripts/ui_lint.py" PATH` (and `contrast_gate.py`), where `<skill dir>` is the "Base directory" Claude Code shows when the skill loads, instead of paths relative to the skill folder; no install-time rewriting of the Python command.
- Reference files over 8 KB were split: `effects-catalog.md` into `effects-catalog.md`, `effects-components.md`, `effects-landing.md`; `screens-devices.md` into `screens-devices.md`, `screens-landing.md`. `references/worked-examples/sample-app.md` is now `references/worked-sample-app.md` (references stay one level deep).
- `references/source-findings.md` is a short provenance note; references to the unpublished study material (file paths, packages, route ids) were removed from the references and patterns.
- Landing example and reference: section ids and labels use neutral wording (`reviews`, `user quotes`, `partner logos`); no behaviour change.
- README in two languages (`README.md` Vietnamese, `README.en.md` English), each with a quick part and a details part. Limits moved to `docs/limitations.md`; idea sources to `THIRD-PARTY-NOTICES.md` in the plugin folder.

### Added
- Skill `report` (`/design:report`; folder install `/design-report`): design and check of printed reports. Report types (one-page, status, technical, data), page set-up and print CSS, tables and numbers, static charts, quality gates; two self-contained HTML templates (`report.html`, `one-page.html`); print tokens `tokens/report-tokens.json` that reuse the light palette of `web`. Output formats: HTML and PDF.
- `skills/report/scripts/html_to_pdf.py`: prints a local HTML file to PDF with the Edge, Chrome or Chromium already installed (headless, throw-away profile, no download); exit 3 when no browser is found.
- `skills/report/scripts/report_check.py`: structure check of HTML (rules H01–H12) and PDF (P01–P07: pages, language, title, embedded fonts, tagging, missing glyphs); FAIL / CHECK lines, exit 1 on FAIL.
- `skills/report/scripts/svg_chart.py`: bar, grouped bar, line and stacked-bar charts as static SVG from CSV; numbers only from the file, line number on a bad cell, source note on every chart.
- `tests/test_report.py` (structure, token sync with `web`, every checker rule, chart script, PDF export when a browser is present) and `tests/report_triggers.json` (activation prompts in Vietnamese, English and Japanese for a manual run).
- `tests/test_ui_lint.py`: every rule QL01–QL22 with a minimal failing input, options and exit codes, the shipped examples and tokens as a clean case, `contrast_gate.py` smoke, and a red proof (broken copies of `ui_lint.py` must be caught).
- `setup/install.py` and `tests/test_install.py`: folder install on the shared installer core (dry run, apply, uninstall, rollback, adopt). Installer messages come from the string tables `i18n/vi.json`, `en.json`, `ja.json` and the core tables.

### Removed
- `LIMITATIONS.md`, `TODO.md`, `SECURITY.md` of the v1 bundle (limits are in `docs/limitations.md`; security notes are in the README, section "Safety"), `install.py` of v1 (replaced by `setup/install.py`), the per-bundle `tools/` copies (the repository `tools/` replace them), the `--personal` option (use the plugin install).
- The shared word-list scanner is no longer part of the plugin; the repository `tools/scan_terms.py` does that job.

### Migration
- Old names and their new names: `setup/rename-map.json` (rows with package `design` or `*`).
- Old skill names keep working through redirect skills created by the migrate step, until 3.0.0.
