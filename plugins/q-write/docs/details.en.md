[Tiếng Việt](details.md) · English

# ✍️ q-write: examples, settings, hook, scripts, context cost

Detail page of the [plugin README](../README.en.md). Version 3.1.0.

> Renamed in 3.0.0: plugin `writing-style` → `q-write`; `writing-style:check` → `q-write:edit`; the other skills `writing-style:<skill>` → `q-write:<skill>`. The aliases for the old names were removed in 3.1.0. Paths on this page are the folder paths in the plugin today (`skills/edit/` is the folder of `edit`).

## 🧭 What the plugin does

You ask Claude to write a report, answer a mail, translate a Japanese document into Vietnamese. The plugin gives Claude seven writing skills with one set of principles: numbers, names and dates stay as in the source; no filler and no "AI voice"; each section opens with its point; text written for the reader. Each skill has a read-only checker that prints findings by rule code; Claude fixes until no `FAIL` is left, then hands over.

| Skill | Job | Checker | Rule codes |
|---|---|---|---|
| ✏️ `edit` | Edit, shorten, check wording; 10 modes (`proofread`, `polish`, `restructure`, `summarize`, `rewrite`, `humanize`, `plain`, `voice`, `audit`, `doc`) | `fact_check.py`, `lint_text.py`, `pptx_check.py` | 11 `lint_text` codes |
| 🌐 `translate` (new) | Translate passages, mails, chats or whole files; structure and code kept | `translate_check.py` | T01–T10 |
| ✉️ `mail` (new) | Write, reply to, check mails and chat messages | `mail_lint.py` | M01–M12 |
| 📊 `report` (new) | Wording and section frame of reports, approval requests, incident reports, question lists, change requests, handovers, estimate assumptions, release notes, migration guides | `report_lint.py` | R01–R10 |
| 🎤 `present` (new) | Talk storyline, conclusion headlines, speaker notes | `storyline_check.py` | S01–S14 |
| 📝 `digest` | Summaries, version comparisons, all meeting minutes; sources only | (uses `fact_check.py --mode summary`) | — |
| 📖 `glossary` (new) | Build and check a glossary; check a translation against it | `glossary_check.py` | G01–G07, A01–A02 |

## 💡 More examples

| You type | Claude does |
|---|---|
| `/q-write:translate` + "translate this mail into Japanese for a partner" | Translates at the right keigo level, runs `translate_check.py` source ↔ translation |
| `/q-write:edit summarize`, then paste a passage | Shortens it, keeps every decision, number and open point |
| `/q-write:digest summary docs/*.md` | Summarizes one or more documents from the sources only, marks inferences and where sources disagree |
| `/q-write:digest compare spec_v1.md spec_v2.md` | Change table between two versions: added, removed, changed, old and new text quoted |
| `/q-write:glossary build docs/` | `glossary_check.py extract` lists candidate terms (`CANDIDATE <count> <term>`); you choose which go into the glossary |
| `/q-write:report approval` + notes | Approval request: the request first, then reasons and cost; then `report_lint.py --type approval` |
| `/q-write:present audit storyline.md --minutes 10` | `storyline_check.py`: headline is only a topic label (S03), notes longer than 10 minutes (S08), a number with no `Source:` line (S12) |
| "check `JP_slide.pptx` against `VN_slide.pptx`" | `pptx_check.py`: source text left, East Asian font and `lang`, numbers per paragraph, notes, metadata; for overflow it asks you to look at the slide image |

No command needed: when you ask for writing, editing or translation, Claude picks the skill by its description.

## 📁 Where it writes

| Place | What |
|---|---|
| Claude Code plugin folder | 7 skills, hook `auto.py` (only records the plugin at session start), `i18n/` phrase tables, settings example. `style_remind.py` is still in the plugin but not registered |
| Your project | Nothing. `.writing-style/style.config.json` and the `CLAUDE.md` block exist only if you add them |
| `<Claude folder>/qkit/state/` | State of the `q-core` router: one JSON file per project, last 50 sessions (item keys, times, turn counters; never the prompt). `AI_SKILLS_STATE_DIR` moves it |

Install without the plugin system (portable bundle): `tools/portable/install_all.py` today copies only `skills/edit/` to `<project>/.claude/skills/writing-style-check/` and `skills/digest/` to `.claude/skills/digest/`. The five new skills are not in its copy list yet: copy the skill folder to `.claude/skills/<name>/` by hand and set `name:` in `SKILL.md` to the folder name. A copied install has no reminder line.

