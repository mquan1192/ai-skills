# Report structure and page types

Pick the report type first; it fixes the order of the parts and the page budget. The wording inside each part (argument, sentence style, how numbers are written in a sentence) belongs to the writing skill when it is installed; this file only says where things go on the page.

## Report types

| Type | Use for | Parts, in order | Length |
|---|---|---|---|
| One-page | A decision, a problem and its fix, a proposal | Background · Current state · Goal · Analysis · Actions · Follow-up (template `one-page.html`) | Exactly 1 page, landscape |
| Status | Weekly / monthly progress | Summary · Progress against plan (table) · Risks and issues · Next period | 1–3 pages |
| Technical | Investigation, test, design result | Summary · Purpose and scope · Method and data · Results · Conclusion and next steps · Appendix (template `report.html`) | 3–20 pages |
| Data | Figures for a period, KPIs | Summary · Key figures (3–6) · One section per figure group · Definitions and sources | 2–10 pages |

If the reader asks for a fixed format (a company template, a form), that format wins: map its parts onto these and keep its order.

## Rules for every type

1. **Conclusion first.** The summary is written last and placed first. A reader who stops after it knows the finding, what it means, and what is asked of them.
2. **Headings carry the message** where the type allows it ("Test hours rose each month", not "Test hours"). Number sections when the report has more than four of them or will be discussed in a meeting.
3. **One idea per section**; each section opens with one sentence that says what follows.
4. **Every table and figure** is announced in the text before it, has a numbered caption, and names its source. Numbering restarts never; appendices use A, B, C.
5. **Separate facts, assumptions and recommendations.** Label assumptions where they appear.
6. **Metadata on page 1**: title, version or date, author or team, scope. Running header from page 2; page numbers on every page.
7. **Status symbols always carry a word**: "✓ Done", "▲ At risk", never a bare tick, cross or dot. A table of bare symbols (for example ○ / △ / × in a Japanese evaluation table) needs a legend under it and a tier-2 waiver (H14).

## Meta block and fixed parts

Every report declares its type in the `<head>` so reports of one type share one frame and can be indexed later:

```html
<meta name="report-type" content="status">      <!-- one-page | status | technical | data -->
<meta name="report-date" content="2026-01-15">  <!-- YYYY-MM-DD -->
<meta name="report-version" content="1">
```

Each main part carries a fixed `data-part` name; the required ones appear in this order, other parts (`data-part="appendix"`, a free name) may stand between them:

| Type | Required `data-part` names, in order |
|---|---|
| One-page | `background` · `current` · `goal` · `analysis` · `actions` · `follow-up` |
| Status | `summary` · `progress` · `risks` · `next` |
| Technical | `summary` · `purpose` · `method` · `results` · `conclusion` |
| Data | `summary` · `key-figures` · `definitions` (one `figures` part per figure group between them) |

The visible metadata line (`class="meta"`) repeats date and version for the reader. `q design report-check` checks the block and the order (H13).

## Closed class set

The HTML uses only the classes of the templates: `meta`, `summary`, `num`, `text`, `source`, `note`, `status`, `status-ok`, `status-risk`, `status-late`, `appendix`, `keep` (report) and `grid`, `box` (one-page). No `style` attribute, no second `<style>` block, no colour written into an element: every look comes from the template CSS and its tokens. Classes inside an inline `<svg>` chart are free. A report that must follow another template (a company form) keeps its own classes with a tier-2 waiver and a reason (H15, H16; see [quality gates](quality-gates.md)).

## Page types

| Page | Holds | Notes |
|---|---|---|
| Title block / cover | Title, subtitle, date, version, author, audience | A separate cover page only for documents of 10+ pages or a formal hand-over; otherwise a title block on page 1 |
| Summary | 2–6 sentences or up to 5 bullets; key figure(s) | Stays on page 1; never split across pages |
| Contents | Section titles | Only for 6+ pages. Browsers cannot print page numbers in a contents list (see print-layout): list titles only, or use a tool that supports it |
| Body | Sections, tables, figures | Start a main section on a new page only in long reports |
| Appendix | Long tables, definitions, raw data notes | Starts on a new page (`class="appendix"`) |

## Summary checklist

- States the result with its key number and unit.
- Says what changed since the last report (status type).
- Names the decision or action needed, with owner and date.
- Uses no term that is first defined later in the report.
