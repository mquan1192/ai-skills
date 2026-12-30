# Tables, filters and row actions

Purpose: compare records and perform contextual operations. Anatomy: caption, filter/search region, column headers, rows, action names, result count, optional pagination/bulk actions. Preserve the host sort/filter/selection contracts.

Themes: opaque surface for scanning, quiet row dividers, visible focus and selected tint plus checkbox/text. Use tabular numbers and align amounts to the end. Status badge has text, not color alone. Row hover must not imply an action when only a button is actionable.

Responsive: table inside a labeled overflow:auto region; min-width based on content, not page width. The row action is reachable without sideways scrolling, and the page shows that more columns exist (`.has-row-action` in examples/patterns.css, two observers in dashboard.js):
- Order the columns by need: name, status, then the rest; the action last. At 390 px name, status and action fit side by side.
- Fix the action column: `position: sticky; inset-inline-end: 0` with an opaque background in both themes. `border-collapse: separate`, or its edge line is not drawn.
- `scroll-padding-inline-end` on the region, as wide as that column: a focused control never stops under it.
- While columns are out of sight: a line of text above the table that names them, and an edge shadow that goes away at the end of the scroll. Text, because phones hide scrollbars.
Mobile detail view may supplement a table, but do not convert rows to disconnected cards if comparison is central. Sticky columns require background tokens in both themes and must not cover focused actions.

States: unsorted/ascending/descending, filtered, no match, selected, loading, failure, pending row operation. Put aria-sort on the th being sorted; header button names include the sortable field. Announce result count after user filtering. Keep focus on a stable control after rerender.

Motion: optional 120ms row feedback, no whole-table stagger. Insert/remove animations must preserve row semantics and avoid sending keyboard focus to body. Reduced motion displays final rows immediately.

Implementation: dashboard.js demonstrates local search/status filtering, amount sorting and named Details actions; it does not simulate real invoices or server writes. Production destructive actions need the app's confirmation/undo and permission rules. Do not call table state "saved" until the host operation succeeds.

Reference: Cirrel orders/products snapshots, the Ledge and Coffer screen inventory. Filter/sort controls present in DOM are VERIFIED presence; their source behavior is UNKNOWN until tested. Proposed behavior is implemented and tested in the local example.

Effects: E-ROW-1 row hover, E-ROW-2 row actions on hover / focus, E-ROW-3 new-row flash — see [effects components](../references/effects-components.md). Optional.
