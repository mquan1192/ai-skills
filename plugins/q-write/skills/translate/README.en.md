[Tiếng Việt](README.md) · English

# translate: Vietnamese, Japanese, English translation

Plugin `q-write` · since version 3.0.1 (before: the Translate mode of `check`) · invoked by the model or typed by
the user · works the same in `solo` and `team`

## 1. What the skill does, when to use it

`translate` translates passages, mails, chat messages or whole files between Vietnamese, Japanese and English: meaning,
certainty, politeness and glossary terms kept; structure, code and links unchanged. Editing the source wording belongs to
`edit`; writing a new mail to `mail`; building a term list to `glossary`.

**Use it** to translate a passage, a mail or a file, or to review an existing translation. Examples (from
`evals/translate.triggers.json`):

- "Dịch cả file docs/huong-dan-cai-dat.docx sang tiếng Nhật, giữ nguyên các bảng và câu lệnh."
- "Translate this README intro into Japanese, natural tone, keep the technical terms in English."
- "このリリースノートを英語に翻訳してください。"

| Install | Command |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:translate passage \| file \| review [text or file] --to vi\|ja\|en` |

## 2. How it works

1. Fix the source and target language, the reader and the relation; read the whole source first.
2. Take terms from the project glossary; list what must survive (numbers, dates, names, status).
3. Translate by `translation-tone.md`; long texts in three passes (draft, compare, polish).
4. Self-check by `translation-check.md` § 7, run the checks, list points to confirm.

Mode `review` checks an existing translation by `translation-review.md` without retranslating: each finding has a place, a
type, a fix and one of three severities, Critical, Major or Minor (set by the effect on the reader); the first line says
whether the translation is usable.

Reference files: `translation-tone.md`, `translation-check.md`, `translate-file.md` (moved from the old skill `check`),
`translation-review.md` (review of an existing translation), `ui-text.md` (interface text, Japanese punctuation). The style
rules of each language are read from `edit`.

## 3. Machine checks

`scripts/translate_check.py` (Python standard library, no network, writes nothing) compares the translation with the
source by 10 rules T01–T10: headings, code blocks, tables, links, inline code (FAIL); list items, source-language text
left, open `[??` markers, half-width punctuation in Japanese, an unusually short target (CHECK). Numbers, dates and names
are checked by `fact_check.py` of `edit`: exit 0, or each remaining line explained as an equal value (`1億2000万 = 120 million`); terms by `glossary_check.py apply` of `glossary`.

## 4. Tests

- `python -I -B tests/test_translate.py`: frontmatter, reference files, rules, each rule of the script.
- `python -I -B tests/red_proof_translate_check.py`: mutants of the script, each must make the tests FAIL.
