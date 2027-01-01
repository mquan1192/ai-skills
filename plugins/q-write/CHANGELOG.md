# Changelog — writing-style

Format: one section per release, newest first; dates in ISO form (YYYY-MM-DD).

## [Unreleased]

### Added
- `present`: mode `talk` writes the words of an oral report without slides, the talk that goes with a handed-out report, an opening or a closing, fitted to the minutes given.
- `present`: mode `questions` lists the hardest questions the audience will ask, with answers from the sources only; a question that the sources do not answer is named as open.
- `report`: type `brief`, a one-page report of at most 350 words and one table.
- `edit`: mode `short` writes a new passage of about 30 to 200 words from notes or data (summary paragraph, opening, conclusion, observation under a table, description).
- `q write length-check FILE|-` counts the words (Vietnamese, English) or characters (Japanese) and estimates the speaking time, with numbers counted the way they are read. Rules N00 to N06: too long, too short, what cannot be said as written, lists, long sentences, more than three numbers in a sentence.
- `q write fact-check` and `translate-check` read `.docx` directly: paragraphs, headings, lists, tables, footnotes. Headers, footers, comments, deleted text and the old place of moved text are left out. A file with more than 50 MB of XML, 8 MB of text, 4 million tags, 256 tags inside each other, 128 namespaces in one part or a DTD (`<!DOCTYPE`) is refused.
- `q write translate-check`: rule T11, paragraphs of a section that are missing in the translation (CHECK for a moderate gap or one lost paragraph, FAIL when the section or most of it is gone; one lost paragraph is looked for in all six directions between Vietnamese, Japanese and English, and a short one beside a long one can go unseen), and rule T12, a table cell that is empty although the source fills it (CHECK).
- `q write mail-lint`: rule M13, a weekday that does not fit its date (Vietnamese, Japanese, English), also in 1月8日(金)〜12日(月); a range such as "Mon-Fri, Jan 4-8" and an ordinal such as "lần thứ hai 3/4" are no error; `--now YYYY-MM-DD` sets the day that dates without a year are read from.
- `q write glossary-check extract` also finds repeated kanji compounds (Japanese) and repeated phrases of 2 to 4 syllables (Vietnamese). It prints the 30 most frequent candidates; `--limit N` changes that, 0 prints all.
- `q write report-lint`: R11 names a heading of more than 10 words (Japanese 25 characters), R12 three or more items inside one sentence when they are marked ((1), 1), a), (i), ① or `;`) or are three figures of one kind side by side; items named only in words need a reader. Both are CHECK lines. New type `brief`: the finding stands before the first heading.
- **`transcribe`**: from a recording (Vietnamese, Japanese, English, also mixed) to a checked transcript, with a speech engine that is already installed on the machine; the sound goes to no service, and the skill installs and downloads nothing. Speakers, places heard again, names confirmed by the user, whole folders that go on after a stop. The router points to it; Claude does not open it by itself.
- `q write transcript-check FILE` reads the output of five engines, SRT, VTT, the TSV of Whisper and `[mm:ss] Name: text`. A text whose time cannot be read is a FAIL and stays at its place in the compact transcript. Rules TC01 to TC11: loops, text over silence, closing phrases that engines invent, sound without text, impossible pace, low confidence, times, letters of another language, speakers, engine errors, broken letters. It lists the numbers, dates and names to hear again, gives each segment its speaker from a diarization file, and writes a compact transcript with `--out`. A checksum in the first line of that file tells a transcript that was corrected by hand: it is replaced only with `--force`, and a recording never.
- `transcribe`: Vietnamese voices get a model that knows only Vietnamese. On 5 minutes of real voices, run on Windows, 6.5 % of the Vietnamese words were wrong instead of 30 %. `q write transcript-check --second FILE --second-for VOICES` takes these voices from the second engine, leaves turns in another language alone, and lists the numbers on which the two engines differ.
- `q write transcript-check` names Vietnamese that an engine wrote in Chinese characters also when Japanese is declared, says which voice speaks which language (`VOICES`), and turns a transcript in capitals only into small letters.
- `q write transcript-check batch RECORDINGS TRANSCRIPTS` lists the recordings that still need work, and names what it left out (other kinds of files, linked folders); `quotes TEXT TRANSCRIPT` finds quotes that are not in the transcript (TQ01) or stand at another time (TQ02). Words and numbers count only whole: 1.5 is not 15, and 1.500 for 1,500 is a hint. It reads quotes over several lines, `>` blocks and the marks of three languages.

