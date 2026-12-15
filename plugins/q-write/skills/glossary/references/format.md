# Glossary file format

The format `scripts/glossary_check.py` reads. A project may keep its own format; then the script does not apply and the rules of § 2 are checked by eye.

## 1. File

- **Markdown** (`.md`): the first table of the file is the glossary; text and headings around it are free. Code blocks are skipped.
- **CSV / TSV** (`.csv`, `.tsv`): the first row is the header. UTF-8, with or without BOM.

## 2. Columns

| Column | Required | Holds |
|---|---|---|
| a language code (`ja`, `vi`, `en`, `zh`, … two letters, optional region `en-us`) | at least two | the term in that language |
| `note` | no | meaning, context, reason for the choice, "to confirm" |
| `avoid` | no | variants that must not be used: `<lang>:<word>` separated by `;` |

Any other column is an error (G01), so a typo in a header is found.

Example:

| ja | vi | en | note | avoid |
|---|---|---|---|---|
| 保存 | Lưu | Save | UI button | vi:Cất; en:Store |
| 注文 | đơn hàng | order | | vi:order |
| API | = | = | kept in every language | |

- `=` in a cell: the same as the term of the source language (kept as it is).
- An empty cell: no agreed term yet (G04 CHECK); the translator asks.
- The first language column is the key: each of its terms is in one row only.

## 3. What the checker does

| Rule | Level | Meaning |
|---|---|---|
| G01 | FAIL | fewer than two language columns, or an unknown column |
| G02 | FAIL | the same term in two rows of the first language column (the key) |
| G03 | CHECK | the same term in two rows of another language column (two key terms share it: synonyms intended?) |
| G04 | CHECK | empty language cell |
| G05 | FAIL | text not in Unicode NFC |
| G06 | FAIL | malformed `avoid`, unknown language, or `avoid` equal to the preferred term |
| G07 | CHECK | extra space at the start or end of a cell, or a full-width space |
| A01 | FAIL | `apply`: a source term occurs in the source and its target term is missing from the target |
| A02 | FAIL | `apply`: an `avoid` variant of the target language occurs in the target |

Matching: Japanese and Chinese terms as substrings; other terms as whole words, case and width folded (NFKC). Code blocks and inline code are skipped. `apply` checks presence, not every occurrence: a term translated right once and wrong once is found only through `avoid`.
