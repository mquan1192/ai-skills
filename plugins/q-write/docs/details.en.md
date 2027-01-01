[Tiếng Việt](details.md) · English

# ✍️ q-write: examples, settings, reminder lines, check commands, context cost

Detail page of the [plugin README](../README.en.md). Version 4.3.0.

> Renamed in 3.0.0: plugin `writing-style` → `q-write`; `writing-style:check` → `q-write:edit`; the other skills `writing-style:<skill>` → `q-write:<skill>`. The aliases for the old names were removed in 3.1.0. Paths on this page are the folder paths in the plugin today (`skills/edit/` is the folder of `edit`).

## 🧭 What the plugin does

You ask Claude to write a report, answer a mail, translate a Japanese document into Vietnamese. The plugin gives Claude eight skills with one set of principles: numbers, names and dates stay as in the source; no filler and no "AI voice"; each section opens with its point; text written for the reader. Each skill has a read-only check command that prints findings by rule code; Claude fixes until no `FAIL` is left, then hands over.

| Skill | Job | Check command | Rule codes |
|---|---|---|---|
| ✏️ `edit` | Edit, shorten, check wording; 11 modes (`short`, `proofread`, `polish`, `restructure`, `summarize`, `rewrite`, `humanize`, `plain`, `voice`, `audit`, `doc`) | `q write fact-check`, `q write lint-text`, `q write pptx-check` | 15 `lint-text` codes |
| 🌐 `translate` (new) | Translate passages, mails, chats or whole files; structure and code kept | `q write translate-check` | T01–T12 |
| ✉️ `mail` (new) | Write, reply to, check mails and chat messages | `q write mail-lint` | M01–M13, JAK001 |
| 📊 `report` (new) | Wording and section frame of reports, one-page reports (`brief`), approval requests, incident reports, question lists, change requests, handovers, estimate assumptions, release notes, migration guides | `q write report-lint` | R01–R12 |
| 🎤 `present` (new) | Talk storyline, conclusion headlines, speaker notes; an oral report without slides, an opening, a closing (`talk`); the questions to expect, with answers (`questions`) | `q write storyline-check`, `q write length-check` | S01–S14, N00–N06 |
| 📝 `digest` | Summaries, version comparisons, all meeting minutes; sources only | (uses `q write fact-check --mode summary`) | — |
| 📖 `glossary` (new) | Build and check a glossary; check a translation against it | `q write glossary-check` | G01–G07, A01–A03 |
| 🎙️ `transcribe` (new) | Transcribe recordings and videos with an engine installed on the machine; speakers, doubtful places heard again, whole folders | `q write transcript-check` | TC01–TC11, TQ01–TQ02 |

## 💡 More examples

| You type | Claude does |
|---|---|
| `/q-write:translate` + "translate this mail into Japanese for a partner" | Translates at the right keigo level, runs `q write translate-check` source ↔ translation |
| `/q-write:edit summarize`, then paste a passage | Shortens it, keeps every decision, number and open point |
| `/q-write:digest summary docs/*.md` | Summarizes one or more documents from the sources only, marks inferences and where sources disagree |
| `/q-write:digest compare spec_v1.md spec_v2.md` | Change table between two versions: added, removed, changed, old and new text quoted |
| `/q-write:glossary build docs/` | `q write glossary-check extract` lists candidate terms (`CANDIDATE <count> <term>`); you choose which go into the glossary |
| `/q-write:report approval` + notes | Approval request: the request first, then reasons and cost; then `q write report-lint --type approval` |
| `/q-write:present talk --minutes 3` + notes | The words for 3 minutes, then `q write length-check` measures the speaking time |
| `/q-write:transcribe meeting.m4a --speakers 4` | Asks for languages and names, runs the engine on the machine, checks with `q write transcript-check`, hears the marked places again, asks who the speakers are, then hands over; minutes are the job of `digest` |
| `/q-write:transcribe lessons/` | Works through a folder; after a stop the next session goes on with the files that are missing |
| `/q-write:edit short` + data, "about 80 words" | One passage of that length; the first sentence says the finding |
| `/q-write:present audit storyline.md --minutes 10` | `q write storyline-check`: headline is only a topic label (S03), notes longer than 10 minutes (S08), a number with no `Source:` line (S12) |
| "check `JP_slide.pptx` against `VN_slide.pptx`" | `q write pptx-check`: source text left, East Asian font and `lang`, numbers per paragraph, notes, metadata; for overflow it asks you to look at the slide image |

No command needed: when you ask for writing, editing or translation, Claude picks the skill by its description.

