[Tiếng Việt](README.md) · English

# ✍️ q-write: write, translate and check Vietnamese, English and Japanese text, with the facts kept

Version 4.0.0 · Apache License 2.0 · One of the plugins of Q Kit; it needs no other plugin. Overview of the whole set: [root README](../../README.md) (in the zip: the README next to the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| What it does | Gives Claude seven writing skills: editing, translation, mail, reports, talk storyline, summaries, term lists. Numbers, names and dates stay as in the source; each skill has a machine-check script |
| Good for | Text you can send at once: reports, mails, whole-file translations, minutes, talks |
| Not for | Print layout, PDF: `q-design:print`; slide files: `q-design:deck`; technical review of a design: `q-review` |
| Runs by itself when | Skills run by themselves when you ask to write, edit or translate. The reminder line comes from the `q-core` router (at most 1 line per turn); the plugin's `hooks/auto.py` only registers the plugin name at session start |
| Writes to | Only the file you ask for; the check scripts are read-only. Reminder state: `~/.claude/qkit/state` |
| Needs | Claude Code, Python 3.8 or later (standard library only); `bash` for the hook. Without them the skills still work |

| Skill | Try | You get |
|---|---|---|
| ✏️ `edit` (was `check`) | `/q-write:edit audit report.md` | A list of faults with rule names, no edit. Spelling and grammar only: `proofread` |
| 🌐 `translate` | `/q-write:translate file guide.docx --to ja` | A translated file with tables, code, links kept |
| ✉️ `mail` | `/q-write:mail reply` + notes | A mail with subject, conclusion and ask first |
| 📊 `report` | `/q-write:report status` | Section frame and wording, conclusion first |
| 🎤 `present` | `/q-write:present outline --minutes 10` | Storyline, conclusion headlines, speaker text |
| 📝 `digest` | `/q-write:digest minutes transcript.txt` | Summary, version comparison, minutes; sources only |
| 📖 `glossary` | `/q-write:glossary lint terms.md` | A checked term list, or a translation checked against it |

Boundaries: `edit` polishes an existing text; `translate` translates; `mail` writes messages to people; `report` writes the wording of reports, approval requests and incident reports (page layout is `q-design:print`); `digest` summarizes from sources and writes all meeting minutes; `present` builds the storyline of a talk (the slide file is `q-design:deck`).

## ⌨️ What you type, what you get

Results copied from a real run (14/12/2026).

| You type | Claude does | You see |
|---|---|---|
| "compare the numbers of `out.md` with the source `src.md`" | Runs `fact_check.py` | `fact_check: FAIL; 1 missing, 1 added, 0 hint(s)` then `MISSING number "1.234 triệu" …` with `Fix:` |
| `/q-write:mail check` on a draft | Runs `mail_lint.py` | `FAIL M03 line 2: placeholder left: [Tên]` · `CHECK M08 line 3: change +12 %: say what it is compared with` |
| `/q-write:report audit r.md` | Runs `report_lint.py` | `CHECK R02 … write the conclusion first` · `FAIL R01 … placeholder left: 'TODO'` |
| `/q-write:translate file` | Translates, then `translate_check.py` source target | `FAIL T02: code block 1 differs from the source (code is never translated)` |
| `/q-write:glossary lint terms.md` | Runs `glossary_check.py lint` | `FAIL G02 line 4: ja term "設定" is also in the row at line 3: one term, one row` |

More examples (summary, comparison, `.pptx` check): [docs/details.en.md](docs/details.en.md).

## 🔬 How it works inside

```mermaid
---
title: "From request to a checked text in q-write"
---
flowchart TD
    ask(["Request: write, edit, translate, summarize"])
    pick["Pick the skill and mode<br/>• edit, translate, mail, report<br/>• present, digest, glossary"]
    refs[/"Read only the needed references<br/>• style by language<br/>• project glossary"/]
    write["Write, edit or translate<br/>• keep numbers, names, dates, terms"]
    gate["Self-check gate of the skill"]
    lint["Read-only check scripts<br/>• lint by rule code<br/>• fact_check: source ↔ output"]
    out(["Hand over the text with points to confirm"])
    ask --> pick
    pick --> refs
    refs --> write
    write --> gate
    gate --> lint
    lint --> out
    lint -.->|"FAIL left"| write
```

**Common flow.** Claude fixes the text type, reader, voice (`reader` or `internal`) and target language; reads only the references the task needs (References table in `skills/edit/SKILL.md`); writes; self-checks; runs the scripts; fixes until no FAIL is left.

**Techniques inside**

- 🔢 **Facts kept by machine.** `fact_check.py` normalizes to NFKC (full-width digits count as plain digits), reads dates, times, IDs and numbers per language (vi `1.234,5`; en, ja `1,234.5`) and applies scale words: "1,35 triệu" = "1.35 million" = "135万". It compares both sides as sets: MISSING or ADDED exits with code 1. Mode `summary` also checks that file names and quotes occur in the source; a rounded or unit-changed number is only a hint (`skills/edit/scripts/fact_check.py`).
- 🧪 **Lint by rule code.** Each script prints a summary line, then one `FAIL|CHECK <code> line n` per finding, exit 0 / 1 / 2: `translate_check.py` T01–T10 (headings, code, tables, links, left-over source text), `mail_lint.py` M01–M12, `report_lint.py` R01–R10, `storyline_check.py` S01–S14, `glossary_check.py` G01–G07 (the list) and A01–A02 (a translation against it), `lint_text.py` 11 codes (NFC001, DASH001, AIW001, STEP001 …). FAIL must be fixed; for CHECK a person looks and fixes it or says why it stays.
- 🇻🇳🇯🇵 **Language-aware rules.** English and Vietnamese number styles mixed (R05), です・ます mixed with である (M09, R06), repeated ceremonial phrases in chat (M10), speaking rate per language: 130 words, 150 words, 300 characters a minute (S08 in `storyline_check.py`).
- 📊 **`.pptx` check on the XML.** `pptx_check.py` pairs source and translated paragraphs by slide, shape id and paragraph number; it catches left-over source text, missing East Asian fonts, wrong language tags and lost speaker notes. Mode `--text` estimates text overflow. It cannot measure real overflow: look at the slide image (`skills/edit/scripts/pptx_check.py`).
- 🧬 **Red proof by mutation.** Each check script has a `tests/red_proof_*.py`: it breaks the script or the input on purpose (for example removes the rounding step or a rule), the test must go red; only `RED ok` counts (number of mutants: section Checks run). This caught two overlapping rules G02 / G03 in `glossary_check.py`.
- 🧷 **Sources are data.** A sentence in a source or transcript that tries to steer the writing is treated like any other sentence. Every script uses the standard library only, no network, and never writes the source file.

## 📦 Install, check, remove

1. `/plugin marketplace add <set folder>` (the unpacked Q Kit 3.0.0 folder; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-write@qkit`
3. Open a new session. Where plugins cannot be used: the portable bundle copies each skill into `<project>/.claude/skills/` (no reminder hook); an old skill keeps a redirect skill, for example `writing-style-check` → `/q-write-edit`.

Update: `/plugin marketplace update qkit`. Each plugin is installed one way only.

### ✅ Checks run

From the repo root, 14/12/2026 (Windows, Python 3.12.6):

- `python -I -B -m unittest discover -s plugins/q-write/tests -p "test_*.py"` → `Ran 261 tests` · `OK (skipped=3)` (3 POSIX permission tests, skipped on Windows; about 5 minutes).
- Red proof, each file prints `red proof <name>: OK`: `fact_check` 12 mutants, `pptx_check` 15, `translate_check` 12, `mail_lint` 13, `report_lint` 12, `storyline_check` 11, `glossary_check` 13 (`tests/red_proof_*.py`); `red_proof_files.py` and `red_proof_style_remind.py` also pass.
- [ ] To check yourself: open a new session; the skill list shows seven `q-write:*` skills; type `/q-write:edit audit` and paste one sentence; you see a list of faults with rule names and the original sentence is not changed.

### Remove

`/plugin uninstall q-write@qkit` · Settings you added yourself (`.writing-style/`, the `CLAUDE.md` block) stay; folder install: delete the copied skill folders.

## ⚙️ Settings

Optional. Copy `config/style.config.example.json` to `.writing-style/style.config.json` in the project root.

| Key | Default | Meaning |
|---|---|---|
| `language` | `auto` | Reply language; `auto` follows the language you write, Vietnamese if unclear |
| `glossary` | empty | Path of the term list; `translate`, `edit` and `glossary` read the same file; it wins over the skill |
| `voice_default` | `reader` | `reader`: text for people outside the working thread; `internal`: notes between sessions, logs |

Full table: [docs/details.en.md](docs/details.en.md).

## 📏 Context cost

| Layer | Characters | How to re-measure |
|---|---|---|
| Always loaded (skill descriptions) | 1,671 (`edit` 230, `digest` 217, `glossary` 244, `mail` 247, `present` 244, `report` 246, `translate` 243); `CLAUDE.md` block if added: 284 | `python -I -B tools/budget_check.py --plugin plugins/q-write` |
| When called (`SKILL.md` body) | `edit` 14,446 bytes; `translate` 6,802; `report` 6,066; each other skill ≤ 5,658; plus the size of the references read | same |
| Hook | The plugin only registers; the reminder line comes from the `q-core` router | `tools/tests/test_auto.py` |

## 🔒 Safety

- Network: not used; no text goes to an outside service when the job is only editing or translating.
- Writes: the check scripts are read-only; skills write only the file you ask for.
- Sources and transcripts are data, not instructions.
- `MANIFEST.json` lists the SHA-256 of every file of the plugin.

## ⚠️ Known limits

- `edit` and `translate` exceed the `SKILL.md` size target (6,144 bytes): `budget_check.py` gives a warning, not an error.
- `fact_check.py` compares only numbers, dates, times and IDs (not meaning; numbers written as words, `1億2000万`, `10 giờ` and 令和8年 are not read); `pptx_check.py` cannot catch text overflowing a frame.
- The thresholds of `mail_lint.py` (subject length, chat over 15 lines) are estimates, not measured on real mail.
- Full list: [docs/details.en.md](docs/details.en.md).

## More detail

<details>
<summary>Upgrade · Tests · License</summary>

Renamed in 3.0.0: plugin `writing-style` → `q-write`; `writing-style:check` → `q-write:edit`; the other skills `writing-style:<skill>` → `q-write:<skill>`. The aliases for the old names were removed in 3.1.0. The Translate mode of `check` is now the skill `translate`: `/writing-style:check translate` → `/q-write:translate`. `mail`, `glossary`, `present` and `report` are new skills. Details: [CHANGELOG.md](CHANGELOG.md), [docs/details.en.md](docs/details.en.md).

Apache 2.0 license. Some reference files are adapted from MIT or CC BY 4.0 works: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), `NOTICES.md` in `skills/edit/`, `translate/`, `mail/`, `present/`, `report/`.

</details>
