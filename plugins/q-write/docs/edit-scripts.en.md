[Tiếng Việt](edit-scripts.md) · English

# 🧪 q-write: the three check commands of the skill `edit`

Detail page of the [README of the skill `edit`](../skills/edit/README.en.md). Version 4.0.0.

The three commands `q write lint-text`, `q write pptx-check` and `q write fact-check` are machine checks; their results are hints for the person who reviews.

- **`q write lint-text`** rules: `NFC001` (error, text not in Unicode NFC), `TONE001` (Vietnamese, old and new tone-mark
  styles mixed, "hòa" / "hoà"), `PRON001` ("Quý khách" mixed with "bạn"), `DASH001` (long dash as a joiner in prose),
  `AIW001` (phrases common in AI text, separate lists for vi / en / ja), `BOLD001` (3 or more items in a row opening with
  a bold label and colon), `LEN001` (English with `--plain`: sentence over 25 words, procedure step over 20, after
  ASD-STE100). With `--steps` (step-by-step guides, warnings only): `STEP001` (a numbered step with two actions),
  `STEP002` (Vietnamese, English: the condition comes after the action), `STEP003` (link text that does not say where it
  goes, such as "click here", "see above"), `STEP004` (a direction that only works on screen, such as "on the right");
  every numbered item counts as a step, so a numbered list of rules may be reported too. With `--lang ja` four more warnings: `JAW001` (full-width and
  half-width characters mixed), `JAW002` (、。 mixed with ，．, unbalanced brackets, invisible characters), `JAK001` (common keigo
  mistakes: 二重敬語, さ入れ, ら抜き), `JAS001` (です・ます mixed with である). Code blocks, inline code and HTML comments are skipped. It changes a file only with `--fix-nfc` (keeps BOM
  and line ends). Exit code: 0 no error, 1 errors (or warnings with `--strict`), 2 usage error.
- **`q write pptx-check`** compares a translated `.pptx` with its source. ERROR: slide count differs, source-language text
  left (`LEFTOVER`, notes included), a Japanese run without an East Asian font (`FONT`) or with the wrong `lang`
  (`LANG`), notes missing (`NOTES`). CHECK (a person must look): paragraph identical to the source (`SAME`), spaces
  between Japanese and Latin letters / digits (`SPACE`), different set of numbers in a paragraph (`NUMBERS`), unpaired
  shapes or paragraphs (`STRUCTURE`), metadata (`METADATA`), comments (`COMMENTS`). It always prints
  `OVERFLOW: not checked`: text overflow cannot be checked from the XML. Exit code: 0 no ERROR, 1 findings, 2 usage
  error or unreadable file.
- **`q write fact-check`** compares a source file with its edited / translated / summarized version. It reads numbers (by the
  separators of each language: vi `1.234,5`, en / ja `1,234.5`; scale words such as triệu / million / 万, also combined: `1億2000万`,
  `1 tỷ 200 triệu`), dates (also 令和8年), times (also `10 giờ 30`, `2 p.m.`) and IDs. MISSING (in the source, not in the output): an error with `--mode keep`, only a hint with `--mode summary`.
  ADDED (in the output, not in the source): always an error. Whole numbers 0 to 10 are hints only; `--strict` makes hints
  fail too. A `CHECK unit` line: the number stayed but its unit changed (currency, GB / MB, working days / calendar days); the
  exit code stays 0. It does not read numbers written as words (三百), Roman numerals, `5tr`, 正午, 令和8/12/20 or `100〜200万円`; a
  fiscal year `FY2026` does not match `2026年度`. It compares sets of numbers, not positions: two numbers that swapped places
  still pass. Exit code: 0 pass,
  1 findings, 2 usage error. Text files only; `.docx`, `.pptx` and `.pdf` are refused with a hint on what to do.
- **Output of `q write lint-text`, `q write pptx-check`, `q write fact-check`.** The summary line comes first, then at most `--limit`
  lines (default 40; `q write fact-check` 30; 0 means all), then one line with the exact command to get the rest (`--full FILE`
  writes the complete JSON report to a new file; an existing file is refused). Output never exceeds 30,000 characters,
  `--json` included (`q write pptx-check` adds the keys `truncated` and `next`; `q write lint-text` keeps its `{file: [...]}` shape
  and prints a note on stderr).
- **Running them.** The `q` command comes with the `q-core` plugin and is typed the same way on Windows and Linux. Text files may be
  UTF-8, UTF-16 with a BOM, Shift_JIS, EUC-JP or ISO-2022-JP; `q write lint-text --fix-nfc` writes UTF-8 files only.

  ```
  q write lint-text <file> [<file> ...] --lang vi|ja|en [--plain] [--max-words 25] [--max-words-proc 20] [--steps] [--json] [--strict] [--fix-nfc]
  q write fact-check <source> <output> [--from auto|vi|ja|en] [--to auto|vi|ja|en] [--mode keep|summary] [--strict] [--ignore REGEX] [--limit 30] [--json] [--full FILE] [--ui en|vi]
  q write pptx-check <source.pptx> <translation.pptx> --from vi|ja|en --to vi|ja|en [--ea-font <typeface>] [--lang-tag <tag>] [--jp-space consistent|none|space] [--strict] [--json]
  ```

  | Option | Command | Effect |
  |---|---|---|
  | `--lang` (required) | `q write lint-text` | Language of the text |
  | `--plain` | `q write lint-text` | Adds the sentence length check `LEN001` (English) |
  | `--max-words`, `--max-words-proc` | `q write lint-text` | Most words per descriptive sentence / per numbered step with `--plain` (default 25 / 20) |
  | `--steps` | `q write lint-text` | Adds `STEP001`–`STEP004` for step-by-step guides (warnings) |
  | `--fix-nfc` | `q write lint-text` | Rewrites the file in NFC (fixes `NFC001` only) |
  | `--from`, `--to` (required) | `q write pptx-check` | Language of the source / the translation |
  | `--from`, `--to` (default `auto`) | `q write fact-check` | Language of the source / the output; `auto` detects it and decides how number separators are read |
  | `--mode` | `q write fact-check` | `keep` (default): every number must stay; `summary`: numbers may be dropped, none added |
  | `--ignore` | `q write fact-check` | Skip findings whose text matches the regular expression; can be repeated |
  | `--ui` | `q write fact-check` | Message language: `en` (default) or `vi` |
  | `--limit` | all three | Most item lines printed (`q write lint-text`, `q write pptx-check` default 40; `q write fact-check` 30; 0 means all, still capped at 30,000 characters) |
  | `--full` | all three | Writes the complete JSON report to a new file (an existing file is refused) |
  | `--ea-font` | `q write pptx-check` | Required East Asian typeface for Japanese runs; any other typeface gives `FONT` |
  | `--lang-tag` | `q write pptx-check` | Required run language tag prefix (default `ja-JP` / `vi-VN` / `en-`) |
  | `--jp-space` | `q write pptx-check` | Spaces between Japanese and Latin letters / digits: `consistent` (default, reports the less used style), `none`, `space` |
  | `--strict` | all three | Warnings (`q write lint-text`), CHECK findings (`q write pptx-check`) or hints (`q write fact-check`) also give exit code 1 |
  | `--json` | all three | Output as JSON |
