# UX writing

New in 1.2.0. Interface text is part of the design. Keep the target's existing voice, glossary and language rules; these defaults apply when none exist. The idea of a dedicated UX-writing reference comes from Impeccable ([source findings](source-findings.md)); the rules are ours. All PROPOSED.

## Buttons and links

- Say the action and its object: "Save invoice", "Delete 3 rows", "Export CSV". Avoid "OK", "Submit", "Yes" when the dialog asks a real question.
- Same action, same word everywhere (do not mix "Remove", "Delete", "Discard" for one operation).
- A dialog's confirm button repeats the verb of its title: title "Delete client?" → button "Delete client".
- Links describe the destination ("View all invoices"), never "click here".
- Icon-only buttons need an accessible name that also names the record in a row ("Edit invoice INV-1042").

## Errors

- Say what happened, why if known, and how to fix it: "Card number is too short. Enter 16 digits."
- Put the message next to the field (R-FO1) and keep the user's input.
- No blame ("You entered an invalid…"), no codes alone, no exclamation marks.
- System errors: what failed, whether data is safe, the next step ("Could not save. Your changes are kept. Try again or copy them.").
- Never announce success before the host confirms it.

## Empty states

Three kinds, three messages:

| Kind | Say | Offer |
|---|---|---|
| First use (no data yet) | what will appear here | the action that creates the first item |
| No results (filter / search) | which filter hides everything | "Clear filters" |
| Error (could not load) | that loading failed, not that data is missing | Retry, when retry exists |

## Microcopy

- Labels are nouns ("Due date"), helper text explains format or limits ("DD/MM/YYYY", "Max 10 MB").
- Units, currency, time range and comparison baseline are written next to every KPI ("vs last 30 days").
- Numbers and dates use `Intl` formatting of the user's locale.
- Sentence case for UI text; keep proper nouns and product terms as the glossary says.
- Loading text names the work ("Loading invoices…"); long waits say what is happening (R-ST1).
- Destructive confirmations state the object, the consequence and whether it can be undone.

## Landing copy (page type `landing`)

- Hero heading: what the product does for whom, about 6–12 words; no slogan that needs the lead to explain it.
- Lead: one or two lines with the concrete outcome or the main proof.
- CTA label: verb + value ("Start free trial", "Book a 20-minute demo"); the same label everywhere on the page (L-CTA-1). Avoid "Learn more" as the primary action.
- Secondary CTA: quiet and different in kind ("See pricing", "Watch the 2-minute tour").
- Plan names describe who they are for ("Solo", "Team", "Company") and the highlighted plan says why ("Fits teams of 5–20").
- Prices state currency, unit and period ("$12 per user / month, billed yearly"); savings are exact ("Save 20 %"), never vague.
- Proof copy names its source; no invented quotes or figures.

## Length and translation (harden)

- Allow +30–40 % text length for translations; buttons and tabs wrap or grow, never clip.
- Do not build sentences from fragments; give translators whole strings with placeholders.
- Test long names, long numbers, empty values and right-to-left if the product supports it.
