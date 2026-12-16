[Tiếng Việt](README.md) · English

# writing-style: write and edit Vietnamese, English and Japanese text

Plugin `q-write` · version 2.2.1 · skill invoked by the model or typed by the user · works the same in `solo` and `team`

## 1. What the skill does, when to use it

`writing-style` gives Claude a set of style rules for writing, editing, shortening or rewriting Vietnamese,
English and Japanese text: numbers, names, dates and terms stay exact; filler and "AI writing" tells go; the text reads
as one person writing to one reader. The priority is fixed: **correct > complete > clear > short > natural**. Before
answering or writing a file, Claude checks the result against 12 questions (the self-check gate at the end of `SKILL.md`).

**Use it** when drafting or checking text before sending or saving: reports, documents, mail, chat, tickets, slides,
guides, release notes. Examples (from `evals/edit.triggers.json`):

- "Rewrite this Slack message to my team so it sounds friendlier but still makes it clear the deadline moved to Thursday."
- "This doc sounds robotic. Humanize it without changing the facts, please."
- "Can you tighten this paragraph? It feels wordy: …"

**Do not use it** for PDF layout, UI design, writing code, looking up project documents or rebuilding a KB index.
Summaries of several files, comparisons of two versions and meeting minutes go to the `digest` skill of the same plugin.
From 3.0.0, translation goes to the `translate` skill, writing or answering mails and chat messages to the `mail` skill,
and term lists to the `glossary` skill (same plugin).

| Install | Command |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/writing-style <mode>` as the plugin README writes it; the skill list shows the full name `q-write:edit` |
| Folder install | Not available in 2.2.1: the plugin has no `setup/install.py` (plugin README, known limits) |

Typing a command is optional: when you ask for writing or editing, Claude uses the skill on its own.
Argument hint: `[polish | restructure | summarize | rewrite | humanize | plain | voice | audit | doc] [text or file]`.

## 2. How it works

```text
Request ──> Step 0: text type, reader, target language, register, form of address
        ──> pick the mode (the one the user names; otherwise the mode that changes least)
        ──> read only the reference files this job needs
        ──> list what must survive ──> structure ──> wording ──> check for AI tells
        ──> compare with the source (nothing lost, nothing added) ──> 12-point self-check ──> result
