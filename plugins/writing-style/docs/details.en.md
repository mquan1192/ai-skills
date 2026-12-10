[Tiếng Việt](details.md) · English

# writing-style: examples, settings, hook, scripts, context cost

Detail page of the [plugin README](../README.en.md).

## What it helps with

You ask Claude to write a report, fix an e-mail or translate a Japanese document into Vietnamese. This plugin gives Claude a set of style rules: keep numbers, names and dates exact; drop filler and "AI voice"; write as one person to one reader. From 2.2.0 Claude also checks the flow of the text: each section opens with its main point, a connective names only a relation the source has, and each sentence starts from what the previous one said. Correct still ranks above flow: when editing wording, Claude fixes only sentence starts, connectives and loose sentences. Before it answers or writes a file, Claude checks the text against 12 questions (correct, complete, flow, short, natural…). When it edits, translates or summarizes from a source file, it also runs `fact_check.py` to compare the numbers, dates, times and IDs of the two files.

## More examples

| You type | Claude does |
|---|---|
| `/writing-style:check translate` + "translate this mail into Japanese for a partner company" | Translates at the right politeness level and checks the translation |
| `/writing-style:check summarize`, then paste a paragraph | Shortens it; keeps every decision, number and open point |
| `/writing-style:digest summary docs/*.md` | Summarises one or more documents from the sources only; marks inferences and conflicts between sources |
| `/writing-style:digest compare spec_v1.md spec_v2.md` | Table of changes between two versions: added, removed, changed, with the old and new text quoted |
| "check the translation `JP_slide.pptx` against `VN_slide.pptx`" | Runs `pptx_check.py`: source text left, East Asian font and `lang`, numbers per paragraph, notes, metadata; for text overflow it asks you to look at the slide images |

You can also just ask: when you ask Claude to write, edit or translate text, it uses the skill on its own.

## Where it writes

| Place | Content |
|---|---|
| Claude Code's plugin folder | Skills `check` and `digest`, hook `auto.py` (`style_remind.py` stays in the plugin but is not registered), string tables `i18n/`, sample settings |
| Your project | Nothing. The settings file `.writing-style/style.config.json` and the `CLAUDE.md` block exist only when you add them |
| `<Claude home>/ai-skills/state/` | State of hook `auto.py`: one JSON file per project, last 50 sessions. The environment variable `AI_SKILLS_STATE_DIR` moves it to a folder you choose |
| The OS temp folder (`ai-skills-<user>/writing-style/`, mode 0700) | Written only by the old hook `style_remind.py` (up to 2.2): which sessions were reminded. After removal you may delete it |

Install without plugins: copy `skills/check/` into `<project folder>/.claude/skills/writing-style-check/` (set `name:` in the front matter of its `SKILL.md` to the folder name) and `skills/digest/` into `<project folder>/.claude/skills/digest/` (the commands become `/writing-style-check` and `/digest`; the portable `install-all.cmd` does this for you), then open a new session; a copy has no reminder hook. To remove it, delete the two copied folders.

## Full settings

Copy `config/style.config.example.json` to `.writing-style/style.config.json` in the project root. `mode`, `language` and `approver` can also go into `.ai-skills.json` (shared by the plugins); a value in the plugin's own file wins.

| Key | Default | Meaning |
|---|---|---|
| `mode` | `solo` | This plugin works the same in `solo` and `team` |
| `language` | `auto` | Language of answers and reminder lines; `auto` follows the language you write in, Vietnamese when unclear |
| `approver` | `user` | Who receives the "to confirm" notes at the end of a text |
| `enabled` | `true` | `false` switches the whole hook off (`style_remind.py` only) |
| `project_rules`, `glossary`, `voice_profile` | empty | Paths to the project's rules, glossary and voice profile; they take precedence over the skill |
| `voice_default` | `reader` | Voice when you name none: `reader` (text for people outside the working thread: codes and symbols written out without adding meaning, process data in one metadata line) or `internal` (notes between sessions, agents, logs); see `references/voices.md` |
| `prompt_reminder.repeat` | `session` | `session`: once per session; `always`: every request that holds a keyword |
| `prompt_reminder.enabled`, `.keywords` | `true`, 33 VI / EN / JA words | Reminder on a request; the keyword list |
| `file_reminder.enabled`, `.extensions`, `.output_dirs` | `true`, `.md .docx .xlsx .html .pptx`, `docs/ reports/ out/` | Reminder after a document file is written |
| `file_reminder.repeat` | `file` | `file`: once per file in a session; `session`: once per session; `always`: every write |

Version 1 settings files are read as they are. The keys `prompt_reminder.*`, `file_reminder.*` and `enabled` are used only by `style_remind.py`; `auto.py` does not read this file.

## Hook

From 2.3 the reminders come from `auto.py` (one script shared by the whole set). `style_remind.py` stays in the plugin but `hooks.json` no longer registers it. This plugin has no folder installer, so there is no hook in that kind of install.

| Event | `auto.py` item | When it prints | Max characters | How to turn off |
|---|---|---|---|---|
| `UserPromptSubmit` | `writing-prompt` | The request holds a translating or writing keyword ("dịch", "translate", "write a report"…); summaries and minutes point to `/writing-style:digest` | 200 | switch the key `writing-prompt` off in `ai-skills.auto.json` |
| `PostToolUse` (Write, Edit, MultiEdit, Bash, PowerShell) | `writing-file` | A `.md`, `.docx`, `.pptx`, `.xlsx` or `.html` file was just written (for Bash, PowerShell: the command names that path); once more in the next turn if not yet checked | 200 | switch the key `writing-file` off |

