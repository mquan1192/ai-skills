<!-- Adapted from design-extract (MIT, Copyright (c) 2024 Manavarya Singh; commands/grade.md and commands/theme-swap.md): the idea of a letter grade over 8 dimensions with strengths and fixes, and of recolouring around a new primary by rotating the hue in OKLCH while neutrals stay. The rubric, thresholds and steps below are written for this plugin. See LICENSE-design-extract.txt. -->
# Grade and theme variant

Contents: 1 Grade · 2 Rubric · 3 Theme variant · 4 Checks after a theme

## 1. Grade (`--grade`)

Grade only what is measured in the capture. Output: `design-grade.md` with the letter, the score, one line per dimension (score and evidence: the numbers from the capture), the three strongest points and the three most important fixes. The rubric and its thresholds are this plugin's own choice, not a standard; say so in the file. Never grade a page you could not capture.

## 2. Rubric

Each dimension scores 0, 1 or 2. Total of 16.

| # | Dimension | 2 | 1 | 0 |
|---|---|---|---|---|
| 1 | Colour discipline | 12 or fewer distinct colours, clear roles | 13 to 20 | more than 20 |
| 2 | Type scale | 6 or fewer sizes, steps follow one ratio | 7 to 9 sizes | more than 9, no pattern |
| 3 | Spacing rhythm | 80 % or more of values are multiples of 4 | 50 to 79 % | under 50 % |
| 4 | Contrast | all measured text pairs at 4.5:1 or more | 80 % or more | under 80 % |
| 5 | Radius and shadow | 4 or fewer radii and 3 or fewer shadows | one of the two exceeded | both exceeded |
| 6 | Component consistency | same-role elements share style | small differences | conflicting styles |
| 7 | Token use | the page declares custom properties for colour and type | only some | none |
| 8 | Responsive evidence | narrow capture shows an adapted layout | not captured | broken or unchanged |

Letter: 14 to 16 = A, 12 to 13 = B, 10 to 11 = C, 8 to 9 = D, under 8 = F. A dimension that was not measured scores 1 and is marked "not measured".

## 3. Theme variant (`--theme <hex>`)

Goal: the same design around another brand colour. Neutrals, type, spacing, shadows and radii stay as they are.

1. Source primary: the accent of `design-tokens.md`, or the colour the user gives with `--from`. Say which.
2. Convert the source primary and the target to OKLCH ([color maths](color-math.md) § 2; needs Python 3, otherwise stop here and say that `--theme` did not run). Hue delta = target hue minus source hue.
3. Every colour with chroma 0.04 or more is an accent-family colour: add the hue delta to its hue, keep lightness and chroma, reduce chroma until the colour fits sRGB. Colours under 0.04 chroma (greys, near-white, near-black) stay.
4. Write `design-tokens.theme.json` (same shape as [token format](tokens-format.md)) and `theme-diff.md` with a table `token | before | after`, the hue delta, and the count of changed and unchanged colours.
5. The first line of the diff states: "X colours changed, neutrals kept, type, spacing and shadows kept".

## 4. Checks after a theme

- Recompute the contrast of every text and background pair with `q design contrast-gate`. A pair that was at 4.5:1 or more and now is below: change only the lightness of the text colour until it passes, and list the change in the diff.
- A third party's brand recoloured is a design experiment. Do not present the result as that brand's own design.
- The variant is made from tokens, not from the page: the page is not opened again.