### Changed
- **`edit`, `report`, `digest`: new form for texts on a page.** Three or more things of one kind become a lead-in and bullets, also when "one paragraph" is asked for; a clear wish for running text ("viết liền", "no bullets") and a chain of cause and effect stay in sentences; a heading is the gist of its part in about 8 words; a line may open with ➞ (conclusion, inference) or ※ (note, limit). `page-form.md` has examples in three languages. Formal documents, company forms and speech stay as they were.
- The descriptions of `present`, `report` and `edit` name these uses, so Claude opens the skill for them by itself. The plugin now uses all of its 1,800 description characters.

### Fixed
- `q write fact-check --mode summary`: time stamps (`[43:12]`, `(00:12:33)`, SRT and VTT cue lines), utterance numbers and speaker numbers of a transcript no longer count as facts, so a wrong figure that only a stamp holds is reported. A time of day in a sentence is still compared.
- `q write glossary-check apply`: an avoided word inside the right term, or inside another term of the list, is no longer reported (サーバ in サーバー); a separate occurrence still is. A01 is now a CHECK, not silence, when the target has the term only inside a longer term that the source uses too (在庫 beside 在庫管理).
- `q write mail-lint`: a signature of more than three lines no longer hides the closing line.
- `q write pptx-check` no longer reports `NUMBERS` for the same amount in other scale words ("1.240 triệu" and "12億4,000万").
- `digest`: rule 11 names the exception of rule 10 ("one paragraph" sets the length, not the form).
- `q write pptx-check` refuses a deck beyond the same limits as a `.docx` instead of running out of memory or stack.
- A Word, Excel or PowerPoint file given to a command that reads text names the command that shows its text.
- `report`: rule R05 no longer reports `1.200 triệu` as English notation. Up to three digits, a point and exactly three digits are Vietnamese thousands; `1,200.5` and `3.5 %` in a Vietnamese text are still reported.

## [4.3.0] - 2026-12-31

### Changed
- Bundle version 4.3.0.
- No change in what the skills do.

### Fixed
- The sizes of the `SKILL.md` files in the docs.

## [4.2.0] - 2026-12-28

### Changed
- Bundle version 4.2.0.
- No change in what the skills do.

## [4.1.0] - 2026-12-24

### Changed
- Bundle version 4.1.0.
- The reminder to check the wording of a file (router item `writing-file`) no longer comes after an `.html` file, nor does the hook of a folder install by default. A project can list `.html` in `file_reminder.extensions`.
- `edit`, `mail` and `report`: one table says when to open each reference file.
- No other change in what the skills do.

## [4.0.0] - 2026-12-22

### Added
- `edit`: four reference files on writing a piece people read to the end, `craft-general.md`, `craft-vi.md`, `craft-en.md` and `craft-ja.md` (choosing facts, telling a story, endings, rhythm). Rewrite and Voice read them for a post, newsletter piece, notice, proposal opening or customer message; Polish reads only the sentence sections of the file of its language.
- `edit`: mode `proofread` (校正, soát lỗi) corrects errors only and lists every correction. A change list also follows the edit of a file or of another person's text.
- `report`: five types for project documents, `incident`, `qa`, `change`, `handover` and `estimate`, in `references/frames-project.md`. `q write report-lint` has no type of its own for them: run it with `--type report`.
- `translate`: `references/translation-review.md` for the mode `review`: order of the check, error types, three severities (Critical, Major, Minor) and a verdict in the first line.
- Three output cases for Polish in `evals/`.

### Changed
- **[BREAKING]** The Python scripts are now `q write …` commands. Python is not needed. `q` comes with `q-core`; without it the skills say what to check by hand. Old and new names: `UPGRADING.en.md` at the repository root.
- `/q-write:report minutes` is gone: all meeting minutes belong to `/q-write:digest minutes`, also those written from the author's own notes. `references/minutes.md` of `digest` has rules for reading a transcript and one frame in Vietnamese, Japanese and English. `q write report-lint --type minutes` still checks a finished file.
- `translate`, number gate: done means `q write fact-check` exits 0, or each remaining line is explained as an equal value in a form the command does not read (三百, `5tr`, 正午, 令和8/12/20). A correct translation is not changed to satisfy the command. `edit` and `digest` follow the same rule.
- The checkers read more forms, for example `1億2000万`, 令和8年 and `10 giờ 30`. The skills pre-approve the checkers they call, except `q write lint-text`, because `--fix-nfc` rewrites a file.
- Rules checked against their sources: the keigo table of `mail` against 敬語の指針 (2007); the capitals of body names in `report` and the closing line and signatures of formal Vietnamese minutes in `digest` against Decree 30/2020/NĐ-CP.
- `mail`: `check` also returns a corrected message when the user asks to fix the draft; a table gives the register for each relation; a time read in both Japan and Vietnam names its time zone.
- Reminders: the `q-core` router reads `.writing-style/style.config.json` and reminds once per write.
- Bundle version 4.0.0.

### Removed
- The `hooks/` folder with `style_remind.py`; the router of `q-core` gives the reminder.