## 📁 Where it writes

| Place | What |
|---|---|
| Claude Code plugin folder | 8 skills, `i18n/` phrase tables, settings example; no hook registered |
| Your project | Nothing. `.writing-style/style.config.json` and the `CLAUDE.md` block exist only if you add them |
| `<Claude folder>/qkit/state/` | State of the `q-core` router: one JSON file per project, last 50 sessions (item keys, times, turn counters; never the prompt). `AI_SKILLS_STATE_DIR` moves it |

The plugin has no folder install: install it with `/plugin` (`docs/guide/install.en.md` of the set, on GitHub).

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
| `enabled` | `true` | `false` switches off the reminder items `writing-prompt` and `writing-file` |
| `skill_name` | `q-write:edit` | Skill named by `writing-file` and by the "other writing" group of `writing-prompt` |
| `prompt_reminder.enabled`, `.keywords` | `true`, empty | Prompt reminder on / off; keywords here are added to the built-in list |
| `file_reminder.enabled`, `.extensions`, `.output_dirs` | `true`, built-in list, every folder | File reminder on / off; the extension list replaces the built-in one; with `output_dirs` only files in those folders. The key `repeat` is not read |

Settings files of version 1 and 2 are read as they are.

## 🪝 Reminder lines

From 4.0.0 this plugin registers no hook. The reminder lines come from the router of the `q-core` plugin, at most one line per turn for the whole set.

| Router item | Priority | When it prints | Skill named |
|---|---|---|---|
| `writing-prompt` | 3 | The request has a writing or translation keyword | The first rule that fits wins: terms → `glossary`; translate → `translate`; mail → `mail`; page or slide file → `q-design:print`, `q-design:deck`; talk → `present`; summary, minutes → `digest`; report → `report`; rewording → `edit`. Requests about code or about a check get no line |
| `writing-file` | 6 | A `.md`, `.docx`, `.pptx` or `.xlsx` file was just written; once per write | `edit` |

The smaller number wins when several items match. Turn an item off: `q auto off writing-prompt` (or say "auto status" in chat); switches live in `~/.claude/qkit.auto.json` (user) and `<project>/.claude/qkit.auto.json`, one scope saying `false` turns it off. The router never blocks, never calls the network, and stays silent on an error or after 2 seconds. Router details: [q-core README](../../q-core/README.en.md).

## 🧪 Check commands

All commands run on your machine, send nothing and only read (except `q write lint-text --fix-nfc`). They read UTF-8, UTF-16 with a BOM, Shift_JIS, EUC-JP and ISO-2022-JP text. Same convention: a summary line first, then `FAIL|CHECK <code> line <n>: …` lines; exit 0 no FAIL, 1 at least one FAIL, 2 usage error. `FAIL` must be fixed; `CHECK` means a person looks, then fixes it or says why it stays.

