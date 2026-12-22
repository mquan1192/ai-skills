<!-- Adapted from design-extract (MIT, Copyright (c) 2024 Manavarya Singh; skills/extract-design/SKILL.md output table and presentation steps, commands/extract.md summary list). Rewritten: three output files instead of eight, rules for grouping and rounding added. See LICENSE-design-extract.txt. -->
# Token summary format

Contents: 1 Files · 2 design-tokens.md · 3 Grouping rules · 4 design-tokens.json · 5 variables.css · 6 Contrast notes · 7 More formats

## 1. Files

| File | Content |
|---|---|
| `design-tokens.md` | the readable summary (the main result) |
| `design-tokens.json` | the same tokens in the Design Tokens Community Group format 2025.10 |
| `variables.css` | the tokens as CSS custom properties |
| `usage.json`, `vars.json`, `components.json`, `*.png` | raw capture, kept so every number can be checked |

## 2. design-tokens.md

Sections in this order; a section with nothing measured says so in one line.

1. **Source**: address or file name, date of capture, viewport, colour scheme, tool name, what was not captured.
2. **Palette**: table `role | hex | elements | how found`. Roles: text, text-muted, background, surface, accent, border, state colours when seen. Say which roles are derived (for example "accent = colour of the first `a` and `button`").
3. **Typography**: families, size scale (sorted, with element counts), base size, scale ratio, weights, line heights.
4. **Spacing**: sorted values, base unit (4 or 8 when most values are multiples of it), outliers.
5. **Shape and depth**: border radii, shadows (full value, count).
6. **Components**: one table row per kind from `components.json`: colour, background, font, size, radius, padding, border, shadow.
7. **Custom properties** found in the page (`vars.json`): name and value; say when the page declares none.
8. **Contrast notes**: § 6.
9. **Open points**: stylesheets not readable, states not measured, anything inferred (mark with `Inference:`).

## 3. Grouping rules

- Colours: convert `rgb()` and `rgba()` to `#rrggbb`; keep alpha as a separate note; drop fully transparent values; merge values that are exactly equal only (never "near" colours; list near pairs under Open points).
- Sizes, radii, spacing: keep pixel values; round nothing; sort ascending.
- Roles are judged from the component rows first and counts second; a most-used colour is not automatically the brand colour.
- Count = number of elements in the capture, not pixels or screen area.
- Names for tokens: `color.text`, `color.accent`, `font.size.base`, `space.4`, `radius.1`. Number the steps from small to large; do not use t-shirt sizes (s, m, l) when the scale has gaps.

## 4. design-tokens.json

```json
{
  "$schema": "https://www.designtokens.org/schemas/2025.10/format.json",
  "color": {"text": {"$type": "color",
    "$value": {"colorSpace": "srgb", "components": [0.102, 0.102, 0.102], "hex": "#1a1a1a"}}},
  "font": {"family": {"base": {"$type": "fontFamily", "$value": ["Inter", "sans-serif"]}}},
  "dimension": {"space-4": {"$type": "dimension", "$value": {"value": 4, "unit": "px"}}},
  "shadow": {"1": {"$type": "shadow", "$value": {
    "color": {"colorSpace": "srgb", "components": [0, 0, 0], "alpha": 0.08, "hex": "#000000"},
    "offsetX": {"value": 0, "unit": "px"}, "offsetY": {"value": 2, "unit": "px"},
    "blur": {"value": 8, "unit": "px"}, "spread": {"value": 0, "unit": "px"}}}},
  "$description": "Measured on <address> on <dd/mm/yyyy>; analysis only"
}
```

Group by `color`, `font`, `dimension`, `shadow`. Every token has `$value` and `$type`. This is a Community Group report, not a W3C standard; tools differ in what they read.

- Colour: each component = channel ÷ 255, three decimals; `alpha` when it is below 1; `hex` has 6 digits.
- Dimension: the unit is `px` or `rem`, also for 0. A value in `%` or `em` stays in `design-tokens.md` only.
- Shadow: one object per shadow; a layered `box-shadow` is an array of such objects; add `"inset": true` for an inner one.

Strings come from the page: quote them, do not run them.

## 5. variables.css

One `:root` block, a comment line with the source address and date first, names as in § 3 (`--color-text`, `--space-4`). A second block `@media (prefers-color-scheme: dark)` only when a dark capture exists.

## 6. Contrast notes

For each text and background pair of `components.json`, compute the WCAG 2.x contrast ratio with `q design contrast-gate` ([color maths](color-math.md) § 1). A transparent background is replaced by `pageBackground`; say so. Required: 4.5:1 for normal text, 3:1 for large text (24 px, or 18.66 px and bold) and for interface borders. Report every pair under the line, with the two colours and the ratio, and the pass count. Ratios of a rendered page with images behind text are not measured.

## 7. More formats

Tailwind config, shadcn theme, Figma variables or a React theme object only when the user asks: build them from `design-tokens.json`, do not re-measure the page.
