# Measure lookup quality with your own questions

Read when: the user asks whether lookup is good enough, or before and after a change of a term table, the scope or the
page structure. `q kb benchmark` compares the engine with fixed labels. No model judges, and it says nothing about the
quality of the final answers.

## Question file

A JSON list of 1 to 1,000 questions, at a path inside the project (for example `.qkb/work/questions.json`):

```json
[
  {"query": "Bao lâu phải ký biên bản kiểm kho?", "category": "vi",
   "relevant": [{"path": "kb/shop/main/docs/STOCK-01.md", "heading": "Kiểm kho định kỳ"}]},
  {"query": "棚卸はいつ実施しますか", "category": "ja",
   "relevant": [{"path": "kb/shop/main/docs/STOCK-JA.md", "heading": "棚卸の実施時期"}]},
  {"query": "quy định làm thêm giờ", "category": "no-answer", "relevant": []}
]
```

- `relevant`: every section that answers the question: page path from the project root, and the heading text without `#`.
  A label that is not in the index stops the run (exit 2) without naming it: check the spelling.
- `"relevant": []`: the KB has no answer. Such questions are measured apart, in `no_answer`.
- `category` (optional): any word; the numbers are also given per category.

## Steps

1. Collect 20 to 30 real questions from chats, tickets and mails, in the words people used. Do not invent them from the
   page headings: that only measures the headings.
2. Spread them over `vi`, `vi-no-accent` (typed without diacritics), `ja`, `en`, `cross-language` (asked in another
   language than the page). Add about 5 that the KB cannot answer.
3. Find the right section for each by reading the pages, not by taking the first hit of the engine.
4. With a `CURRENT` index and the user's yes run `q kb benchmark <file>`, note the numbers, change one thing, run it again.
   The whole result is in `.qkb/exports/benchmark.json`; the next run overwrites it.
5. A question that misses: fix the page (a clearer heading, the missing word) or add the term pair to the term table.
   Never reword the question or drop it.

## Read the result

| Key | Meaning |
|---|---|
| `recall_at_5` | Share of the labelled sections found in the first 5 hits |
| `mrr_at_5` | Mean of 1 / rank of the first right hit in the first 5 (0 when there is none): 1.0 = always first. `null` when no question has an answer |
| `by_category` | The same numbers per category: a low `ja` or `cross-language` usually means a missing term table |
| `results[]` | One row per question, in the order of the file: `recall_at_5` 0 = a miss, `reciprocal_rank` below 1 = the first right hit is not on top |
| `no_answer` | Questions with `relevant: []`, not counted above. `without_hits`: no hit at all; `average_matched_share`: how much of the question the best hit covers |

The engine nearly always returns something, so hits on a `no-answer` question are normal; a high matched share there
shows a page that looks like an answer and is not. Try those questions by hand with the `search` skill: the right reply is that the
KB has no information. With about 30 questions one question moves the numbers by 3 points: do not read more into it.
