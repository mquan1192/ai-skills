# Component lookup and anatomy contract

For each component record purpose, anatomy, light/dark roles, responsive behavior, states, motion lifecycle, accessibility, implementation, evidence and confidence. The pattern files provide the proposed contract; source-specific inventories and screenshots of the reference demos are not published. Do not turn UNKNOWN source states into supported behavior.

| Component | Read | Critical state |
|---|---|---|
| Sidebar/navigation | ../patterns/sidebar.md | rail, mobile drawer, current page |
| Theme switch | light-dark-themes.md § Switch | three positions visible, arrow keys, choice kept after reload |
| Topbar/search | ../patterns/interactions.md | empty results, Escape, focus return |
| KPI/card/widget | ../patterns/cards.md | comparable timeframe, loading, hover |
| Chart | ../patterns/charts.md | legend, focus/tooltip, paused/live |
| Table/row actions | ../patterns/tables.md | sort/filter, selected, empty/error |
| Filter/tabs/dropdown | ../patterns/interactions.md | selected, expanded, keyboard |
| Input/button/badge | ../patterns/forms.md | invalid, disabled, pending |
| Modal/drawer | ../patterns/modals.md | open, cancel, validation |
| Article, long text | typography.md § Running text | paragraph gap, real quotes with source, line length |
| Tooltip/toast | ../patterns/interactions.md | accessible description/live message |
| Date picker | ../patterns/forms.md | invalid range, keyboard grid |
| Skeleton/empty/error | ../patterns/cards.md | stable dimensions, retry |

Use native elements or the project's tested primitives. Do not invent incomplete ARIA widgets where a select, button, dialog or details element works. State tokens belong in tokens/semantic.json; actual state behavior belongs in the component controller.

## Edge-case matrix per component

Show or test each component in these cases, next to the normal one; one row per case in the review sheet. Idea from the shadcn/ui showcase guidance (MIT), rewritten.

| Case | What to check |
|---|---|
| Long text | Wraps or truncates with a way to read the full value; no overflow at 375 px; a long unbroken word or ID |
| Empty | Says what is missing and what to do next; no blank box |
| Error | Message names the field and the fix; the entered value is kept; not colour only |
| Loading | Skeleton or spinner keeps the final size; no layout jump; pending blocks a second submit |
| Many items | 1, 3 and 200 items; scroll or pagination works |
| Missing image or icon | A fallback, with the same dimensions |
| Disabled | Still readable; contrast rule per [contrast gate](contrast-gate.md) |
| Japanese / Vietnamese text | Longer labels and tone marks fit; see [typography](typography.md) § CJK and Vietnamese UI text |

Record the cases not tested as UNKNOWN; do not claim support.
