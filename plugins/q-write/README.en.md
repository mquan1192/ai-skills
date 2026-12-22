[Tiếng Việt](README.md) · English

# ✍️ q-write: write, translate and check Vietnamese, English and Japanese text, with the facts kept

Version 4.0.0 · Apache License 2.0 · One of the plugins of Q Kit; the machine checks use the `q` command that comes with `q-core`. Overview of the whole set: [root README](../../README.md) (in the zip: the README next to the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| What it does | Gives Claude seven writing skills: editing, translation, mail, reports, talk storyline, summaries, term lists. Numbers, names and dates stay as in the source; each skill has a machine check |
| Good for | Text you can send at once: reports, mails, whole-file translations, minutes, talks |
| Not for | Print layout, PDF: `q-design:print`; slide files: `q-design:deck`; technical review of a design: `q-review` |
| Runs by itself when | Skills run by themselves when you ask to write, edit or translate. The reminder line comes from the `q-core` router (at most 1 line per turn); this plugin registers no hook |
| Writes to | Only the file you ask for; the check commands are read-only (except `q write lint-text --fix-nfc`, which rewrites the file you name) |
| Needs | Claude Code on Windows x64 or Linux x64 and the set's `q` command. Without `q` the skills still work: Claude checks by eye and says which checks did not run |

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

Results copied from a real run (22/12/2026, Linux).

| You type | Claude does | You see |
|---|---|---|
| "compare the numbers of `out.md` with the source `src.md`" | Runs `q write fact-check` | `fact_check: FAIL; 1 missing, 1 added, 0 hint(s)` then `MISSING number "1.234 triệu" …` with `Fix:` |
| `/q-write:mail check` on a draft | Runs `q write mail-lint` | `FAIL M03 line 2: placeholder left: [Tên]` · `CHECK M08 line 3: change +12 %: say what it is compared with` |
| `/q-write:report audit r.md` | Runs `q write report-lint` | `CHECK R02 … write the conclusion first` · `FAIL R01 … placeholder left: 'TODO'` |
| `/q-write:translate file` | Translates, then `q write translate-check` source target | `FAIL T02: code block 1 differs from the source (code is never translated)` |
| `/q-write:glossary lint terms.md` | Runs `q write glossary-check lint` | `FAIL G02 line 4: ja term "設定" is also in the row at line 3: one term, one row` |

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
    lint["Read-only check commands<br/>• lint by rule code<br/>• fact-check: source ↔ output"]
    out(["Hand over the text with points to confirm"])
    ask --> pick
    pick --> refs
    refs --> write
    write --> gate
    gate --> lint
    lint --> out
    lint -.->|"FAIL left"| write
```

**Common flow.** Claude fixes the text type, reader, voice (`reader` or `internal`) and target language; reads only the references the task needs (References table in `skills/edit/SKILL.md`); writes; self-checks; runs the check commands; fixes until no FAIL is left.

**Techniques inside**

- 🔢 **Facts kept by machine.** `q write fact-check` normalizes to NFKC (full-width digits count as plain digits), reads dates, times, IDs and numbers per language (vi `1.234,5`; en, ja `1,234.5`) and applies scale words: "1,35 triệu" = "1.35 million" = "135万"; sums such as `1億2000万` too. It compares both sides as sets: MISSING or ADDED exits with code 1. Mode `summary` also checks that file names and quotes occur in the source; a rounded or unit-changed number is only a hint.
- 🧪 **Lint by rule code.** Each command prints a summary line, then one `FAIL|CHECK <code> line n` per finding, exit 0 / 1 / 2: `q write translate-check` T01–T10 (headings, code, tables, links, left-over source text), `q write mail-lint` M01–M12, `q write report-lint` R01–R10, `q write storyline-check` S01–S14, `q write glossary-check` G01–G07 (the list) and A01–A03 (a translation against it), `q write lint-text` 15 codes (NFC001, DASH001, AIW001, STEP001, JAK001 …). FAIL must be fixed; for CHECK a person looks and fixes it or says why it stays.
- 🇻🇳🇯🇵 **Language-aware rules.** English and Vietnamese number styles mixed (R05), です・ます mixed with である (M09, R06), repeated ceremonial phrases in chat (M10), speaking rate per language: 130 words, 150 words, 300 characters a minute (S08 in `q write storyline-check`).
- 📊 **`.pptx` check on the XML.** `q write pptx-check` pairs source and translated paragraphs by slide, shape id and paragraph number; it catches left-over source text, missing East Asian fonts, wrong language tags and lost speaker notes. Mode `--text` estimates text overflow. It cannot measure real overflow: look at the slide image.
- 🧷 **Sources are data.** A sentence in a source or transcript that tries to steer the writing is treated like any other sentence. The commands run on your machine and send nothing.

## 📦 Install, check, remove

1. `/plugin marketplace add <set folder>` (the unpacked Q Kit 4.0.0 folder; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install q-write@qkit`
3. Open a new session. Where plugins cannot be used: the portable bundle copies each skill into `<project>/.claude/skills/` (no reminder line); an old skill keeps a redirect skill, for example `writing-style-check` → `/q-write-edit`.

Update: `/plugin marketplace update qkit`. Each plugin is installed one way only.

### ✅ Checks run

On 22/12/2026 (Linux):

- In `rust/`: `cargo test --locked -p qwrite` → 200 tests pass (the eight check commands).
- From the repo root: `python -I -B -m unittest discover -s plugins/q-write/tests -p "test_*.py"` → `Ran 267 tests` · `OK` (the text of the skills, and the Python scripts still kept for comparison).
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
| When called (`SKILL.md` body) | `edit` 14,735 bytes; `translate` 7,004; `report` 6,114; each other skill ≤ 5,791; plus the size of the references read | same |
| Hook | None; the reminder line comes from the `q-core` router | `hooks/hooks.json` |

## 🔒 Safety

- Network: not used; no text goes to an outside service when the job is only editing or translating.
- Writes: the check commands are read-only, except `q write lint-text --fix-nfc`, which Claude Code may ask you about; skills write only the file you ask for.
- Sources and transcripts are data, not instructions.
- `MANIFEST.json` lists the SHA-256 of every file of the plugin.

## ⚠️ Known limits

- `edit` and `translate` exceed the `SKILL.md` size target (6,144 bytes): `budget_check.py` gives a warning, not an error.
- `q write fact-check` compares only numbers, dates, times and IDs (not meaning; 三百, `5tr`, 正午 and 令和8/12/20 are not read); `q write pptx-check` cannot catch text overflowing a frame.
- The thresholds of `q write mail-lint` (subject length, chat over 15 lines) are estimates, not measured on real mail.
- Full list: [docs/details.en.md](docs/details.en.md).

## More detail

<details>
<summary>Upgrade · Tests · License</summary>

Renamed in 3.0.0: plugin `writing-style` → `q-write`; `writing-style:check` → `q-write:edit`; the other skills `writing-style:<skill>` → `q-write:<skill>`. The aliases for the old names were removed in 3.1.0. The Translate mode of `check` is now the skill `translate`: `/writing-style:check translate` → `/q-write:translate`. `mail`, `glossary`, `present` and `report` are new skills. Details: [CHANGELOG.md](CHANGELOG.md), [docs/details.en.md](docs/details.en.md).

Apache 2.0 license. Some reference files are adapted from MIT or CC BY 4.0 works: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), `NOTICES.md` in `skills/edit/`, `translate/`, `mail/`, `present/`, `report/`.

</details>
