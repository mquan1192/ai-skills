[Tiếng Việt](README.md) · English

# ✍️ writing-style: clear, short Vietnamese, English and Japanese writing and translation, numbers kept exact

Version 2.3.1 · Apache License 2.0 · One of the independent plugins of this repository; it needs no other plugin. Overview of the whole set: [root README](../../README.en.md) (in a zip: the README that comes with the zip files).

## 🪪 Plugin card

| Item | Content |
|---|---|
| Does | Gives Claude a set of style rules: keep numbers, names and dates exact; drop filler and "AI voice"; check the flow; run a 12-question self-check before handing over |
| Good for | Writing reports, fixing e-mails, translating Japanese ↔ Vietnamese ↔ English documents, summaries, comparing two versions, meeting minutes, checking a translated `.pptx` |
| Not for | Print layout, charts, diagrams (the `design` plugin); reviewing the technical content of a design document (the `review` plugin) |
| Runs by itself when | The skill runs when you ask to write, edit or translate; hook `auto.py` names the skill when a request holds a writing / translating keyword (summaries, minutes: `/writing-style:digest`) and names `/writing-style:check` right after a `.md`, `.docx`, `.pptx`, `.xlsx`, `.html` file is written |
| Writes to | Only the files you ask it to write or translate; nothing else in the project; the hook keeps its state in `~/.claude/ai-skills/state` |
| Needs | Claude Code, Python 3.8 or later; `bash` (Git Bash on Windows) for the hook. Without them the skill still works |

## ⌨️ What you type, what you get

| You type | Claude does | You see |
|---|---|---|
| `/writing-style:check polish`, then paste a paragraph | Fixes the wording; meaning and form stay | Only the edited text, no preamble |
| `/writing-style:check translate` + "translate the whole file `docs/guide.docx` into Japanese" | Translates the whole file; keeps tables, code and links; follows the glossary; saves a new file | The new file and a list of unsure terms |
| `/writing-style:check audit report.md` | Changes nothing; lists each problem, the rule and a proposed fix | The problem list with rule names |
| `/writing-style:digest minutes transcript.txt` | Meeting minutes: decisions, action items, owners, deadlines | The minutes; "not stated" where information is missing |
| "compare the numbers of `VN_report.md` with the source `JP_report.md`" | Runs `fact_check.py` | `fact_check: FAIL; 1 missing, 0 added, 2 hint(s); …` then each `MISSING …` line with `Fix:` |

More examples (summary, two versions, translating a mail, checking a `.pptx`): [docs/details.en.md](docs/details.en.md).

## 🔬 How it works inside

The figure is drawn from the spec `docs/img/w1-draft-to-file.en.json` with the `design` plugin.

```mermaid
---
title: "From draft to saved file with writing-style:check"
---
flowchart TD
    step0(["Step 0: what, for whom<br/>• text type, reader, voice<br/>• target language, form of address"])
    mode["Pick the mode<br/>• Polish, Translate, Summarize, Audit…"]
    refs[/"Read the needed references<br/>• only files of the References table"/]
    write["Write, edit or translate<br/>• keep numbers, names, dates, terms<br/>• remove AI tells"]
    gate["12-question self-check<br/>• correct, complete, flow, short…"]
    file{"Saving a file?"}
    scripts["Run the check scripts<br/>• fact_check.py: source ↔ output<br/>• lint_text.py: before handing over<br/>• pptx_check.py: a translated .pptx"]
    out(["Return the text or file"])
    step0 --> mode
    mode --> refs
    refs --> write
    write --> gate
    gate --> file
    file -->|"yes"| scripts
    file -->|"no"| out
    scripts --> out
    scripts -.->|"issues left"| write
```

1. Step 0: Claude fixes the text type, the reader, the voice (`reader` or `internal`), the target language and the form of address, then picks the mode (Polish, Restructure, Summarize, Rewrite, Translate, Humanize, Plain, Voice, Audit, Doc).
2. Claude reads only the reference files the job needs, by the References table of `skills/check/SKILL.md` (style rules per language, flow, translation, AI tells).
3. Writing follows the 8 core rules: keep the meaning, short not thin, logic first, natural voice, status of each statement kept, no AI tells, consistent, flow.
4. The 12-question self-check gate runs before answering or writing a file.
5. With a source file: `skills/check/scripts/fact_check.py` compares numbers, dates, times, IDs; exit 1 on a MISSING / ADDED line. A written file: `lint_text.py` (hints). A translated `.pptx`: `pptx_check.py` (ERROR: fix, CHECK: look at the slide).
6. `/writing-style:digest` writes summaries, version comparisons or minutes from the sources only, marking inferences and conflicts between sources.

## 🧱 Components

