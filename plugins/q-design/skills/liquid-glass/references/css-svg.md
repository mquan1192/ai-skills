# Path A: liquid glass with CSS and SVG

Contents: 1. Files · 2. Steps, 2a. Themes · 3. How it works · 4. Values to change · 5. Limits

Glass tiers, layering rules and the reasons behind the fallbacks are in the `web` skill, `references/glass.md`: they apply here and are not repeated. This page adds only what liquid glass has on top of the `clear` tier: an edge that bends what is behind it.

## 1. Files

| File in `assets/css/` | Use |
|---|---|
| `liquid-glass.css` | The look: solid base, frosted upgrade, all fallbacks, both themes |
| `liquid-glass.js` | Optional: bends the backdrop at the edge, in Chromium only |
| `demo.html` | Runs from disk: open it in a browser; switch Auto / Light / Dark, button "Solid" shows the fallback |
| `contrast.json` | Input of `q design contrast-gate` for the shipped colours |

## 2. Steps

1. Copy `liquid-glass.css` into the project's styles; add `liquid-glass.js` only when the user wants the bend.
2. Map the `--lg-*` variables to the project's tokens, in a `:root` rule after this file. Each value must change with the theme: a token that does, or `light-dark(<light>, <dark>)`. Keep `--lg-solid` opaque.
3. Mark the floating layer, with the lens as its first child:

```html
<nav class="lg lg--bar" aria-label="Main">
  <span class="lg__lens" aria-hidden="true"></span>
  <a class="lg__item" href="/" aria-current="page">Home</a>
  <a class="lg__item" href="/search">Search</a>
</nav>
```

4. With the script: `LiquidGlass.start()` after the elements exist. In a framework call it on mount and `LiquidGlass.stop()` on unmount. Options: `selector`, `scale` (bend, default 70), `blur` (px, default 3). It handles the first three matching elements.
5. Give the page its theme: § 2a.
6. Run the checks of `SKILL.md`.

### 2a. Themes

The glass takes the `color-scheme` that is in force where it stands (through `light-dark()`), so glass and page cannot differ once the page says what it is. The file sets it only for `data-theme`; the rest is the host page's part:

| Host page | What it must set |
|---|---|
| `data-theme="light"` or `"dark"` on `<html>` | Nothing for the glass: the file sets `color-scheme: only light` / `only dark` |
| Another switch (class, other attribute) | `color-scheme: only light` / `only dark` in its own rules for each theme |
| Follows the device through `prefers-color-scheme` | `color-scheme: only light` on `:root`, and `only dark` on `:root` inside `@media (prefers-color-scheme: dark)`. Without it the glass stays light on the dark page: CSS cannot see that the page went dark |
| Light only | Nothing: the glass is light on a dark device too |
| Browsers without `light-dark()` (before Chrome 123, Safari 17.5, Firefox 120) | `data-theme="dark"` is the only way to dark glass; otherwise light, still readable |

The colour lock is the page's part too, a style sheet cannot set it alone: `<meta name="darkreader-lock">`, `<meta name="color-scheme">` with the same value, and a theme script in `<head>` that is not deferred. `demo.html` shows all three.

## 3. How it works

| Layer | What it does |
|---|---|
| `.lg` | Opaque background. This is what every fallback returns to |
| `.lg__lens` | Holds tint, rim light and `backdrop-filter`, so menus and `position: fixed` children of `.lg` keep working |
| `--lg-filter` | Set by the script: `url(#…) blur() saturate()`. Unset = plain blur |
| SVG filter | `feImage` (a map of the element's size, drawn on a canvas: red = shift in x, green = shift in y, 128 = none) into `feDisplacementMap` |

Two traps when you write your own version:

- The filter region must be in px. `width="100%"` of an inline SVG of size 0 is 0: the filter then runs, shows blur and colour, and bends nothing.
- `@supports (backdrop-filter: url(#x))` can be true in engines that do not draw it (from general knowledge, tested here in Edge only). The script therefore also asks for Chromium through `navigator.userAgentData`, which exists only on `https:`, `localhost` and local files. Elsewhere the glass stays frosted.

## 4. Values to change

| Variable | Default | Note |
|---|---|---|
| `--lg-tint` | alpha .78 | Lower looks clearer but must pass `q design contrast-gate` over black and white. Over a fixed, known image, test that image's lightest and darkest colours instead |
| `--lg-blur` | 14px | Frosted look only; never above 30px |
| `--lg-radius`, `--lg-pad` | 28px, 6px | Inner corners = radius − pad |
| `--lg-solid`, `--lg-text`, `--lg-focus` | per theme | Take them from the project's tokens |

All values are PROPOSED.

## 5. Limits

- Chromium draws the bend; Safari and Firefox show the frosted look. Do not promise the bend to users of those browsers.
- Each size change redraws the map: do not animate width or height of a glass element; move it with `transform`.
- The script skips elements above 1200 px on a side. A full-width bar on a wide screen stays frosted.
- A content security policy needs `img-src data:` for the map. Without it, leave the script out.
- Performance was not measured on weak devices. If scrolling stutters, drop the script first, then the blur.
