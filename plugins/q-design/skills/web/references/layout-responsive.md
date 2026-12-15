# Layout and responsive behavior

Proposed starter breakpoints are mobile <768px, intermediate 768–1199px, wide ≥1200px. They are not the measured source breakpoints. Introduce another breakpoint only when content requires it. CSS and JS should use the same media expression; CSS variables cannot directly parameterize media-query conditions in ordinary CSS.

Device sizes, Safari / Samsung Internet rules and the full test matrix: [screens and devices](screens-devices.md).

## Enhancement tiers for wide screens (PROPOSED)
Two optional tiers change only maximum width, gaps and column counts; the structure below 1600 is unchanged.
- **wide-2** 1600–2199 (`--q-bp-wide2`): 1920 at 100 %, 2K at 125 / 150 %. Content ≤ 1600–1680, gap 20–24, optional fixed right panel.
- **ultra** ≥ 2200 (`--q-bp-ultra`): 2560 at 100 %. Content ≤ 1920 centred, up to 6 KPI columns or 3 regions. An 18px root (`--q-root-2k`) is off by default and enabled only with `[data-q-2k]` on `<html>`.
- `--q-max-fluid` can replace several media queries for the content cap. Running text stays ≤ 65ch at every width.

## Container queries
Cards, KPIs and charts adapt to the space they get, not to the viewport: set `container-type: inline-size` on the card grid or region and write `@container` rules for the card layout. A collapsed sidebar or an opened side panel then reflows cards without a new breakpoint. Keep a sensible default for browsers without container-query support.

## Parent-aware styling with `:has()`
Use `:has()` to style a parent from its content (a card with an image, a field group with an invalid input, a table row with a checked box) instead of adding state classes in JS. Keep the selector short and anchored on a class, never `:has()` on `body` or `*`, because wide selectors are slow to match. The base style must already be usable alone: browsers without `:has()` ignore the whole rule, so put only an enhancement in it (a highlight, a denser layout), never the only way to show an error or a selection.

## Shell
At wide widths use a sidebar + minmax(0, 1fr) content column. Apply min-width:0 to grid/flex children; cap inner content at 1440px (or `--q-max-fluid` in the enhancement tiers). The sidebar may collapse to an icon rail on desktops. Keep navigation labels in the accessibility tree even when visually hidden and provide names for rail controls. At mobile widths use a dismissible drawer with a visible close action; it must not remain focusable offscreen. Do not compress a desktop rail into a horizontal data region. Fixed and sticky shell parts add `env(safe-area-inset-*)` padding; the viewport meta includes `viewport-fit=cover`; every `100dvh` follows a `100vh` fallback line.

## Dashboard
Use a 12-column grid where necessary, or repeat(auto-fit,minmax(min(100%,16rem),1fr)) for equal KPI cards. A primary plot can span 2/3 of the content on desktop, with a secondary summary beside it; stack in reading order on small screens. Avoid CSS reordering that contradicts keyboard/DOM order. Stretch only comparable cards; a data table should not get a fixed height just to align with decoration.

## Tables and long content
Wrap a wide table in its own labeled scroll region. Preserve header/cell relationships. Do not hide every secondary column without a detail route or reveal action. A card view is appropriate only when records can still be compared. Wrap long names with overflow-wrap:anywhere; monetary columns stay aligned and use tabular numbers. Use logical properties for directionality. Wide screens do not stretch table columns to fill space.

## Viewport checks
Core matrix (7): 2560×1440, 1920×1080, 1440×900, 1280×800, 768×1024, 390×844, 360×780. Extended before release: 1536×864, 412×891, 440×956, 874×402 landscape, 320 CSS pixels wide, zoom 200%. Also long localization and reduced-height landscape. Check document.scrollWidth <= viewport width; allow intentional table-internal scrolling. Verify sticky headers, safe-area insets, keyboard covering forms, drawer scroll locking and focus restoration. A desktop browser resized to mobile is not a real-device test.