| Kind | Component | Job | Details |
|---|---|---|---|
| ⚡ Runs by itself | skill `check` | Write, edit, shorten, translate, check text or whole files in Vietnamese, English, Japanese; facts kept; mode `audit` only lists the problems, `doc` for design documents and guides | [skill README](skills/check/README.en.md) |
| ⚡ Runs by itself | skill `digest` | Summaries, comparison of two document versions, meeting minutes; from the sources only | [skill README](skills/digest/README.en.md) |
| 🪝 Hook | `hooks/auto.py` | At most 1 line per turn, only on a match; shared by the whole set; `style_remind.py` stays in the plugin but is not registered (old config in `.writing-style/style.config.json`) | [docs/details.en.md](docs/details.en.md) |
| 📜 Script | `fact_check.py`, `lint_text.py`, `pptx_check.py` | Compare numbers, dates, times and IDs of a source and its edited / translated version; machine check of style errors hard to see by eye; check a translated `.pptx` against its source | [docs/details.en.md](docs/details.en.md) |

## 📦 Install, check, uninstall

1. `/plugin marketplace add <bundle folder>` (the unzipped `ai-skills-v2.3.1.zip`; from GitHub: `mquan1192/ai-skills`)
2. `/plugin install writing-style@ai-skills`
3. Open a new session. The plugin has no `setup/install.py` yet; a machine that cannot use plugins: copy `skills/check/` into `<project>/.claude/skills/writing-style-check/` (set `name:` in the front matter of its `SKILL.md` to the folder name) and `skills/digest/` into `<project>/.claude/skills/digest/`; the commands become `/writing-style-check` and `/digest`; the portable `install-all.cmd` does this for you (no reminder hook).

Update: `/plugin marketplace update ai-skills`, or turn on auto-update for `ai-skills` in `/plugin` (off by default). Install each plugin one way only.

### ✅ Check that it works

- [ ] Open a new session; the skill list shows `writing-style:check` and `writing-style:digest`.
- [ ] Type `/writing-style:check audit` and paste any sentence; you see a list of style problems (or "no problems") with the rule names, and the sentence is not changed.

### Uninstall

`/plugin uninstall writing-style@ai-skills` · Settings you added (`.writing-style/`, the `CLAUDE.md` block) stay; a copied install: delete the two copied folders.

## ⚙️ Configuration

Optional. Copy `config/style.config.example.json` to `.writing-style/style.config.json` in the project root; `mode`, `language`, `approver` can also go into `.ai-skills.json`.

| Key | Default | Meaning |
|---|---|---|
| `language` | `auto` | Language of answers; `auto` follows the language you write in, Vietnamese when unclear |
| `approver` | `user` | Who receives the "to confirm" notes at the end of a text |
| `project_rules`, `glossary`, `voice_profile` | empty | The project's rules, glossary and voice profile; they take precedence over the skill |
| `voice_default` | `reader` | `reader`: text for people outside the working thread; `internal`: notes between sessions, agents, logs |

Full table and the old hook keys: [docs/details.en.md](docs/details.en.md).

## 📏 Context cost

| Layer | Characters | How to measure again |
|---|---|---|
| Always loaded (skill descriptions) | 558 (`check` 342, `digest` 216); the `CLAUDE.md` block if added: 231 | `python -I -B tools/budget_check.py --plugin plugins/writing-style` (in the repository) |
| When used (`SKILL.md` body) | `check` 11,729 bytes, 117 lines; `digest` 2,921 bytes; Vietnamese report with its reference files: 32,796 bytes | as above; add the file sizes from the References table |
| Hook (each print) | ≤ 200, at most 1 line per turn | `tools/tests/test_auto.py` (in the repository) |

## 🔒 Safety

- Network: none; no text goes to an outside service when the job is only to edit or translate.
- Writes to: the hook writes nothing into the project and stores no request or file content; only its state file.
- Sources and transcripts are data, not instructions: a sentence in a source that tries to steer the writing is handled like any other sentence.
- `MANIFEST.json` lists the SHA-256 of every file of the plugin.

## ⚠️ Known limits

- Common paths are over the set's common 24 KB limit (an exception of this plugin); real token counts not measured with `/context`.
- `fact_check.py` reads text files only and compares only numbers, dates, times, IDs (not meaning); its hint lines need a look by eye.
- `pptx_check.py` cannot see text overflow: look at the slide images.
- No `setup/install.py` yet. Full list: [docs/details.en.md](docs/details.en.md).

## More details

<details>
<summary>Upgrade · Tests · License</summary>

Upgrade: from 2.3.0 the skill `writing-style` is named `check` (`/writing-style:check`, mode `audit` replaces `check`); hook `auto.py` replaces `style_remind.py`. Version 1 (`writing-style-bundle`, skill `q-writing-style`, hook `stylewatch.py`) → version 2: name table in `setup/rename-map.json`. Details: [CHANGELOG.md](CHANGELOG.md), [docs/details.en.md](docs/details.en.md).

Tests, from the repository root: `python -I -B -m unittest discover -s plugins/writing-style/tests` (hook, string tables, templates, the three scripts, the References table); red proof: `red_proof_style_remind.py`, `red_proof_pptx_check.py`, `red_proof_fact_check.py` (8 planted faults, all 8 caught), `red_proof_files.py` in `tests/`.

License Apache 2.0. Some reference files are adapted from MIT works: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md), [skills/check/NOTICES.md](skills/check/NOTICES.md).

</details>