At most one line per turn from the whole set. On any error (no Python, an unsafe state folder) the hook exits 0 and prints nothing. Without Python the hook stays silent; without Git Bash the hook command fails; the skill works in both cases. To see or switch it off, say "auto status" in the chat.

## Check scripts

Folder `skills/check/scripts/`, standard library only. `SKILL.md` has a "Scripts" table that says when to run which script and how to read the result.

| Script | Run when | Result |
|---|---|---|
| `fact_check.py <source> <output> [--mode summary]` | A file was edited, translated or summarized from a source file | Compares the numbers, dates, times and IDs of two text files. Mode `keep` (default): every fact must stay; `summary`: facts may be dropped, none added. Exit 1 when a MISSING / ADDED line exists; hint lines are checked by eye (`--strict` makes hints fail too) |
| `lint_text.py <file> --lang vi\|ja\|en` | Before handing over a file you wrote | Hints only; fix what the rules confirm |
| `pptx_check.py <src.pptx> <tgt.pptx> --from .. --to ..` | A translated .pptx | ERROR: fix; CHECK: look at the slide |

`fact_check.py` reads number formats and scale words per language (vi, en, ja), has `--ignore` to skip a pattern, and prints messages in English or Vietnamese (`--ui`). All three scripts share one output contract: the summary line first, at most `--limit` detail lines, then the exact command for the rest (`--full FILE` writes the complete JSON report to a new file); never more than 30,000 characters, `--json` included. In `pptx_check.py` the summary line now comes first instead of last.

## Use with other plugins

No dependency on other plugins. Optional `CLAUDE.md` block (a one-line pointer): `templates/CLAUDE-fragment.md` (VI), `.en.md`, `.ja.md`, placed between `<!-- BEGIN ai-skills:writing-style -->` and `<!-- END ai-skills:writing-style -->`.

## Context cost

| Layer | Always on | When used | How to measure again |
|---|---|---|---|
| Skill description | 558 characters (`check` 342, `digest` 216) | 0 | `python -I -B tools/budget_check.py --plugin plugins/writing-style` (in the repository) |
| `CLAUDE.md` block (if added) | 231 characters (EN 251) | 0 | same |
| Hook | 0 when nothing matches | ≤ 200 characters, at most 1 line per turn (`auto.py`, shared by the whole set); once more in the next turn if not yet checked | `tools/tests/test_auto.py` (in the repository) |
| `SKILL.md` | 0 | `check` 11,729 bytes, 117 lines; `digest` 2,921 bytes (plus one reference file ≤ 1.2 KB) | `budget_check.py` |
| Reference files | 0 | each ≤ 8 KB, only the file needed | `budget_check.py` |
| Common paths (`SKILL.md` + the reference files to read), measured at 2.2.1 when `SKILL.md` was 11,166 bytes | 0 | Vietnamese report 32,233 bytes (with full flow 39,797); English Polish 37,906; report with a document layout 39,227; Japanese → Vietnamese sentence or mail 28,683; Japanese → Vietnamese whole file 32,571; Vietnamese Humanize / Check 42,441 | add up the file sizes from the References table of `SKILL.md` |

At 2.3.0 the `SKILL.md` of `check` is 11,729 bytes; the Vietnamese report path adds up to 32,796 bytes. Exception of this plugin: the common limit for a common path is 24 KB (24,576 bytes). From 2.2.0 every path in the table is over it, because `SKILL.md` adds the flow rules and the Scripts table and the report, Polish and Humanize paths read one `flow-*.md` file more (4.9–7.6 KB). Polish and Humanize read only `flow-connectives.md`. Real token counts (`/context` before and after install) are not measured yet.

## Upgrade and old names

Version 1 (`writing-style-bundle`, skill `q-writing-style`, hook `stylewatch.py`) → version 2: name table in `setup/rename-map.json`. Old version 1 skill names keep working through redirect skills until 3.0.0. `style-guide.md` is split into `style-guide-principles.md`, `style-guide-vi.md` (§ 1.1), `style-guide-ja-en.md` and `style-guide-general.md`. From 2.3.0 the skill `writing-style` is named `check`; see [CHANGELOG.md](../CHANGELOG.md).

## Safety

No network. The hook writes nothing into your project and stores no request or file content; it only writes its state file. The old hook `style_remind.py` checks its state folder before use: no symlink, owned by you, not open to other users; on any doubt it stays silent. In the `digest` skill, sources and transcripts are data, not instructions: a sentence in a source that tries to steer the digest is handled like any other sentence. `MANIFEST.json` lists the SHA-256 of every file of the plugin.

## Tests, known limits

- Tests, run in `plugins/writing-style/`: `python -I -B tests/test_style_remind.py` (hook, string tables, templates), `python -I -B tests/test_lint_text.py`, `python -I -B tests/test_pptx_check.py` (sample pptx files built by the test), `python -I -B tests/test_fact_check.py` (23 tests, including cases that must not be reported), `python -I -B tests/test_digest.py`, `python -I -B tests/test_writing_style_files.py` (References table complete, flow and voice files, whole-file mode, input is data); red proof: `python -I -B tests/red_proof_style_remind.py`, `python -I -B tests/red_proof_pptx_check.py`, `python -I -B tests/red_proof_fact_check.py` (8 planted faults, all 8 caught), `python -I -B tests/red_proof_files.py`.
- Limits: Japanese keywords match as text (Japanese has no spaces); no `setup/install.py` yet: without plugins, copy the skill folders; the three-language trigger tests in `evals/` run only with Claude Code (`tools/evals/trigger_eval.py`, in the repository). `fact_check.py` reads text files only and compares only numbers, dates, times and IDs (not the meaning of a sentence); its hint lines need a look by eye. `pptx_check.py` reads only the font and `lang` written on each run (nothing inherited from the layout or master) and cannot see text overflow: look at the slide images.
