# Layout and responsive behavior

Proposed starter breakpoints are mobile <768px, intermediate 768–1199px, wide ≥1200px. They are not the measured source breakpoints. Introduce another breakpoint only when content requires it. CSS and JS should use the same media expression; CSS variables cannot directly parameterize media-query conditions in ordinary CSS.

Device sizes, Safari / Samsung Internet rules and the full test matrix: [screens and devices](screens-devices.md).

## Wide screens: another region, not wider cards (R-SP7, PROPOSED)
Extra width is spent in this order: a second or third region beside the main one, then more columns of the same kind, then margin. Never on longer lines or stretched cards. The structure below 1600 does not change.

| Tier | Frame (`--q-max`, page padding included) | Dashboard in `examples/` | Landing (`--q-max-landing`) |
|---|---|---|---|
| wide 1200–1599 | the window | 4 KPI; urgent list; chart + side column; table below | 1280 |
| wide-2 1600–2199 (1920 at 100 %, 2K at 125 / 150 %) | 1760 | 4 KPI; chart and table on the left, 380 px side panel that stays in view | 1440 |
| ultra ≥ 2200 (2560 at 100 %) | 2360 | 4 KPI; chart, panel and table in one row | 1680 |

- With a 240 px sidebar these frames leave no empty margin at 1920 and 2560; only wider screens get one, centred.
- Regions follow DOM order from left to right, so keyboard and reading order match. What sits in a side panel must also be reachable on a phone: it stacks below. A list that needs action does not go there: it stands before the first chart at every width, in the DOM too.
- `--q-max-fluid` gives pages without a sidebar the same frame with a side margin. The 18px root (`--q-root-2k`) stays off unless `[data-q-2k]` is set.
- Nothing useful to put in the extra region? Keep the narrower frame. Do not invent a widget to fill space.

## Phones (360–430)
One column, side margin 16, card padding 16, gap 12, top bar 56–64 px (a 44 px touch target plus padding). The first figures should show without scrolling: short KPI cards go two per row (one per row below 340 px), the page title stays one or two lines. No horizontal page scroll; only a table or a strip scrolls inside its own region. A control bar that does not fit drops words before it drops controls.

## Container queries
Cards, KPIs and charts adapt to the space they get, not to the viewport: set `container-type: inline-size` on the card grid or region and write `@container` rules for the card layout. A collapsed sidebar or an opened side panel then reflows cards without a new breakpoint. Keep a sensible default for browsers without container-query support.

## Parent-aware styling with `:has()`
Use `:has()` to style a parent from its content (a card with an image, a field group with an invalid input, a table row with a checked box) instead of adding state classes in JS. Keep the selector short and anchored on a class, never `:has()` on `body` or `*`, because wide selectors are slow to match. The base style must already be usable alone: browsers without `:has()` ignore the whole rule, so put only an enhancement in it (a highlight, a denser layout), never the only way to show an error or a selection.

## Shell
At wide widths use a sidebar + minmax(0, 1fr) content column. Apply min-width:0 to grid/flex children; cap inner content at `--q-max`. The sidebar may collapse to an icon rail on desktops. Keep navigation labels in the accessibility tree even when visually hidden and provide names for rail controls. At mobile widths use a dismissible drawer with a visible close action; it must not remain focusable offscreen. Do not compress a desktop rail into a horizontal data region. Fixed and sticky shell parts add `env(safe-area-inset-*)` padding; the viewport meta includes `viewport-fit=cover`; every `100dvh` follows a `100vh` fallback line.

## Dashboard
Use a 12-column grid where necessary, or `repeat(4, minmax(0, 1fr))` for KPI cards, 2 columns below 1200 px and on phones, 1 below 340 px. A primary plot can span 2/3 of the content on desktop, with a secondary summary beside it; stack in reading order on small screens. Avoid CSS reordering that contradicts keyboard/DOM order. Stretch only comparable cards; a data table should not get a fixed height just to align with decoration.

## Tables and long content
Wrap a wide table in its own labeled scroll region. Preserve header/cell relationships. Do not hide every secondary column without a detail route or reveal action. A card view is appropriate only when records can still be compared. Wrap long names with overflow-wrap:anywhere; monetary columns stay aligned and use tabular numbers. Use logical properties for directionality. Wide screens do not stretch table columns to fill space.

## Viewport checks
Core matrix (7): 2560×1440, 1920×1080, 1440×900, 1280×800, 768×1024, 390×844, 360×780. Extended before release: 1536×864, 412×891, 440×956, 874×402 landscape, 320 CSS pixels wide, zoom 200%. Also long localization and reduced-height landscape. Check document.scrollWidth <= viewport width; allow intentional table-internal scrolling. Verify sticky headers, safe-area insets, keyboard covering forms, drawer scroll locking and focus restoration. A desktop browser resized to mobile is not a real-device test.
