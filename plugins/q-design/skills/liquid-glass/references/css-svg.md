# Path A: liquid glass with CSS and SVG

Contents: 1. Files · 2. Steps · 3. How it works · 4. Values to change · 5. Limits

Glass tiers, layering rules and the reasons behind the fallbacks are in the `web` skill, `references/glass.md`: they apply here and are not repeated. This page adds only what liquid glass has on top of the `clear` tier: an edge that bends what is behind it.

## 1. Files

| File in `assets/css/` | Use |
|---|---|
| `liquid-glass.css` | The look: solid base, frosted upgrade, all fallbacks, both themes |
| `liquid-glass.js` | Optional: bends the backdrop at the edge, in Chromium only |
| `demo.html` | Runs from disk: open it in a browser; button "Solid" shows the fallback |
| `contrast.json` | Input of `q design contrast-gate` for the shipped colours |

## 2. Steps

1. Copy `liquid-glass.css` into the project's styles; add `liquid-glass.js` only when the user wants the bend.
2. Map the `--lg-*` variables to the project's tokens. Keep `--lg-solid` opaque.
3. Mark the floating layer, with the lens as its first child:

```html
<nav class="lg lg--bar" aria-label="Main">
  <span class="lg__lens" aria-hidden="true"></span>
  <a class="lg__item" href="/" aria-current="page">Home</a>
  <a class="lg__item" href="/search">Search</a>
</nav>
```

4. With the script: `LiquidGlass.start()` after the elements exist. In a framework call it on mount and `LiquidGlass.stop()` on unmount. Options: `selector`, `scale` (bend, default 70), `blur` (px, default 3). It handles the first three matching elements.
5. Themes follow the system; `data-theme="light"` or `"dark"` on `<html>` overrides. Other theme switches: copy the dark block under the project's own selector.
6. Run the checks of `SKILL.md`.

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