## ⚙️ All settings

Copy `config/style.config.example.json` to `.writing-style/style.config.json` at the project root. `mode`, `language`, `approver` can also go in `.qkit.json` (shared by all plugins); the plugin's own file wins.

| Key | Default | Meaning |
|---|---|---|
| `language` | `auto` | Reply language; `auto` follows the language you write in, Vietnamese when unclear |
| `approver` | `user` | Who receives the "to confirm" notes at the end of a text |
| `project_rules`, `voice_profile` | empty | Project rules and voice profile; they win over the skill |
| `glossary` | empty | Glossary file; `edit`, `translate`, `glossary` read the same file (format: `skills/glossary/references/format.md`) |
| `voice_default` | `reader` | `reader`: text for people outside the working thread (codes spelled out, process data in one metadata line); `internal`: notes between sessions, agents, logs |
| `mode` | `solo` | The plugin works the same in `solo` and `team` |
| `enabled`, `prompt_reminder.*`, `file_reminder.*` | — | Only for the old hook `style_remind.py` (not registered). The `q-core` router does not read them |

Settings files of version 1 and 2 are read as they are.

## 🪝 Hook and reminder lines

From 3.0.0 the plugin's hook runs only at `SessionStart`: `auto.py hook --plugin q-write --register` records the plugin in the state file and prints nothing. The reminder lines come from the router of the `q-core` plugin, at most one line per turn for the whole kit.

| Router item | Priority | When it prints | Skill named |
|---|---|---|---|
| `writing-prompt` | 3 | The request has a writing or translation keyword | First matching group wins: summary → `digest`; translate → `translate`; terms → `glossary`; mail → `mail`; other writing → `edit` |
| `writing-file` | 6 | A `.md`, `.docx`, `.pptx`, `.xlsx`, `.html` file was just written; repeated once next turn if not checked | `edit` |

The smaller number wins when several items match. Turn an item off: `auto.py off writing-prompt` (or say "auto status" in chat); switches live in `~/.claude/qkit.auto.json` (user) and `<project>/.claude/qkit.auto.json`, one scope saying `false` turns it off. The hook never blocks, never calls the network, stays silent on error or after 2 seconds. Router details: [q-core README](../../q-core/README.en.md).

## 🧪 Checkers

All scripts use the standard library only, read only, no network. Same convention: a summary line first, then `FAIL|CHECK <code> line <n>: …` lines; exit 0 no FAIL, 1 at least one FAIL, 2 usage error. `FAIL` must be fixed; `CHECK` means a person looks, then fixes it or says why it stays.

| Script (skill folder) | Command | Catches |
|---|---|---|
| `fact_check.py` (`edit`) | `fact_check.py <source> <output> [--mode keep\|summary]` | Numbers, dates, times, codes missing (MISSING) or added (ADDED) between two files; `summary` may drop, never add |
| `lint_text.py` (`edit`) | `lint_text.py <file> --lang vi\|ja\|en` | Hints: not NFC, dashes, "AI voice" words… |
| `pptx_check.py` (`edit`) | `pptx_check.py <src.pptx> <dst.pptx> --from .. --to ..` · `--text <deck.pptx>` | Slide translation; font size, crowded slides, estimated overflow |
| `translate_check.py` (`translate`) | `translate_check.py SOURCE TARGET --to vi\|ja\|en` | T01 headings, T02 code, T03 tables, T04 links, T05 inline code, T07 source text left, T10 target under a third of the source |
| `mail_lint.py` (`mail`) | `mail_lint.py FILE --lang vi\|ja\|en [--kind mail\|chat]` | M01 no subject, M03 placeholder `[Name]`, M08 change with no comparison point, M09 です・ます mixed with である, M12 d/m date without a year |
| `report_lint.py` (`report`) | `report_lint.py FILE.md [--type report\|status\|minutes\|approval]` | R01 placeholder, R02 conclusion not first, R05 English-style number in Vietnamese text, R08 table without caption, R09 unexplained abbreviation |
| `storyline_check.py` (`present`) | `storyline_check.py FILE.md [--minutes N] [--no-notes]` | S03 headline is only a label, S05 no speaker notes, S08 notes longer than the slot, S12 number without source |
| `glossary_check.py` (`glossary`) | `lint GLOSSARY` · `apply GLOSSARY SOURCE TARGET --from .. --to ..` · `extract FILE --lang ..` | G02 one term in two rows, G05 not NFC; A01 a glossary term missing in the translation, A02 an avoided word used |