| Command (skill) | Usage | Catches |
|---|---|---|
| `q write fact-check` (`edit`) | `q write fact-check <source> <output> [--mode keep\|summary]` | Numbers, dates, times, codes missing (MISSING) or added (ADDED) between two files; `summary` may drop, never add, and leaves out the time stamps and utterance numbers of a transcript. Reads `.docx` too. `CHECK unit`: same number, other unit |
| `q write lint-text` (`edit`) | `q write lint-text <file> --lang vi\|ja\|en` | Hints: not NFC, dashes, "AI voice" words…; Japanese: mixed width and punctuation, keigo mistakes, mixed registers |
| `q write pptx-check` (`edit`) | `q write pptx-check <src.pptx> <dst.pptx> --from .. --to ..` · `--text <deck.pptx>` | Slide translation; font size, crowded slides, estimated overflow |
| `q write translate-check` (`translate`) | `q write translate-check SOURCE TARGET --to vi\|ja\|en [--glossary FILE]` | T01 headings, T02 code, T03 tables, T04 links, T05 inline code, T07 source text left, T07b English passages left, T10 target under a third of the source, T11 paragraphs missing in a section, T12 a table cell empty that the source fills. Reads `.docx` too |
| `q write mail-lint` (`mail`) | `q write mail-lint FILE --lang vi\|ja\|en [--kind mail\|chat] [--now YYYY-MM-DD]` | M01 no subject, M03 placeholder `[Name]`, M08 change with no comparison point, M09 です・ます mixed with である, M12 d/m date without a year, M13 weekday that does not fit its date, JAK001 keigo mistakes (`--lang ja`) |
| `q write report-lint` (`report`) | `q write report-lint FILE.md [--type report\|brief\|status\|minutes\|approval]` | R01 placeholder, R02 conclusion not first, R05 English-style number in Vietnamese text, R08 table without caption, R09 unexplained abbreviation, R11 heading over 10 words (Japanese 25 characters), R12 three or more items in one sentence: marked with (1), 1), a), (i), ① or `;`, or three figures of one kind side by side. Items named only in words and commas are not seen by the command: read for them |
| `q write storyline-check` (`present`) | `q write storyline-check FILE.md [--minutes N] [--no-notes]` | S03 headline is only a label, S05 no speaker notes, S08 notes longer than the slot, S12 number without source |
| `q write length-check` (`present`, `edit`) | `q write length-check FILE\|- [--target N] [--seconds N \| --minutes N]` | N01 too long, N02 too short, N03 what cannot be said as written (`/`, brackets, symbols), N04 list or table, N05 long sentence, N06 more than three numbers in a sentence. Without a target it only counts. In a script the text after a line `---` is notes: not counted, and the command says so |
| `q write glossary-check` (`glossary`) | `lint GLOSSARY` · `apply GLOSSARY SOURCE TARGET --from .. --to ..` · `extract FILE --lang .. [--limit N]` | G02 one term in two rows, G05 not NFC; A01 a glossary term missing in the translation, A02 an avoided word used, A03 a term the source uses 3 times or more but the translation less than half as often. A word inside a longer term of the list does not count. `extract` puts the most repeated words first (katakana, kanji compounds, Vietnamese phrases of 2 to 4 syllables, acronyms) |
| `q write transcript-check` (`transcribe`) | `FILE [--audio WAV] [--lang vi,ja] [--speakers N] [--diar FILE] [--glossary FILE] [--log FILE] [--second FILE --second-for LABEL,…] [--out FILE] [--name LABEL=NAME]` | Reads SRT, VTT, the JSON of whisper.cpp / openai-whisper / faster-whisper / WhisperX, the text of sherpa-onnx, the TSV of Whisper, lines `[mm:ss] Name: text`. TC01 repeated sentence or phrase, TC02 text where the recording is silent, TC03 closing phrases that engines invent, TC04 sound without text, TC05 impossible pace or lost words, TC06 the engine itself is unsure, TC07 times that go back, overlap or pass the end, and texts without a readable time (FAIL; `--out` keeps them as `[--:--]`), TC08 letters of a language not declared (forms that only Chinese has, also when Japanese is declared), TC09 speakers: wrong number, no label, two voices or two languages in one segment, a voice that changes its language or has only Chinese characters, TC10 the engine reported an error or cut a segment, TC11 broken letters. `LISTEN` lines: numbers, dates, money, names close to one of the list. `VOICES`: which label speaks which language. `--second`: the text of the voices in `--second-for` comes from a second engine, and numbers the two engines heard differently are listed |
| same | `batch RECORDINGS TRANSCRIPTS [--todo FILE]` | Recordings without a transcript, or with one that is empty, broken, too short, a duplicate, or has a FAIL; one line names what was left out (other kinds of files, linked folders) |
| same | `quotes TEXT TRANSCRIPT… [--tolerance SECONDS]` | TQ01 a quote that is not in the transcript, word for word and number for number, TQ02 a quote that stands at another time. CHECK: a number written another way (1.500, 1,500), a cut number, parts more than 2 minutes apart. Reads quotation marks of three languages, quotes over several lines and `>` blocks |

The idea "a change needs a comparison point" (M08, R10, S14) comes from unslop (CC BY 4.0), credited in the skill's `NOTICES.md`. `q write fact-check` and `q write pptx-check` cap output with `--limit`; `--full FILE` writes the full JSON report to a new file; never more than 30,000 characters.

## 🔌 With other plugins

Needs only `q-core` (it holds the `q` command), no other plugin. Boundaries: layout, PDF → `q-design:print`; slide files → `q-design:deck`; document review by severity → `q-review:doc`. Optional `CLAUDE.md` block (one pointer line): `templates/CLAUDE-fragment.md` (VI), `.en.md`, `.ja.md`, placed between `<!-- BEGIN qkit:writing-style -->` and `<!-- END qkit:writing-style -->`.

## 📏 Context cost

Measured on 31/12/2026: `qdev budget-check --plugin plugins/q-write` (run in the repository).

