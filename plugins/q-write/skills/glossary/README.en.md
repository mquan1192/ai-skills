[Tiếng Việt](README.md) · English

# glossary: term lists for writing and translation

Plugin `q-write` · since version 3.0.1 · invoked by the model or typed by the user · works the same in `solo` and
`multi`

## 1. What the skill does, when to use it

`glossary` builds, updates and checks the project's Vietnamese, Japanese and English term list (the file the key
`glossary` of `.writing-style/style.config.json` names): one term per concept, kept words, words to avoid. It finds
candidate terms in documents and checks translations against the list; the user makes the final choice of a term.

**Use it** to build a new term list, add or change a term, check the list file, or check that a translation uses the
right terms. Examples (from `evals/glossary.triggers.json`):

- "Lập bảng thuật ngữ Nhật – Việt – Anh từ bộ tài liệu đặc tả này."
- "Check that this translation uses the terms in our glossary.md."
- "この仕様書から用語集の候補を抜き出してください。"

| Install | Command |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:glossary build \| update \| lint \| apply [file]` |

## 2. How it works

1. Find the glossary file; none yet: propose `glossary.md` and its columns (`format.md`).
2. Find candidates with `extract`, read them in context, choose one term per concept by `terms.md`.
3. Mark kept terms (`=`) and avoided variants (`avoid`); a change to a term in use lists the files it affects and asks.
4. Run `q write glossary-check lint`; hand over the changed rows and the questions for the user.

## 3. Machine checks

`q write glossary-check` (local, writes nothing) has three commands: `lint` checks the
list file (G01–G07: columns, one term in two rows, synonyms, empty cells, NFC, malformed `avoid`, spaces); `apply` checks
a translation (rule A01 target term missing, A02 avoided word used, A03 a term the source uses 3 times or more but the translation less than half as often); `extract` lists repeated candidates (katakana,
kanji compounds, Vietnamese phrases of 2 to 4 syllables, acronyms, CamelCase, capitalised runs), most frequent first, 30 at
most (`--limit`).

## 4. Tests

- `cargo test --locked -p qwrite --test glossary_check` (in `rust/`): each rule of the command.
