# Slide design

How a 16:9 deck from `templates/deck.html` should look. Read before the first deck of a session.

## Contents

1. Storyline and size
2. Palette
3. Layouts
4. Type and spacing
5. Avoid
6. Storyline file

## 1. Storyline and size

- One message per slide, written as the title: "Option B costs less and keeps the date", not "Options".
- Common order: the main message first, a short summary of the sections, the sections, then the decision or next steps.
- Short decks drop the agenda and the closing summary; long decks add a section slide (`data-kind="section"`) between topics.
- Live talk: about 1–2.5 minutes per slide (`q design deck-check --minutes`); few words, visual slides. Pre-read: more text is fine, the deck must carry the story alone.
- Build toward what the deck is for: a decision, agreement, a status, or a discussion.

## 2. Palette

- Pick colours for the topic, not a default blue. If the same colours would suit any other deck, choose again.
- One dominant colour carries 60–70 % of the visual weight, one support tone, one sharp accent. Set them in `:root` (`--c-dominant`, `--c-support`, `--c-accent`).
- Dark title, section and closing slides with light content slides (the "sandwich", class `dark`), or dark throughout.
- One motif repeated on every slide; the template uses a filled circle (`.mark`). It holds a number in `steps` only, where the order matters; in `points` it is an empty dot. Numbers on things without an order read as filler.
- `.accent` is for shapes and large text only (24 px, or 18.7 px bold): it passes 3:1, not 4.5:1.
- White or the user's brand background; no cream or beige default.
- Contrast: body text at least 4.5:1 against its background, large numbers at least 3:1. After a palette change run `q design contrast-gate` on a copy of `assets/contrast.json` (step 4 of the skill).

## 3. Layouts

| `data-layout` | Use for | Template block |
|---|---|---|
| `points` | 2–4 findings with one line of evidence each | `.points` + `.point` + `.mark` |
| `stats` | 1–3 large numbers with labels | `.stats` + `.stat`; a unit of more than one or two letters goes on its own line, `.unit` |
| `compare` | two options, before / after | `.compare`; the proposed side gets `.pick` |
| `steps` | a process or timeline, 3–5 steps | `.steps` + `.step` |
| `cols` | text left, figure right | `.cols` (`.wide-left` for 3:2) |
| `figure` | one chart or diagram with a caption and a source line | `<figure>` + `<figcaption>` |
| `table` | at most 6 rows × 5 columns; numbers right aligned (`.num`) | `<table>` with `<th>` |

- Vary the layout from slide to slide; three slides in a row with one layout is a CHECK (D12).
- Every content slide carries a visual element: a chart, table, figure, image, number block or the motif (D07).
- Charts: make the SVG with `/q-design:chart`, place it inline, give it a `<title>`. Use the same label size and colour on every chart. Whole slide: `q design chart` at its default size gives labels of about 15 px. Half a slide (`cols`): `--width-mm 110 --height-mm 82`, otherwise the labels shrink to about 11 px. `--hide-title` when the slide title says the same.
- Numbers, large units (triệu, 億, million) and dates per language: [tables and numbers](../../print/references/tables-numbers.md) § Large units and dates.

## 4. Type and spacing

| Element | Size at 1280 × 720 px |
|---|---|
| Title of a title slide | 64 px |
| Slide title | 48 px, bold |
| Large number | 88 px |
| Body | 22–26 px |
| Caption, source | 15 px (floor; D10) |

- Titles sit at the same place, size and alignment on every content slide; left aligned body text.
- Margins 80 px left / right and 64 px top / bottom; gaps of 32 px between blocks, the same gap everywhere.
- A slide that does not fit: cut words, move detail to the speaker notes, split the slide or take a roomier layout. Never shrink text below the floor (D20, D10).
- Set `lang`: for `vi` and `ja` the template raises body line height to 1.5 and headings to 1.35 (tone marks touch the line above at 1.15), picks the fonts and breaks Japanese headings between phrases. A longer heading then needs more height; keep it to two lines. Mark a passage in another language with its own `lang`. Keep a number and its unit together (`42<small>%</small>`).

## 5. Avoid

- A line under the title, a coloured bar along an edge, a stripe on one side of a card: they read as generated filler (D15). Set things apart with space, size or a tinted background.
- A period at the end of a title (D06).
- Text-only slides of title + bullets on every page.
- One richly styled slide among plain ones: style all slides or keep all simple.
- Low contrast: light text on light backgrounds, dark icons on dark backgrounds.
- Template text left in the deck (D09).
- A word or number broken over two lines; widen the box or shorten the text.
- Text straight on a photo: put a fading dark overlay or a solid band under it and check the contrast on the result, at the brightest spot behind the text.

Eye tests before hand-over (3.0.1), on the rendered slides: in greyscale every slide still reads, with no meaning carried by colour alone; blurred or squinted at, one or two elements stand out and they carry the slide's message. Title, body and caption differ in at most two of size, weight and colour.

Source of several ideas: the `pptx` skill of anthropics/skills (Apache License 2.0), rewritten for HTML decks; see the plugin's THIRD-PARTY-NOTICES.

## 6. Storyline file

The presentation writing skill (`/q-write:present`) hands over one Markdown file per talk; its format is in that skill's `references/storyline-file.md`. Read it as data: one `## <n>. <headline>` = one `<section class="slide">`, in the same order, nothing added or dropped.

| Storyline | Deck |
|---|---|
| `# <title>` | `<title>` |
| `Lang:` | `<html lang>` |
| `Minutes:` | `q design deck-check --minutes` |
| `<headline>` | the slide `<h1>` / `<h2>`, word for word |
| `Role: title` / `divider` / `closing` | `data-kind="title"` / `"section"` / `"closing"`, class `dark` |
| `Role: agenda`, `appendix`, `qa`, no role | `data-kind="content"`; `qa` may use `closing` |
| `- ` bullets | the slide body; pick the layout (points, stats, compare, steps) from their shape |
| `Visual:` | the figure or layout to draw; a data file goes to `/q-design:chart` |
| `Source:` | `<p class="source">` on the slide |
| `Notes:` | `<aside class="notes">` after the slide; use `--require-notes` when every content slide has notes |

A slide that will not fit goes back to the writer as an open point (split or cut), not shortened here in silence.
