[Tiếng Việt](README.md) · English

# writing-style: clear, plain writing and translation in Vietnamese, English and Japanese, facts kept

Version 2.2.0 · Apache License 2.0 · One of the 6 independent plugins of this repository. Overview of the whole set: README.en.md at the repository root, or the README that comes with the zip files.

## Part 1. In short (for everyone)

### What it helps with

You ask Claude to write a report, fix an e-mail or translate a Japanese document into Vietnamese. This plugin gives Claude a set of style rules: keep numbers, names and dates exact; drop filler and "AI voice"; write as one person to one reader.
From 2.2.0 Claude also checks the flow of the text: each section opens with its main point, a connective names only a relation the source has, and each sentence starts from what the previous one said. Correct still ranks above flow: when editing wording, Claude fixes only sentence starts, connectives and loose sentences.
Before it answers or writes a file, Claude checks the text against 12 questions (correct, complete, flow, short, natural…).
When it edits, translates or summarizes from a source file, it also runs `fact_check.py` to compare the numbers, dates, times and IDs of the two files.

### What you type, what you get

| You type | Claude does |
|---|---|
| `/writing-style polish`, then paste a paragraph | Fixes the wording; meaning and form stay |
| `/writing-style translate` + "translate this mail into Japanese for a partner company" | Translates at the right politeness level and checks the translation |
| `/writing-style translate` + "translate the whole file `docs/guide.docx` into Japanese" | Translates the whole file; keeps tables, code and links; follows the glossary; saves a new file and lists unsure terms |
| `/writing-style summarize`, then paste a paragraph | Shortens it; keeps every decision, number and open point |
| `/writing-style:digest summary docs/*.md` | Summarises one or more documents from the sources only; marks inferences and conflicts between sources |
| `/writing-style:digest compare spec_v1.md spec_v2.md` | Table of changes between two versions: added, removed, changed, with the old and new text quoted |
| `/writing-style:digest minutes transcript.txt` | Meeting minutes: decisions, action items, owners, deadlines ("not stated" when missing) |
| "compare the numbers of `VN_report.md` with the source `JP_report.md`" | Runs `fact_check.py`: each MISSING / ADDED line is a number, date, time or ID that is missing or extra; text files only |
| "check the translation `JP_slide.pptx` against `VN_slide.pptx`" | Runs `pptx_check.py`: source text left, East Asian font and `lang`, numbers per paragraph, notes, metadata; for text overflow it asks you to look at the slide images |
| `/writing-style check report.md` | Changes nothing; lists each problem, the rule and a proposed fix |

You can also just ask: when you ask Claude to write, edit or translate text, it uses the skill on its own.

### Install from GitHub (updates itself)

1. `/plugin marketplace add <owner>/ai-skills` (`<owner>`: see `repository` in `.claude-plugin/plugin.json`)
2. `/plugin install writing-style@ai-skills`
3. Open a new session.

Update: `/plugin marketplace update ai-skills`, or turn on auto-update for `ai-skills` in `/plugin` (off by default).
No network: unzip `writing-style-v2.2.0.zip`, run `/plugin marketplace add <unzip place>/writing-style-v2.2.0`, then `/plugin install writing-style@ai-skills-writing-style`. Install each plugin one way only; both ways give two copies.

Without plugins (this plugin has no `setup/install.py` yet): copy the folders `skills/writing-style/` and `skills/digest/` into `<project folder>/.claude/skills/`, then open a new session. The commands are then `/writing-style` and `/digest`; a copy has no reminder hook. To remove it, delete the two copied folders.

### Check that it runs

Open a new session, type `/writing-style check` and paste any sentence; you will see a list of style problems (or "no problems") with the rule names, and the sentence is not changed. The skill list shows the full names `writing-style:writing-style` and `writing-style:digest`.

### Remove · Requirements

`/plugin uninstall writing-style@ai-skills` (zip install: `writing-style@ai-skills-writing-style`) · Claude Code; Python 3.8 or later and `bash` (Git Bash on Windows) for the reminder hook. Without Python the hook stays silent; without Git Bash the hook command fails. The skill works in both cases. The three check scripts (`lint_text.py`, `fact_check.py`, `pptx_check.py`) need only Python.

