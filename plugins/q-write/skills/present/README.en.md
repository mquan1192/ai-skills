[Tiếng Việt](README.md) · English

# present: build a talk, slide content and speaker notes

Plugin `writing-style` · since version 3.0.1 · called by the model or typed by the user · works the same in `solo` and `team`

## 1. What the skill does, when to use it

`present` turns source material into a talk the audience can follow: one main message, a headline per slide that
states a conclusion, the slide text and what the speaker says (speaker notes). The skill handles the words and the
order. Building the slide file (HTML 16:9, PDF) is the job of `q-design:deck`, which reads the storyline file `present`
writes.

**Use it** for a slide outline, the content of each slide, timed speaker notes, or a review of an existing outline.
Examples (from `evals/present.triggers.json`):

- "Build a storyline for a 20-minute talk to management from these test results, with a conclusion headline per slide."
- "Write speaker notes for each slide of my project status presentation."
- "この試験結果から、顧客向け15分のプレゼン構成を作ってください。各スライドの見出しは結論で。"

**Do not use it** to render HTML / PDF from an existing storyline (`q-design:deck`), to edit the wording of a paragraph
(`q-write:edit`) or to write a report (`q-write:report`).

| Install | Call |
|---|---|
| Plugin (`/plugin install q-write@qkit`) | `/q-write:present outline \| slides \| notes \| audit [file]` |

## 2. How it works

1. Ask what is missing: audience, goal, length, language, sources.
2. Write the main message in one sentence, then 2–4 supporting points of the same kind, without overlap, in one order.
3. One idea per slide; the headline is the conclusion; the body proves it.
4. Write the speaker notes per slide, fitted to the time.
5. Write the storyline file in the fixed format, run `storyline_check.py`, hand over.

Only the reference files of the chosen mode are read: `storyline.md`, `headlines.md`, `storyline-file.md`,
`speaker-notes.md`, `audit.md` (each under 8 KB).

## 3. Machine check

`scripts/storyline_check.py` (Python standard library, no network, writes nothing) checks 14 rules S01–S14: no slide,
no headline, a topic-label headline, a long headline, missing notes, more than 6 bullets, placeholders (TODO), notes
longer than the slot, method labels (SCQA) on a slide, slide numbering, duplicate headlines, a number without
`Source:`, a change without a comparison point (idea from unslop, CC BY 4.0). Exit code 1 when there is a FAIL.

## 4. Tests

- `python -I -B tests/test_present.py`: frontmatter, reference files, rules, file format matching the script, every rule.
- `python -I -B tests/red_proof_storyline_check.py`: 9 mutants of the script; each must make the tests FAIL.

## 5. Sources

Parts of `storyline.md`, `headlines.md` and `audit.md` are adapted from tyroneross/pyramid-principle (Apache-2.0),
credited in the plugin's THIRD-PARTY-NOTICES.
