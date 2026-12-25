Checked in Chromium and with Dart Sass 2.3.0 and Stylelint 18.3.0 on Linux, 2026-12-24.

# CSS: ten faults with Bad / Good pairs

A code such as `CSS-ACC-01` names a rule of the pack: `q code rules css --code CSS-ACC-01` prints it. "Found by" names the lint rule or the scan pattern that reports the fault; `read` means that only a reader finds it. Every Bad block is valid CSS or passes the Sass compiler without an error. A project rule wins over this file.

## Contents

1 focus ring · 2 layers · 3 specificity · 4 grid item too wide · 5 stacking · 6 sticky · 7 container query · 8 Sass 2 · 9 wrong custom property · 10 formula on `:root`

## Pairs

### 1. `CSS-ACC-01`: a focus ring that some people never see

```css
/* Bad: high contrast mode removes `box-shadow`, and `outline: none` removed the rest */
.btn:focus-visible { outline: none; box-shadow: 0 0 0 3px #06c; }
```

```css
/* Good */
.btn:focus-visible { outline: 3px solid #06c; outline-offset: 2px; }
```

`outline` follows the rounded corners in current browsers. Found by: scan `outline-none`.

### 2. `CSS-CASC-01`: a rule without a layer beats every layer

```css
/* Bad: `a:any-link` stands in no layer, so it wins over `.notice a` with its higher specificity */
@layer base, components;
@layer components { .notice a { color: rgb(255 255 255); } }
a:any-link { color: rgb(0 0 255); }
```

```css
/* Good */
@layer base, components;
@layer base { a:any-link { color: rgb(0 0 255); } }
@layer components { .notice a { color: rgb(255 255 255); } }
```

Libraries and resets go into the first layer: `@import url("reset.css") layer(base)`. Found by: read.

### 3. `CSS-CASC-03`: `:not(#none)` counts as an `id`

```css
/* Bad: `.item-done` never wins against two ids */
#page .list:not(#none) .item { color: rgb(9 9 9); }
.item-done { color: rgb(0 128 0); }
```

```css
/* Good */
:where(#page .list) .item { color: rgb(9 9 9); }
.item-done { color: rgb(0 128 0); }
```

`:is()`, `:not()` and `:has()` take the strongest selector in their list. Found by: read; the specificity shown by the developer tools.

### 4. `CSS-LAYOUT-01`: one long line makes the page wider

```css
/* Bad: `1fr` is `minmax(auto, 1fr)`: a long `pre` or table pushes the column out */
.page { display: grid; grid-template-columns: 200px 1fr; }
```

```css
/* Good */
.page { display: grid; grid-template-columns: 200px minmax(0, 1fr); }
```

In a flex row the same repair is `min-width: 0` on the item. The `pre` itself has `overflow: auto`. Found by: read.

### 5. `CSS-LAYOUT-02`: `z-index: 9999` stays below

```css
/* Bad: each `.card` starts a stacking context, so the next card covers the menu */
.card { transform: translateZ(0); }
.card .menu { position: absolute; z-index: 9999; }
```

```css
/* Good */
.card { transform: translateZ(0); }
.card:has(.menu:not([hidden])) { position: relative; z-index: 1; }
.card .menu { position: absolute; }
```

Often better: `popover` or `<dialog>`, which stand above everything. Found by: read.

### 6. `CSS-LAYOUT-04`: `sticky` that does not stick

```css
/* Bad: `overflow-x: hidden` makes `.shell` the scroll container, and it never scrolls */
.shell { overflow-x: hidden; }
.shell .head { position: sticky; top: 0; }
```

```css
/* Good */
.shell { overflow-x: clip; }
.shell .head { position: sticky; top: 0; }
```

Found by: read.

### 7. `CSS-LAYOUT-05`: a container query on the element itself

```css
/* Bad: the query looks for an ancestor container, and there is none */
.tile { container-type: inline-size; }
@container (min-width: 400px) { .tile { display: flex; } }
```

```css
/* Good */
.tile-box { container-type: inline-size; }
@container (min-width: 400px) { .tile { display: flex; } }
```

`.tile-box` is a wrapper around `.tile`. It takes no width from its content, so it needs a width from outside. Found by: read.

### 8. `CSS-SASS-02`: Sass passes broken text without an error

```scss
/* Bad: from Dart Sass 2.0 the output is `padding: 12px / 2` and `background: darken(#0a5cff, 8%)`: the browser drops both */
.box { padding: $gap / 2; }
.box:hover { background: darken($brand, 8%); }
```

```scss
/* Good */
.box { padding: math.div($gap, 2); }
.box:hover { background: color.adjust($brand, $lightness: -8%); }
```

At the top of the file: `@use "sass:color"; @use "sass:math";` `$gap: 12px; $brand: #0a5cff;` in both blocks. Dart Sass 1 divides and only warns. Found by: scan `sass-old-call`.

### 9. `CSS-VAR-01`: the line above is no fallback

```css
/* Bad: `20px` is no colour; the browser finds out too late, and both fallbacks are gone: the text takes the colour of the parent */
.label { --ink: 20px; color: rgb(1 2 3); color: var(--ink, rgb(4 5 6)); }
```

```css
/* Good */
@property --ink { syntax: "<color>"; inherits: true; initial-value: rgb(4 5 6); }
.label { --ink: 20px; color: var(--ink); }
```

`@property` gives a type and a value that is used instead; it is in all browsers since 2024-07. Found by: read.

### 10. `CSS-VAR-02`: a formula on `:root` does not follow

```css
/* Bad: `--pad` was made with the `--space` of `:root` and is inherited as `calc(16px * 2)` */
:root { --space: 16px; --pad: calc(var(--space) * 2); }
.compact { --space: 8px; }
.compact .cell { padding: var(--pad); }
```

```css
/* Good */
:root { --space: 16px; }
.compact { --space: 8px; }
.compact .cell { --pad: calc(var(--space) * 2); padding: var(--pad); }
```

Write the formula where it is used, or on `*` when many elements need it. Found by: read.