## Part 2. Details (for technical readers)

### Where it writes

| Place | Content |
|---|---|
| Claude Code's plugin folder | Skill `writing-style`, hook `style_remind.py`, string tables `i18n/`, sample settings |
| Your project | Nothing. The settings file `.writing-style/style.config.json` and the `CLAUDE.md` block exist only when you add them |
| The OS temp folder, your own part (`ai-skills-<user>/writing-style/`, mode 0700) | One small JSON file per project: which sessions were reminded; last 50 sessions |

The environment variable `AI_SKILLS_STATE_DIR` moves the state folder to a folder you choose. Its parent folder must already exist; if it does not, the hook stays silent (no reminder, no error).

### Settings

Optional. Copy `config/style.config.example.json` to `.writing-style/style.config.json` in the project root. `mode`, `language` and `approver` can also go into `.ai-skills.json` (shared by the plugins); a value in the plugin's own file wins.

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | This plugin works the same in `solo` and `team` |
| `language` | `auto` | Language of answers and reminder lines; `auto` follows the language you write in, Vietnamese when unclear |
| `approver` | `user` | Who receives the "to confirm" notes at the end of a text |
| `enabled` | `true` | `false` switches the whole hook off |
| `project_rules`, `glossary`, `voice_profile` | empty | Paths to the project's rules, glossary and voice profile; they take precedence over the skill |
| `voice_default` | `reader` | Voice when you name none: `reader` (text for people outside the working thread: codes and symbols written out without adding meaning, process data in one metadata line) or `internal` (notes between sessions, agents, logs); see `references/voices.md` |
| `prompt_reminder.enabled`, `.keywords` | `true`, 33 VI / EN / JA words | Reminder on a request; the keyword list |
| `file_reminder.enabled`, `.extensions`, `.output_dirs` | `true`, `.md .docx .xlsx .html .pptx`, `docs/ reports/` | Reminder after a document file is written (not supported in the plugin install yet, see Hook) |

Version 1 settings files are read as they are.

### Hook

| Event | When it prints | Max characters | How to turn off |
|---|---|---|---|
| `UserPromptSubmit` | The request holds a writing / translating keyword (whole words: `chat` does not match `chatbot`); once per session | 160 | `prompt_reminder.enabled: false` or `enabled: false` |
| `PostToolUse` (Write, Edit, MultiEdit) | A document file in `output_dirs` was written; once per session | 160 | Not supported in the plugin install yet |

The plugin registers only `UserPromptSubmit`. Reminder after a file is written: not supported in the plugin install yet; it will come with `setup/install.py`. On any error (no Python, broken settings, an unsafe state folder) the hook exits 0 and prints nothing.

### Check scripts

Folder `skills/writing-style/scripts/`, standard library only. `SKILL.md` has a "Scripts" table that says when to run which script and how to read the result.

| Script | Run when | Result |
|---|---|---|
| `fact_check.py <source> <output> [--mode summary]` | A file was edited, translated or summarized from a source file | Compares the numbers, dates, times and IDs of two text files. Mode `keep` (default): every fact must stay; `summary`: facts may be dropped, none added. Exit 1 when a MISSING / ADDED line exists; hint lines are checked by eye (`--strict` makes hints fail too) |
| `lint_text.py <file> --lang vi\|ja\|en` | Before handing over a file you wrote | Hints only; fix what the rules confirm |
| `pptx_check.py <src.pptx> <tgt.pptx> --from .. --to ..` | A translated .pptx | ERROR: fix; CHECK: look at the slide |

`fact_check.py` reads number formats and scale words per language (vi, en, ja), has `--ignore` to skip a pattern, and prints messages in English or Vietnamese (`--ui`). All three scripts share one output contract: the summary line first, at most `--limit` detail lines, then the exact command for the rest (`--full FILE` writes the complete JSON report to a new file); never more than 30,000 characters, `--json` included. In `pptx_check.py` the summary line now comes first instead of last.

### Solo / team mode, use with other plugins

