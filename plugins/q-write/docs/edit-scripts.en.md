[Tiếng Việt](edit-scripts.md) · English

# 🧪 q-write: the three check scripts of the skill `edit`

Detail page of the [README of the skill `edit`](../skills/edit/README.en.md). Version 3.1.0.

The three scripts `lint_text.py`, `pptx_check.py` and `fact_check.py` are machine checks; their results are hints for the person who reviews.

- **`lint_text.py`** rules: `NFC001` (error, text not in Unicode NFC), `TONE001` (Vietnamese, old and new tone-mark
  styles mixed, "hòa" / "hoà"), `PRON001` ("Quý khách" mixed with "bạn"), `DASH001` (long dash as a joiner in prose),
  `AIW001` (phrases common in AI text, separate lists for vi / en / ja), `BOLD001` (3 or more items in a row opening with
  a bold label and colon), `LEN001` (English with `--plain`: sentence over 25 words, procedure step over 20, after
  ASD-STE100). With `--steps` (step-by-step guides, warnings only): `STEP001` (a numbered step with two actions),
  `STEP002` (Vietnamese, English: the condition comes after the action), `STEP003` (link text that does not say where it
  goes, such as "click here", "see above"), `STEP004` (a direction that only works on screen, such as "on the right");
  every numbered item counts as a step, so a numbered list of rules may be reported too. Code blocks, inline code and HTML comments are skipped. It changes a file only with `--fix-nfc` (keeps BOM
  and line ends). Exit code: 0 no error, 1 errors (or warnings with `--strict`), 2 usage error.
- **`pptx_check.py`** compares a translated `.pptx` with its source. ERROR: slide count differs, source-language text
  left (`LEFTOVER`, notes included), a Japanese run without an East Asian font (`FONT`) or with the wrong `lang`
  (`LANG`), notes missing (`NOTES`). CHECK (a person must look): paragraph identical to the source (`SAME`), spaces
  between Japanese and Latin letters / digits (`SPACE`), different set of numbers in a paragraph (`NUMBERS`), unpaired
  shapes or paragraphs (`STRUCTURE`), metadata (`METADATA`), comments (`COMMENTS`). It always prints
  `OVERFLOW: not checked`: text overflow cannot be checked from the XML. Exit code: 0 no ERROR, 1 findings, 2 usage
  error or unreadable file.
- **`fact_check.py`** compares a source file with its edited / translated / summarized version. It reads numbers (by the
  separators of each language: vi `1.234,5`, en / ja `1,234.5`; scale words such as triệu / million / 万), dates, times
  and IDs. MISSING (in the source, not in the output): an error with `--mode keep`, only a hint with `--mode summary`.
  ADDED (in the output, not in the source): always an error. Whole numbers 0 to 10 are hints only; `--strict` makes hints
  fail too. It does not read numbers written as words, Roman numerals, or sums such as `1億2000万`. Exit code: 0 pass,
  1 findings, 2 usage error. Text files only; `.docx`, `.pptx` and `.pdf` are refused with a hint on what to do.
- **Output of `lint_text.py`, `pptx_check.py`, `fact_check.py`.** The summary line comes first, then at most `--limit`
  lines (default 40; `fact_check.py` 30; 0 means all), then one line with the exact command to get the rest (`--full FILE`
  writes the complete JSON report to a new file; an existing file is refused). Output never exceeds 30,000 characters,
  `--json` included (`pptx_check.py` adds the keys `truncated` and `next`; `lint_text.py` keeps its `{file: [...]}` shape
  and prints a note on stderr).
- **Running the three scripts.** The scripts are in the skill's `scripts/` folder: plugin `${CLAUDE_PLUGIN_ROOT}/skills/edit/scripts/`,
  folder copy `.claude/skills/writing-style-check/scripts/`. Windows: `py -3` instead of `python`.

  ```
  python -I -B lint_text.py <file> [<file> ...] --lang vi|ja|en [--plain] [--max-words 25] [--max-words-proc 20] [--steps] [--json] [--strict] [--fix-nfc]
  python -I -B fact_check.py <source> <output> [--from auto|vi|ja|en] [--to auto|vi|ja|en] [--mode keep|summary] [--strict] [--ignore REGEX] [--limit 30] [--json] [--full FILE] [--ui en|vi]
  python -I -B pptx_check.py <source.pptx> <translation.pptx> --from vi|ja|en --to vi|ja|en [--ea-font <typeface>] [--lang-tag <tag>] [--jp-space consistent|none|space] [--strict] [--json]
  ```

  | Option | Script | Effect |
  |---|---|---|
  | `--lang` (required) | `lint_text.py` | Language of the text |
  | `--plain` | `lint_text.py` | Adds the sentence length check `LEN001` (English) |
  | `--max-words`, `--max-words-proc` | `lint_text.py` | Most words per descriptive sentence / per numbered step with `--plain` (default 25 / 20) |
  | `--steps` | `lint_text.py` | Adds `STEP001`–`STEP004` for step-by-step guides (warnings) |
  | `--fix-nfc` | `lint_text.py` | Rewrites the file in NFC (fixes `NFC001` only) |
  | `--from`, `--to` (required) | `pptx_check.py` | Language of the source / the translation |
  | `--from`, `--to` (default `auto`) | `fact_check.py` | Language of the source / the output; `auto` detects it and decides how number separators are read |
  | `--mode` | `fact_check.py` | `keep` (default): every number must stay; `summary`: numbers may be dropped, none added |
  | `--ignore` | `fact_check.py` | Skip findings whose text matches the regular expression; can be repeated |
  | `--ui` | `fact_check.py` | Message language: `en` (default) or `vi` |
  | `--limit` | all three | Most item lines printed (`lint_text.py`, `pptx_check.py` default 40; `fact_check.py` 30; 0 means all, still capped at 30,000 characters) |
  | `--full` | all three | Writes the complete JSON report to a new file (an existing file is refused) |
  | `--ea-font` | `pptx_check.py` | Required East Asian typeface for Japanese runs; any other typeface gives `FONT` |
  | `--lang-tag` | `pptx_check.py` | Required run language tag prefix (default `ja-JP` / `vi-VN` / `en-`) |
  | `--jp-space` | `pptx_check.py` | Spaces between Japanese and Latin letters / digits: `consistent` (default, reports the less used style), `none`, `space` |
  | `--strict` | all three | Warnings (`lint_text.py`), CHECK findings (`pptx_check.py`) or hints (`fact_check.py`) also give exit code 1 |
  | `--json` | all three | Output as JSON |