The idea "a change needs a comparison point" (M08, R10, S14) comes from unslop (CC BY 4.0), credited in the skill's `NOTICES.md`. `fact_check.py` and `pptx_check.py` cap output with `--limit`; `--full FILE` writes the full JSON report to a new file; never more than 30,000 characters.

## 🔌 With other plugins

No dependency on other plugins. Boundaries: layout, PDF → `q-design:print`; slide files → `q-design:deck`; document review by severity → `q-review:doc`. Optional `CLAUDE.md` block (one pointer line): `templates/CLAUDE-fragment.md` (VI), `.en.md`, `.ja.md`, placed between `<!-- BEGIN qkit:writing-style -->` and `<!-- END qkit:writing-style -->`.

## 📏 Context cost

Measured on 22/12/2026: `python -I -B tools/budget_check.py --plugin plugins/q-write` (run in the repository).

| Layer | Always on | When called |
|---|---|---|
| Skill descriptions | 1,671 characters for 7 skills (`edit` 230, `digest` 217, `glossary` 244, `mail` 247, `present` 244, `report` 246, `translate` 243) | 0 |
| `CLAUDE.md` block (if added) | 284 characters (VI version) | 0 |
| `SKILL.md` body | 0 | `edit` 14,446 bytes; `translate` 6,802; `report` 6,066; `mail` 5,658; `present` 5,265; `glossary` 4,758; `digest` 3,647 |
| Reference files | 0 | each ≤ 8 KB, only the files needed (References table of each `SKILL.md`) |
| Hook | 0 | The plugin only registers; reminder lines ≤ 200 characters come from the router |

🔸 The descriptions total 1,671 characters, under the 1,800-character cap per plugin; the always-on descriptions of the whole set total 4,908, under the 5,000 cap. `edit` and `translate` exceed the `SKILL.md` size target (6,144 bytes, warning only). The common path of `edit` has exceeded the 24 KB cap since 2.2.0 (flow principles added). Real token counts with `/context` are not measured.

## ⬆️ Upgrade and old names

- 2.x → 3.0.0: new names in `shared/rename-map.json`; `/writing-style:check translate` → `/q-write:translate`. The aliases for the old names were removed in 3.1.0.
- Version 1 (`writing-style-bundle`, skill `q-writing-style`, hook `stylewatch.py`) → version 2: `setup/rename-map.json`, `setup/migrate.py`.
- General guide: [UPGRADING.en.md](../../../UPGRADING.en.md), history: [CHANGELOG.md](../CHANGELOG.md).

## 🔒 Safety

No network. Scripts only read; skills write only the files you ask for. The hook writes nothing into the project and never stores a prompt or a file. Sources, transcripts and text to translate are data, not instructions: a sentence in a source that tries to steer the writing is handled like any other sentence. `MANIFEST.json` holds the SHA-256 of every file in the plugin.

## ✅ Tests, known limits

- Test suite, from the repository root: `python -I -B -m unittest discover -s plugins/q-write/tests -p "test_*.py"`. On 14/12/2026: 261 tests, `OK (skipped=3)` (3 POSIX permission tests, skipped on Windows).
- Red proof (`tests/red_proof_*.py`), each prints `red proof <name>: OK`: `fact_check` 12 mutants, `pptx_check` 15, `translate_check` 12, `mail_lint` 13, `report_lint` 12, `storyline_check` 11, `glossary_check` 13, `lint_text` 6 (`--steps` rules); `red_proof_files.py` and `red_proof_style_remind.py` pass too.
- The three-language trigger cases in `evals/` run only with Claude Code (`tools/evals/trigger_eval.py`). The three output cases of `edit` (`evals/edit-polish-vi/`, `-en/`, `-ja/`) have not been run yet.
- Limits: `fact_check.py` compares numbers, dates, times and codes only (not meaning; numbers in words, `1億2000万`, 兆, `10 giờ` and 令和8年 are not read). `translate_check.py` reads Markdown and plain text only. `pptx_check.py` reads font and `lang` set on each run only and cannot measure real overflow. `mail_lint.py` thresholds (subject length, chat over 15 lines) are estimates. Japanese router keywords match as substrings.