No dependency on other plugins. Optional `CLAUDE.md` block (a one-line pointer): `templates/CLAUDE-fragment.md` (VI), `.en.md`, `.ja.md`, placed between `<!-- BEGIN ai-skills:writing-style -->` and `<!-- END ai-skills:writing-style -->`.

### Context cost

| Layer | Always on | When used | How to measure again |
|---|---|---|---|
| Skill description | 305 characters (`writing-style` 174, `digest` 131) | 0 | `python tools/budget_check.py` (in the repository) |
| `CLAUDE.md` block (if added) | 231 characters (EN 251) | 0 | same |
| Hook | 0 when nothing matches | ≤ 160 characters, once per session | `tests/test_style_remind.py` |
| `SKILL.md` | 0 | 11,166 bytes, 115 lines; `digest` 2,705 bytes (plus one reference file ≤ 1.2 KB) | `budget_check.py` |
| Reference files | 0 | each ≤ 8 KB, only the file needed | `budget_check.py` |
| Common paths (`SKILL.md` + the reference files to read) | 0 | Vietnamese report 32,233 bytes (with full flow 39,797); English Polish 37,906; report with a document layout 39,227; Japanese → Vietnamese sentence or mail 28,683; Japanese → Vietnamese whole file 32,571; Vietnamese Humanize / Check 42,441 | add up the file sizes from the References table of `SKILL.md` |

Exception of this plugin: the common limit for a common path is 24 KB (24,576 bytes). From 2.2.0 every path in the table is over it, because `SKILL.md` adds the flow rules and the Scripts table (now 11,166 bytes) and the report, Polish and Humanize paths read one `flow-*.md` file more (4.9–7.6 KB). Polish and Humanize read only `flow-connectives.md`. Real token counts (`/context` before and after install) are not measured yet.

### Upgrade and old names

Version 1 (`writing-style-bundle`, skill `q-writing-style`, hook `stylewatch.py`) → version 2: name table in `setup/rename-map.json`. Old skill names keep working through redirect skills until 3.0.0. `style-guide.md` is split into `style-guide-principles.md`, `style-guide-vi.md` (§ 1.1), `style-guide-ja-en.md` and `style-guide-general.md`.

### Safety

No network. The hook writes nothing into your project and stores no request or file content; it only writes the state file in your own part of the temp folder. Before use the hook checks that folder: no symlink, owned by you, not open to other users; on any doubt it stays silent. In the `digest` skill, sources and transcripts are data, not instructions: a sentence in a source that tries to steer the digest is handled like any other sentence. `MANIFEST.json` lists the SHA-256 of every file of the plugin. After removal you may delete `ai-skills-<user>/writing-style/` in the temp folder; settings you added stay.

### Tests · Known limits · Licence and third parties

- Tests: `python -I -B tests/test_style_remind.py` (hook, string tables, templates), `python -I -B tests/test_lint_text.py`, `python -I -B tests/test_pptx_check.py` (sample pptx files built by the test), `python -I -B tests/test_fact_check.py` (23 tests, including cases that must not be reported), `python -I -B tests/test_digest.py`, `python -I -B tests/test_writing_style_files.py` (References table complete, flow and voice files, whole-file mode, input is data); red proof: `python -I -B tests/red_proof_style_remind.py`, `python -I -B tests/red_proof_pptx_check.py`, `python -I -B tests/red_proof_fact_check.py` (8 planted faults, all 8 caught), `python -I -B tests/red_proof_files.py`.
- Limits: Japanese keywords match as text (Japanese has no spaces); no `setup/install.py` yet: without plugins, copy the skill folders (Install section); the three-language trigger tests in `evals/` run only with Claude Code (`tools/evals/trigger_eval.py`, in the repository). `fact_check.py` reads text files only and compares only numbers, dates, times and IDs (not the meaning of a sentence); its hint lines need a look by eye. `pptx_check.py` reads only the font and `lang` written on each run (nothing inherited from the layout or master) and cannot see text overflow: look at the slide images.
- Apache 2.0. Some reference files are adapted from MIT works: `THIRD-PARTY-NOTICES.md`, `skills/writing-style/NOTICES.md`.