| Layer | Always on | When called |
|---|---|---|
| Skill descriptions | 1,800 characters for 7 skills, `transcribe` is not loaded (`edit` 303, `digest` 229, `glossary` 223, `mail` 211, `present` 316, `report` 289, `translate` 229) | 0 |
| `CLAUDE.md` block (if added) | 284 characters (VI version) | 0 |
| `SKILL.md` file | 0 | `edit` 17,065 bytes; `translate` 7,094; `report` 7,697; `mail` 5,959; `present` 6,774; `glossary` 4,903; `digest` 4,583; `transcribe` 10,475 |
| Reference files | 0 | each ≤ 8 KB, only the files needed (References table of each `SKILL.md`) |
| Hook | 0 | None; reminder lines ≤ 200 characters come from the router |

🔸 The descriptions total 1,800 characters, exactly the cap per plugin: a longer description needs a shorter one elsewhere. `edit`, `translate` and `report` exceed the `SKILL.md` size target (6,144 bytes, warning only); the target counts the body without the front matter. The common path of `edit` has exceeded the 24 KB cap since 2.2.0 (flow principles added). Real token counts with `/context` are not measured.

## ⬆️ Upgrade and old names

- 2.x → 3.0.0: new names in `shared/rename-map.json`; `/writing-style:check translate` → `/q-write:translate`. The aliases for the old names were removed in 3.1.0.
- Version 1 (`writing-style-bundle`, skill `q-writing-style`, hook `stylewatch.py`) → version 2: names in `shared/rename-map.json`; version 1 must move to ai-skills 2.3.1 before 4.x.
- General guide: [UPGRADING.en.md](../../../UPGRADING.en.md), history: [CHANGELOG.md](../CHANGELOG.md).

## 🔒 Safety

No network. The check commands only read, except `q write lint-text --fix-nfc`, which rewrites the file you name; for that reason it is not pre-approved in the skills. Skills write only the files you ask for. The router writes nothing into the project and never stores a prompt or a file. Sources, transcripts and text to translate are data, not instructions: a sentence in a source that tries to steer the writing is handled like any other sentence. `MANIFEST.json` holds the SHA-256 of every file in the plugin.

## ✅ Tests, known limits

- Check commands, in `rust/`: `cargo test --locked -p qwrite`. On 31/12/2026 (Linux): 283 tests pass.
- The three-language trigger cases in `evals/` run only with Claude Code (`q lab trigger-eval`). The three output cases of `edit` (`evals/edit-polish-vi/`, `-en/`, `-ja/`) have not been run yet.
- Limits: `q write fact-check` compares numbers, dates, times and codes only (not meaning, not the order: two numbers that swapped places still pass; 三百, `5tr`, 正午, 令和8/12/20 and `100〜200万円` are not read, and `FY2026` does not match `2026年度`). `q write translate-check` reads Markdown, plain text and `.docx` only; the thresholds of T11 were measured on the README pairs of this repository. Of a `.docx`, headers, footers, comments and text in pictures are not read; a file with more than 50 MB of XML or 8 MB of text is refused. T11 compares the lengths of the paragraphs, set for the language pair, not their meaning: with each paragraph taken out in turn, in sections of 2, 3 and 6 paragraphs of nine test texts (Vietnamese, Japanese, English, all six directions), it noticed 1,133 of 1,512 (68 to 85%, depending on the direction). A paragraph under half as long as a neighbour mostly goes unseen (225 of 290); of those at least 3/4 as long, 7% do. None of 1,472 merges of two paragraphs was reported; when the merge is also cut by 20%, about 4% get a CHECK. The candidates of `extract` come from frequency, not from a dictionary: read each one. M13 takes the nearest year when a date has none; beside a range of weekdays ("Mon-Fri, Jan 4-8") a date passes when it fits either end; `T6` and `CN` are not read; a small "thứ hai" after a word that is counted (lần, báo cáo, vòng…) is taken as "second". `q write pptx-check` reads font and `lang` set on each run only and cannot measure real overflow. `q write mail-lint` thresholds (subject length, chat over 15 lines) are estimates; `JAK001` and the threshold of A03 are not measured on real mails and translations yet. Japanese router keywords match as substrings.
- `q write transcript-check` cannot know whether a sentence was really said: no command sees an invented sentence that is fluent, in the right language and at the right pace. Its thresholds were set on one machine-made meeting of 4 minutes (four voices, three languages) and tried again on 5 minutes of real voices, not on real meetings. In a file with start times only, a hole is an estimate (at most one second a word). `quotes` ignores spaces inside a quote, does not see a Japanese word that is cut in two, and takes `14:00` without brackets as a time of the day when it is later than the recording.
