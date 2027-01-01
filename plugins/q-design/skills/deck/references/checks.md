# Deck checks

Rules of `q design deck-check` (HTML and PDF, no browser) and `q design deck-pdf` (browser measure, print, PDF). FAIL must be fixed; CHECK needs a person to look. Rule IDs are never reused.
These two commands, and `q design contrast-gate` after a palette change, are the checks of a deck. `q design render-check` is not: it asks a page to fit 375 and 768 px, and a slide is 1280 px wide by design.

| Rule | Level | What it finds | Fix |
|---|---|---|---|
| D01 | FAIL | `<html>` without `lang` | `lang="vi"`, `"en"` or `"ja"`; fonts and line breaks depend on it |
| D02 | FAIL | no `<title>` | the deck title; it becomes the PDF title |
| D03 | FAIL | no `<section class="slide">` | start from `templates/deck.html` |
| D04 | FAIL | network address, script or embedded document (print skill rules H08 / H12) | one file, inline CSS and SVG; `deck-pdf` stops with exit 4 |
| D05 | FAIL | `@page size` missing or not 16:9 | `@page { size: 1280px 720px; margin: 0; }` |
| D06 | FAIL / CHECK | slide without `<h1>` / `<h2>` (FAIL); title ending with a period (CHECK) | a title that states the message, no final period |
| D07 | CHECK | content slide without a chart, table, figure, image or layout block | a layout of the template, or a figure |
| D08 | CHECK | more than 90 words (180 CJK characters) or 6 bullets on a slide | detail to the speaker notes, or split |
| D09 | FAIL | placeholder or template text (lorem, TODO, sample lines of the template) | write the real content |
| D10 | CHECK | font size below 15 px / 11 pt (screen-only CSS is skipped) | cut words or split instead of shrinking |
| D11 | FAIL / CHECK | image without `alt` (FAIL); inline SVG without `<title>` or `aria-label` (CHECK) | add the text alternative |
| D12 | CHECK | the same `data-layout` on 3 slides in a row | vary the layout |
| D13 | CHECK | slide without `<aside class="notes">` (only with `--require-notes`) | add notes right after the slide |
| D14 | CHECK | slide count outside 1–2.5 minutes per slide (only with `--minutes`) | cut or merge slides |
| D15 | CHECK | a border or underline under `h1` / `h2` | space or size instead of a rule |
| D16 | FAIL | an id used more than once (two inlined SVGs, a copied slide) | its own id for each element; change `aria-labelledby` and `url(#…)` too |
| D20 | FAIL | `deck-pdf`: content taller or wider than its slide, an element outside the slide, a slide box not 1280 × 720 px, or no render result | cut words, split, roomier layout |
| D21 | FAIL | PDF page count differs from the slide count | fix D20 lines; keep `break-after: page` on `.slide` |
| D22 | FAIL | a PDF page that is not 16:9 | keep the `@page` size; print with `deck-pdf` |
| D23 | FAIL / CHECK | a colour pair of `:root` below its contrast: text pairs 4.5:1; `--c-on-dark` on `--c-accent` and `--c-dominant` on `--c-support` 3:1. FAIL when a slide shows the pair, CHECK when none does yet or a colour is not written as hex or `rgb()` | make one of the two colours darker or lighter |
| D24 | FAIL / CHECK | `deck-pdf`: text smaller than 15 px as the slide shows it, also inside a scaled SVG; FAIL below 10 px | a larger figure, or draw it again at that size (`--width-mm`, `--height-mm`) |
| D25 | FAIL / CHECK | `deck-pdf`: text on a plain colour, also of a table row or column, below 4.5:1 (large text 3:1); FAIL below 3:1 | a darker or lighter colour |
| D26 | FAIL / CHECK | `deck-pdf`: a block lies over text (FAIL when half of it or more is covered), or two texts lie over each other (CHECK) | move or shrink one of them |
| D27 | CHECK | `deck-pdf`: a content slide with almost nothing under its title | add the evidence, or merge the slide |
| P01–P08 | as in the print skill | not a PDF, fonts not embedded (P05 FAIL), missing glyphs (P07 FAIL), text cut off at its page or clip box (P08 FAIL), no title or language (CHECK) | installed fonts with the needed characters; shorter text |
| P09 | CHECK | `lang` is Japanese and a Chinese or Korean font draws Japanese text | the font stack of the template; install a Japanese font |
| P10 | CHECK | an image below 144 px per inch of the PDF page (1.5 image px per slide px) | a larger image, or show it smaller |
| P11 | CHECK | a font stores digits, hyphens or icons under private-use codes, which some PDF readers cannot copy or search | the font stack and the `.num` rule of the template, no `tabular-nums` |

## Exit codes

| Command | 0 | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|
| `deck-check` | no FAIL | a FAIL | wrong arguments, unreadable file | — | — |
| `deck-pdf` | PDF written (or dry run) with no FAIL | a FAIL (PDF kept to look at) or printing failed | wrong arguments, PDF exists without `--force` | no browser, or the browser renders / prints nothing headless here | network load or code: nothing written |

On exit 3, hand over the HTML, say that no PDF was made and why; the user can print it from the browser (Ctrl+P, margins none, background graphics on).

Linux containers: the command looks for `microsoft-edge`, `google-chrome` and `chromium` on PATH. A Playwright browser is not on PATH: pass `--browser <path>`. Chromium refuses to start as root with its sandbox on. The kit never adds `--no-sandbox` by itself: run as a normal user, or use a browser command the environment already set up for root.

## What the commands cannot see

Contrast of text on images and gradients, reading order, a chart that misleads. Look at the pages (`q design shot DECK.html --page all`), or ask a fresh reviewer to look; the eye tests (greyscale, blur) are at the end of [slide design](slide-design.md) § 5.
