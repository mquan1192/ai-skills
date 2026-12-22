# Document checklist (viewpoints)

Used in step 4 of `SKILL.md`. Go through every viewpoint that applies to the document type; mark a viewpoint "n/a" in the report only when the document has no such content (for example no slides). Each check names what to compare; a failed check that harms the reader becomes a finding.

## First pass (before the viewpoints)

- Write the promise of the document in one sentence: who reads it and what they can do afterwards. A document whose promise cannot be written is a finding under purpose and reader.
- Read it once as a stranger, without the sources, and note what was understood after the first page.
- List what can be **cut** before listing what to fix; a cut is often the smallest fix.
- Look at the parts few people check: appendix, empty sections, the last page, headers and footers.
- Technical documents for developers (tutorial, how-to, concept, reference, README, release notes, migration guide): also read [tech-docs.md](tech-docs.md).

## 1. Purpose and reader

- Page 1 (or the first screen, or the opening of a mail) says what the document is for, who it is for and what is asked or decided. A reader who stops there still knows the result.
- The document answers the question its title or subject asks. Parts that answer another question are cut or moved.
- The tone and depth fit the stated reader: a decision-maker gets the result and the options; an implementer gets steps and conditions; terms the reader does not know are explained once.
- The request or decision is explicit: what, by whom, by when. "For your information" documents say so.
- Outsider test: explain the document to someone who does not know the team's words. List every internal term, abbreviation or code name that is used without a definition; each one the reader needs is a finding.
- Vague amounts ("many", "a lot faster", "soon", "most cases") are replaced by a number, a range or a date when the source has one; when the source has none, the finding asks for it.

## 2. Structure and logic

- Conclusion first: the answer comes before its support. Support is grouped (reasons, options, steps), and each group carries one idea named in its heading.
- Headings tell the message of the section, not only its topic ("Cost rises 12 % in Q3" over "Cost").
- Items in one list are the same kind of thing, do not overlap and together cover the point; the count is stated when it matters ("three causes").
- Order has a reason: time, importance, process step or priority; the reason is visible.
- No section is only a promise ("details below") with nothing below; no section repeats another in different words.
- Each table and figure is mentioned in the text and supports a claim the text makes.

## 3. Facts and numbers

- The same number, date, name, ID and unit appear identically wherever they occur: text, tables, charts, slide titles, notes, summary.
- Totals add up, recomputed with a command (step 3 of `SKILL.md`); percentages share one base; a change is shown with both values and the direction. Units and periods are stated; currency and tax basis are stated.
- A claim that needs a source has one (file, date, owner). A number with no source and no way to recompute it is a finding (MISSING INFORMATION).
- With source files given: every number, name, file name and quote of the document occurs in the source; a value that was rounded or converted says so. Both sides available as text: `q write fact-check SOURCE DOCUMENT --mode summary`; it refuses Office and PDF files, so save them as text first or compare by hand and say so.
- Dates are real (weekday, month length), in the order the document's reader expects, and "today", "next week", "this quarter" are replaced by dates in a document that will be read later.
- Words of certainty match the evidence: "may" in the source never becomes "will" in the document; a plan is not written as a result.

## 4. Completeness

- Every part the document type needs is present: for a report the result, method or basis, conditions and a conclusion; for minutes the date, attendees, decisions, actions with owner and due date; for a proposal the problem, options, recommendation, cost and risk; for a guide the prerequisites, steps and what to do when a step fails.
- Open items (`TBD`, "to be decided", question marks) have an owner and a date, and none is left in a part marked final.
- References, attachments and appendices named in the text exist and are the version meant.
- Abbreviations and project terms are defined at first use or in a glossary the document points to.

## 5. Language and style

- Sentences carry one point; the subject and the verb are easy to find; passive or noun-heavy sentences hide who does what.
- Terms, spellings, politeness level and form of address are the same throughout; one concept has one name.
- Number, date and unit formats follow the project rules or, without them, one format per document in the language's usual form (Vietnamese: `1.234,5`, `dd/mm/yyyy`; English: `1,234.5`; Japanese: `1,234.5`, `yyyy年m月d日`).
- Filler, hedging stacks and announcement phrases are cut ([writing-signals.md](writing-signals.md)); the text does not sound like the same template used for every point.
- Japanese: 敬体 / 常体 is not mixed within a section; counters, units and 全角 / 半角 follow one rule. Vietnamese: diacritics complete, no word-for-word calques of English structure where a plain form exists.
- A style preference is not a finding unless it blocks reading or changes meaning.

## 6. Form and format

- Heading levels in order; numbering without gaps or repeats; one title.
- Tables have a header row, units in headers, aligned numbers and a caption when referenced; figures have a caption and a text alternative or a sentence that says what they show.
- No leftover template text, sample text, `TBD`, comments, tracked changes, hidden slides, hidden rows or columns, author or company fields the reader must not see, internal paths or draft notes.
- Links and cross-references work and say what they claim; file names and version in the header or footer match the file.
- The file opens and prints as intended: no cut table, no heading alone at a page foot, no label overlapping another (needs rendered pages; when they cannot be viewed, say "layout not viewed").

## 7. Slides (only for a presentation)

- One message per slide, stated in the title; the title is a sentence, not a topic.
- Body text is readable at the stated distance (about 16 pt or more for a screen, larger for a room); no slide is a page of text; the order of slides follows the argument.
- Charts read without the speaker; colour is never the only carrier of meaning; every chart title says the finding.
- Speaker notes, when present, are consistent with the slide and contain nothing for the speaker's eyes only that must not travel.
- No placeholder, "Click to add", or empty box is left.

## 8. Data and confidentiality

- No personal, patient, customer or credential data the project's data policy forbids; none inside images, notes or metadata.
- No internal host, path, ticket number or name in a document that goes outside the team, unless the project rules allow it.
- A document that quotes a third party names the source and respects its licence.
- When data the policy forbids is found: stop, report the location only (never the value), and wait.

## Checked against the source

- Values a script or tool generated (counts, sizes, IDs, tables): 3 samples of each kind (all when fewer) recomputed or found in the source, listed under "Tools run"; one mismatch → FACT, then check the whole kind.
- A sentence on how a program or machine behaves cites the proof, `page:line` or `file:line`; none → finding.
- A language or style finding holds the replacement sentence in quotes, ready to paste.