### Not checked
- The three output cases for Polish were not run.
- The thresholds of `q write mail-lint` are estimates, not measured on real mail.

## [3.1.0] - 2026-12-16

### Added
- `lint_text.py --steps`: four warning-level rules for step-by-step guides, from the developer-documentation checks of `q-review:doc` (`tech-docs.md` § 2): `STEP001` a numbered step with two actions, `STEP002` (vi, en) the condition after the action, `STEP003` link text that does not say where it goes ("click here", "bấm vào đây", "こちら", "see above"), `STEP004` a direction that only works on screen ("on the right", "bên phải", "右側の"). Off without `--steps`, so existing documents get no new finding; warnings change the exit code only with `--strict`. Tests: 5 new in `tests/test_lint_text.py` (22 in all); red proof `tests/red_proof_lint_text.py` (6 mutants).
- `q-write:report`: two new types, `release` (release notes: breaking changes first with `[BREAKING]`, then added, changed, fixed, removed with replacement and version) and `migration` (migration guide: who and from which version, pick your path, backup, steps, check, go back, known problems), in `references/frames.md` § 7–8. `report_lint.py` has no type of its own for them: run it with `--type report`.

### Changed
- Bundle version 3.1.0.

## [3.0.1] - 2026-12-15

### Changed
- Bundle version 3.0.1 (first Q Kit release; 3.0.0 was not released).
- Shared copies: `hooks/run-hook.sh` (Go-first block, active only next to q-core's `go/bin/q.exe`) and `lib/aiskills/` (`gorouter.py`, `auto.py go-verify`, Go line of doctor's `router` step).
- `setup/rename-map.json`: 3.0 skill rows carry `folder` (the real folder-install folder); `setup/migrate.py`: version 1 redirects name the 3.0 skill (plugin route `/q-<plugin>:<skill>`, folder route the real folder).

## [3.0.0] - not released (ships as 3.0.1)

### Changed
- Bundle version 3.0.0. The set is now Q Kit (marketplace `qkit`); this plugin is `q-write` (2.x: `writing-style`), its skills are `q-write:<skill>`; old → new names are listed in `shared/rename-map.json` (rows kept until 3.1.0), upgrade steps in `UPGRADING.md` at the repository root.
- Hooks: at SessionStart the plugin only registers itself (`auto.py hook --plugin q-write --register`); prompts and tool events are handled by the `q-core` router.
- Skill `check` is now `edit` (`/q-write:edit`). Its Translate mode is the new skill `translate` (`translate_check.py`, `references/ui-text.md`); `/writing-style:check translate` → `/q-write:translate`.
- New skills `present` (`storyline_check.py`), `report` (`report_lint.py`), `mail` (`mail_lint.py`) and `glossary` (`glossary_check.py`: `lint`, `apply`, `extract`).
- Reminder lines: translation, mail and glossary requests name `q-write:translate`, `q-write:mail`, `q-write:glossary`.
- Third-party: pyramid-principle (Apache-2.0) and unslop (CC BY 4.0), see `THIRD-PARTY-NOTICES.md`.

## [2.4.0] - 2026-12-11

### Added
- `fact_check.py --mode summary` also checks that the file names and quotes of a summary, minutes or comparison occur in the source; a rounded or unit-changed source number is a hint, not an error. The `digest` self-check runs it. Tests 33, red proof 12 mutants.
- `pptx_check.py --text <deck.pptx>`: text on slides (body size for the frame, long paragraphs, text-heavy slides, estimated overflow as CHECK, leftover placeholder text). Tests `TextMode`, red proof +10 mutants.

### Changed
- Version 2.4.0, the bundle version (`.claude-plugin/marketplace.json`).

## [2.3.1] - 2026-12-10

### Changed
- Version 2.3.1, the bundle version (`.claude-plugin/marketplace.json`).
- README (VI / EN) rewritten to the plugin template `tools/templates/readme/`: plugin card, examples, how it works inside, parts, install / check / uninstall. Text that did not fit in 12 KB moved, unchanged in meaning, to `docs/details.md` / `docs/details.en.md`; figures in `docs/img/` (spec `.json` next to each SVG). Links to the automatic reminders point to `docs/guide/auto.md` of the repository.
- The folder install in the README follows `tools/portable/install_all.py`: `skills/check/` becomes `.claude/skills/writing-style-check/`, `skills/digest/` becomes `.claude/skills/digest/`.
- No change in the skills, scripts or hooks.

## [2.3.0] - 2026-12-09