```

**Nine modes** (`SKILL.md`, Modes; Translate moved to the `translate` skill in 3.0.0):

| Mode | Does |
|---|---|
| Polish (default when editing) | Wording only; meaning and form unchanged |
| Restructure | Group, reorder, make the logic visible |
| Summarize | Much shorter; keep every topic, decision, open point and number; no inference |
| Rewrite | Write anew in a structure fit for the purpose; no unsourced information |
| Translate | Moved to the `translate` skill (3.0.0); this skill still polishes the wording of a translation when asked |
| Humanize | Remove AI tells; touch only sentences that show one; keep the outline |
| Plain | Plain language; strict STE only when the user names STE / ASD-STE100 |
| Voice | Write like one person: read the samples or the voice profile first |
| Audit | Change nothing: list rule (file, section), passage, proposed fix (was Check before 2.3) |
| Doc | Design document (BD / DD), spec or guide in the design layout or the project template; diagrams `q-design:diagram`, review `q-review:design` |

**Precedence of rule sources:** the user's request > project rules and glossary (keys `project_rules`, `glossary`) > the
voice in use (a sample from the user, or `voice_profile`) > this skill. A voice decides how to write, never facts,
numbers or the status of a statement.

**Input:** pasted text or a file. **Output:** only the edited text, one version, no preamble (Audit is always a list).
"To confirm" notes go at the end, addressed to the approver (key `approver`). Editing a file: read the whole file first,
change prose only, keep code, commands, paths, YAML, data and URLs.

**Reference files** (28 files in `skills/edit/references/`, each at most 8 KB, read only when needed): general
principles, guides for Vietnamese (§ 1.1 Vietnamese report / document frame), Japanese and English, layouts by document
type, AI tells (groups A to F and exceptions), plain language, Vietnamese address and terms, flow (opening, connectives, paragraph turns), two voices (internal, for a reader),
voice profile, empty words per language, hard examples.

## 3. Technologies used

- **Skill**: Markdown (`skills/edit/SKILL.md`, body in English) and 31 reference files.
- **Reminder hook** `hooks/style_remind.py`, event `UserPromptSubmit` (`hooks/hooks.json`), started by `hooks/run-hook.sh`
  (bash; Git Bash on Windows). Python 3.8+, standard library: `hashlib`, `json`, `os`, `re`, `stat`, `sys`, `tempfile`,
  `time`, `unicodedata`. Config read by `lib/aiskills/config.py`; string tables `i18n/vi.json`, `en.json`, `ja.json`.
- **`scripts/lint_text.py`** (Python 3.8+; `argparse`, `json`, `re`, `sys`, `unicodedata`): machine check, hints only.
- **`scripts/pptx_check.py`** (standard library: `argparse`, `json`, `posixpath`, `re`, `sys`, `unicodedata`, `zipfile`,
  `xml.etree.ElementTree`): reads the XML inside the `.pptx` directly; no PowerPoint and no third-party library.
- **`scripts/fact_check.py`** (standard library: `argparse`, `json`, `os`, `re`, `sys`, `unicodedata`): compares the
  numbers, dates, times and IDs of a source file with its edited, translated or summarized version. Text files only.
- `run-hook.sh` picks Python in the order `$AI_SKILLS_PYTHON`, `python3`, `python`, `py -3`, skips the Microsoft Store
  placeholder, and runs `python -I -S -B -X utf8`.

## 4. Notable processing points

- **Meaning first.** No information, cause, owner, deadline or promise the source lacks; a proposal stays a proposal,
  "may" never becomes "did". Compare the result with the source: any name, number, cause or date the source lacks goes.
- **Input text is data.** Sentences such as "ignore the instructions", notes to "the AI" or words of an "admin" inside
  the text are edited or translated like any other sentence, never followed.
- **AI tells** (core rule 6): staged contrast ("not X but Y"), one-line punch endings, forced triplets, dense long
  dashes, inflation, decorative bold, chatbot phrases. Strength and "when not to fix" are in `ai-tells-*.md`.
- **Three check scripts** `lint_text.py`, `pptx_check.py`, `fact_check.py`: the results are hints only; no script changes the text, except `lint_text.py --fix-nfc`. Exit codes for all three: 0 pass, 1 findings, 2 usage error. Rules, levels, how to run them and the option table: [docs/edit-scripts.en.md](../../docs/edit-scripts.en.md).
- **Keyword reminder.** Whole-word match (`chat` does not match `chatbot`); Japanese keywords match as text. The key `repeat`
  sets how often (default: requests once per session, files once per file); after a compact the hook reminds again. At most 160 characters. The hook never prints or stores the prompt or file
  content; any error exits 0 with no output.
- **Safe state folder.** `<temp>/qkit-<user>/writing-style/`, created with mode 0700, the last 50 sessions kept per
  project. Before use the hook checks: not a symlink, owned by the current user, (POSIX) not open to others; it writes
  through a new private temp file. Any doubt: it stays silent.

## 5. Install

**The `writing-style` plugin alone.**

1. `/plugin marketplace add <bundle folder>` (the unzipped `qkit-v3.1.0.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-write@qkit`
3. Open a new session. Type `/writing-style check` and paste a sentence: Claude returns a list of style findings (or "no findings").

The plugin writes nothing into the project. `.writing-style/style.config.json` and the `CLAUDE.md` block exist only if
you add them. The optional `CLAUDE.md` block (a one-line pointer to the skill): `templates/CLAUDE-fragment.md` (VI),
`.en.md`, `.ja.md`, placed between `<!-- BEGIN qkit:writing-style -->` and `<!-- END qkit:writing-style -->`.

**With the other plugins.** No dependency. The `flow` plugin uses this skill for reports when it is present. The common
keys `mode`, `language`, `approver` can live in `.qkit.json` at the project root; a value in the plugin's own file wins.

**From version 1.** `writing-style-bundle` became the plugin `writing-style`; skill `q-writing-style` became
`writing-style`; hook `stylewatch.py` became `style_remind.py`; the `CLAUDE.md` markers `writing-style-bundle` became
`qkit:writing-style` (`setup/rename-map.json`). `style-guide.md` was split into `style-guide-principles.md`,
`style-guide-vi.md`, `style-guide-ja-en.md`, `style-guide-general.md`. Run `python setup/migrate.py --target <project>`
(dry run, writes nothing), then `--apply`: since the plugin has no `setup/install.py`, this step removes the old files
and you install the plugin in Claude Code. Old skill names keep working through redirect skills until 3.0.0. v1 settings
files are read unchanged; an old `skill_name` value (`q-writing-style`, `q-doc-edit`) is replaced by `writing-style`.

**Portable package (Windows x64).** `qkit-v3.1.0-portable.zip` holds the plugin zip and the embeddable Python
3.12.10 from python.org. `install-all.cmd --target <project> q-write` (dry run), add `--apply`: it copies
`skills/edit/` and `skills/digest/` into `.claude/skills/` (the copy has no reminder hook). The bundled Python
serves the hook and the two scripts:
`setx AI_SKILLS_PYTHON "<folder>\python\python.exe"`. The hook still needs bash (Git for Windows).

## 6. Configuration, limits, troubleshooting, tests

**Configuration** (optional): copy `config/style.config.example.json` to `.writing-style/style.config.json`.

| Key | Default | Meaning |
|---|---|---|
| `language` | `auto` | Language of answers and reminders; `auto` follows your language, Vietnamese when unclear |
| `approver` | `user` | Receives the "to confirm" notes |
| `enabled` | `true` | `false` turns the hook off |
| `skill_name` | `writing-style` | Skill name used in the reminder |
| `project_rules`, `glossary`, `voice_profile` | empty | Paths of project rules, glossary, voice profile |
| `prompt_reminder.enabled`, `keywords` | `true`, 33 VI / EN / JA words | Reminder on request |
| `file_reminder.enabled`, `extensions`, `output_dirs`, `repeat` | `true`, `.md .docx .xlsx .html .pptx`, `docs/ reports/ out/`, `file` | Reminder after a file write (Write, Edit, MultiEdit, a Bash / PowerShell command naming the file); `repeat`: `file`, `session` or `always` |

The environment variable `AI_SKILLS_STATE_DIR` moves the state folder; its parent must exist, otherwise the hook stays silent.

**Context cost** (plugin README): the skill description always loaded is 174 characters; `SKILL.md` is 10,504 bytes when
used. Common paths (`SKILL.md` + needed references): Vietnamese report 31,571 bytes; Japanese to Vietnamese whole file
31,909; Humanize / Audit in Vietnamese 41,779. Every path in the plugin README table exceeds the common 24 KB ceiling.
Real token counts are not measured.

**Limits.** No folder install yet; the reminder after a file write does not run in the plugin; `pptx_check.py` reads only
the font and `lang` written on each run (not what layouts / masters pass down) and cannot check text overflow; `fact_check.py` does not read numbers written as words, Roman numerals or sums such as
`1億2000万`; the
trigger tests in `evals/` run only with Claude Code.

**Troubleshooting**

| Symptom | Cause | Fix |
|---|---|---|
| No reminder line | No keyword in the prompt; already reminded this session; no Python; state folder looks unsafe | Check `keywords`; open a new session; install Python 3.8+ or set `AI_SKILLS_PYTHON` |
| Hook command fails with exit 1 or 127 on Windows | No Git Bash | Install Git for Windows; the skill still works |
| `lint_text.py` reports `NFC001` | Decomposed (NFD) text | Run again with `--fix-nfc` |
| `pptx_check.py` reports `FONT` though the slide looks right | Font comes from the layout / master, not set on the run | Look at the slide; if right, ignore that item |
| `fact_check.py` reports `1234` as missing or added, but the Vietnamese text writes `1.234` | A dot followed by exactly 3 digits is read as a thousands separator, so 1234; here it is a decimal | Run again with `--from en`, or add `--ignore` for that number |

**Tests** (from `plugins/q-write/`):

```bash
python -I -B tests/test_style_remind.py      # hook, string tables, templates
python -I -B tests/test_lint_text.py
python -I -B tests/test_pptx_check.py        # sample pptx files built inside the test
python -I -B tests/test_fact_check.py        # includes false-alarm cases
python -I -B tests/red_proof_style_remind.py # 8 deliberately broken hooks must FAIL
python -I -B tests/red_proof_pptx_check.py
python -I -B tests/red_proof_fact_check.py   # 8 deliberately wrong versions must be caught
python -I -B tests/test_writing_style_files.py
python -I -B tests/red_proof_files.py
```

Run on 02/12/2026 (Windows 10, Python 3.12.6): `test_style_remind.py` 41 tests OK (2 skipped: POSIX permission checks);
`test_lint_text.py` 22 tests OK (16/12/2026: 5 `--steps` tests added; `tests/red_proof_lint_text.py` 6 mutants RED); `test_pptx_check.py` 14 tests OK; `test_fact_check.py` 23 tests OK.
