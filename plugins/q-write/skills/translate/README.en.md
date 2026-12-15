[Tiếng Việt](README.md) · English

# translate: Vietnamese, Japanese, English translation

Plugin `writing-style` · since version 3.0.1 (before: the Translate mode of `check`) · invoked by the model or typed by
the user · works the same in `solo` and `team`

## 1. What the skill does, when to use it

`translate` translates passages, mails, chat messages or whole files between Vietnamese, Japanese and English: meaning,
certainty, politeness and glossary terms kept; structure, code and links unchanged. Editing the source wording belongs to
`check`; writing a new mail to `mail`; building a term list to `glossary`.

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

Reference files: `translation-tone.md`, `translation-check.md`, `translate-file.md` (moved from `check`), `ui-text.md`
(interface text, Japanese punctuation). The style rules of each language are still read from `check`.

## 3. Machine checks

`scripts/translate_check.py` (Python standard library, no network, writes nothing) compares the translation with the
source by 10 rules T01–T10: headings, code blocks, tables, links, inline code (FAIL); list items, source-language text
left, open `[??` markers, half-width punctuation in Japanese, an unusually short target (CHECK). Numbers, dates and names
are checked by `fact_check.py` of `check`; terms by `glossary_check.py apply` of `glossary`.

## 4. Tests

- `python -I -B tests/test_translate.py`: frontmatter, reference files, rules, each rule of the script.
- `python -I -B tests/red_proof_translate_check.py`: mutants of the script, each must make the tests FAIL.