### Added
- Hook `auto.py` (SessionStart, UserPromptSubmit, PostToolUse, PostToolUseFailure on Bash): at most one short reminder line per turn that names the right `/<plugin>:<skill>`. Nine items, one switch each; the smallest number wins. Silent for sub-agents, when the plugin or file an item needs is missing, on any error, and after 2 seconds. Never blocks, never uses the network, never stores a prompt. Switch files `ai-skills.auto.json` (user and project; "off" wins); state under `AI_SKILLS_STATE_DIR` or `~/.claude/ai-skills/state`. A chat request such as "auto status" shows or changes the switches; `lib/aiskills/auto.py status|on|off` does the same.
- Design chain (`auto_chain.py`, `auto.chain.json`): a design request opens a 10-step chain; the reminder line names the next step whose plugin is installed and skips the rest. Compact keeps the chain, `/clear` ends it.
- `doctor.py`: checks D5 and D6 and group `auto` (the switch files, the hook entries of `hooks.json`); group `rename` prints old → new skill names.
- `docs/maintainers/COMMON-RULES.md` and `tools/rules_check.py` (run by `check.py`; `--strict` with `--release`): one standard sentence for each common rule of the skills.

### Changed
- Version 2.3.0, the bundle version.
- Skill `writing-style` renamed to `check` (`/writing-style:check`, mode `audit`); in the folder install it is `writing-style-check` (see Migration). Description rewritten; mode `doc` names more document types.
- Skills `check` and `digest` use the standard sentences of `COMMON-RULES.md`.
- `hooks/hooks.json` registers `auto.py`; `style_remind.py` is no longer registered (the file stays), so one reminder line replaces its prompt and file reminders.

### Migration
- Nine skills have new names; the old names stop working at once (no redirect skill). Plugin install: `claude plugin marketplace update ai-skills`, then `claude plugin update <plugin>@ai-skills`, then open a new session. Folder install: run `python setup/install.py --target <project> --apply` again. `UPGRADING.md` § 4 and § 3 give the steps; `doctor.py` prints the old → new table (group `rename`) while a project still uses an old name.

| Old name | New name |
|---|---|
| `kb:kb-search` | `kb:search` |
| `kb:kb-update` | `kb:update` |
| `kb:kb-request` | `kb:request` |
| `kb:kb-engine` | `kb:index` |
| `flow:flow-card` | `flow:card` |
| `flow:flow-lead` | `flow:lead` |
| `flow:flow-team` | `flow:team` |
| `writing-style:writing-style` | `writing-style:check` |
| `code:tool` | `code:script` |

## [2.2.1] - 2026-12-09

### Added
- Hook `style_remind.py` also runs after a file is written: `hooks/hooks.json` registers PostToolUse with matcher `Write|Edit|MultiEdit|Bash|PowerShell`. Write / Edit / MultiEdit: a document file in an output folder gets the self-check reminder. Bash / PowerShell: a document path named in the command, with a listed extension, inside an output folder, that is a regular file changed in the last 300 seconds.
- Setting `repeat`: `prompt_reminder.repeat` `session` (default) or `always`; `file_reminder.repeat` `file` (default: once per file and session, at most 100 files kept), `session` or `always`. An unknown value falls back to the default.
- Hook on SessionStart with matcher `compact`: clears the session's "already reminded" marks, prints nothing, so reminders come again after a compact.
- `lib/aiskills/doctor.py` (shared): new check group `dup` reports one thing at work twice. D1: an old version 1 skill that is not a redirect (redirect skills give one INFO line that suggests `migrate.py --drop-redirects`); D2: the plugin is enabled and its skill folders are also copied into the project; D3: an old hook in `.claude/hooks/` or in a command of `.claude/settings.json`; D4: a hook script of an enabled plugin also called from `.claude/settings.json`. `lib/aiskills/couplings.json` lists the hook scripts of each plugin for this check.
- Tests: 16 new tests in `tests/test_style_remind.py` (classes Repeat and Shell, hooks.json keys); `tests/red_proof_style_remind.py` adds the mutants no-compact, no-shell and no-fresh.

### Changed
- `file_reminder.output_dirs` default adds `out/`: `["docs/", "reports/", "out/"]`.
- `config/style.config.example.json`, README (VI / EN) section Hook and the skill README: the new events and settings, the cost of one more process per file write, what is not caught (a script that writes a file whose name is not in the command).
- Version 2.2.1, the bundle version (`.claude-plugin/marketplace.json`).
- Line endings: every text file now uses LF (`lib/aiskills/installer_core.py` had CRLF); `MANIFEST.json` rebuilt.
- Upgrade routes from version 1, 2.0.0, 2.1.0 and 2.2.0 are tested (`tools/tests/test_upgrade_paths.py`) and described in `UPGRADING.md` at the repository root.

### Fixed
- `setup/migrate.py` (shared): the report of a package that moves to a plugin (route `plugin`, `writing-style`) now ends with "Install the <package> plugin in Claude Code (/plugin install) after this step"; before, it said there was nothing to do and the project was left without the skill.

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
