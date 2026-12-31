[Tiếng Việt](README.md) · English

# report: wording and section frame of reports, approval requests, project documents

Plugin `q-write` · since version 3.0.1 · called by the model or typed by the user · works the same in `solo` and `multi`

## 1. What the skill does, when to use it

`report` writes the text of a report in Vietnamese, Japanese or English: the section frame of the type, the conclusion
first, numbers true to the sources, the register of the document type. Layout and HTML / PDF printing belong to
`q-design:print`. Summaries, comparisons and all meeting minutes belong to `q-write:digest`.

**Use it** for a technical or test report, a status report, an approval request (tờ trình,
稟議書), an incident report (障害報告書), a question list for the customer (質問票), a change request, a handover document, the
assumptions behind an estimate, release notes, a migration guide, or a review of an existing report. Examples (from `evals/report.triggers.json`):

- "Write a test report from these results: summary first, then method, results, limits and next steps."
- "Soạn báo cáo tuần cho sếp: tiến độ so với kế hoạch, rủi ro, việc cần quyết định."
- "負荷試験の結果から報告書を作成してください。要旨を最初に、方法・結果・制約・今後の対応の順で。"

| Install | Call |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:report report \| brief \| status \| approval \| incident \| qa \| change \| handover \| estimate \| release \| migration \| audit [file] [--lang vi\|ja\|en]` |

## 2. How it works

1. Ask what is missing: reader, purpose, type, language, sources, the organisation's template (a template wins).
2. List what must survive: numbers, dates, names, conditions, decisions, open points.
3. Write the summary last and place it first; fill the frame of the type (`frames.md`; `incident`, `qa`, `change`, `handover`,
   `estimate`: `frames-project.md`). The headings of these five follow common practice; no standard fixes them.
   Type `brief`: at most 350 words and one table (`frames.md` § 9); `/q-write:present talk` writes the words that go with it.
4. A heading is the short gist of its part; an enumeration is a list; ➞ opens a line with a conclusion or an inference, ※ a note.
5. Adjust the wording with the language file (`vi.md`, `ja.md`, `en.md`), run `q write report-lint`, hand over.

The Vietnamese conventions take Decree 30/2020/NĐ-CP as a model (its legal scope is state bodies); the Japanese ones
follow 「公用文作成の考え方」 (2022).

## 3. Machine check

`q write report-lint` (local, writes nothing) checks 12 rules R01–R12: placeholders,
conclusion not first, skipped section numbers, mixed date formats, English-style numbers in Vietnamese, mixed です・ます
and である, long sentences, tables without a numbered caption, abbreviations never given in full, a change without a comparison point (idea from unslop, CC BY 4.0), a heading that is too long, three or more items listed in one sentence. Code blocks are
skipped. Exit code 1 when there is a FAIL. A type that `--type` does not list (`brief`, the five project types, `release`,
`migration`): run `--type report` and judge the frame by eye.

## 4. Tests

- `cargo test --locked -p qwrite --test report_lint` (in `rust/`): each rule of the command.
