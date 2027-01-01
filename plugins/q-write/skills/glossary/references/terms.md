# Choosing terms

How to pick one term per concept and what to keep. The register and loanword rules of each language are in `references/` of the `edit` skill: `vietnamese-register-terms.md` (Vietnamese loanwords, terms kept in English), `style-guide-ja-en.md` (Japanese and English).

## 1. What belongs in a glossary

- Names of things in the product or the field: screens, functions, objects, states, units, roles.
- Words the team uses with a meaning narrower than the dictionary ("job", "case", "lot").
- Interface labels, with the exact localized text when it exists.
- Not every word that is capitalised or repeated: general words ("system", "data") only when the project gives them a fixed meaning.

## 2. Order of choice

1. The term the project already uses most in its approved documents.
2. The term the field uses in the target language (standards, manuals of the field).
3. The term the reader knows; a loanword the reader uses every day may stay (VI: "deploy", "commit"; JA: established katakana such as サーバー).
4. When two are equal: the shorter, then the one that cannot be confused with another concept.

Write the reason in `note` when the choice is not obvious, and mark it `[confirm]` when it rests on a guess (`format.md` § 2).

## 3. Kept terms, avoided terms, changes

- **Kept (`=`)**: product and company names, code names, IDs, commands, interface labels that are not localized, abbreviations the reader knows in their source form.
- **Avoided (`avoid`)**: the machine-translation word, the old term after a change, a word with a different meaning in the field.
- **Japanese katakana**: one spelling per word (長音: サーバー or サーバ, not both). The project's choice decides; without one, keep the 長音 (サーバー, ユーザー, コンピューター), the general rule of the JTF style guide. The other spelling goes into `avoid`.
- **Changing a term in use**: list the files that use it (search), ask the user, then add the old term to `avoid` so `apply` finds what is left.

## 4. Candidates from documents

Order for a translation: extract the candidates, let the user confirm the terms, translate, then run `apply`. A glossary built after the translation only records its mistakes.

`q write glossary-check extract` lists repeated katakana words and kanji compounds (JA), repeated phrases of 2 to 4 syllables (VI), acronyms, CamelCase words and runs of capitalised words (VI, EN) that the glossary lacks, the most frequent first, 30 at most (`--limit 0`: all). It finds candidates, not terms: read each one in context and keep only names of things (§ 1).
