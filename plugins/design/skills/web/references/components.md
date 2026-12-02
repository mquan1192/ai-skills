# Component lookup and anatomy contract

For each component record purpose, anatomy, light/dark roles, responsive behavior, states, motion lifecycle, accessibility, implementation, evidence and confidence. The pattern files provide the proposed contract; source-specific inventories and screenshots of the reference demos are not published. Do not turn UNKNOWN source states into supported behavior.

| Component | Read | Critical state |
|---|---|---|
| Sidebar/navigation | ../patterns/sidebar.md | rail, mobile drawer, current page |
| Topbar/search | ../patterns/interactions.md | empty results, Escape, focus return |
| KPI/card/widget | ../patterns/cards.md | comparable timeframe, loading, hover |
| Chart | ../patterns/charts.md | legend, focus/tooltip, paused/live |
| Table/row actions | ../patterns/tables.md | sort/filter, selected, empty/error |
| Filter/tabs/dropdown | ../patterns/interactions.md | selected, expanded, keyboard |
| Input/button/badge | ../patterns/forms.md | invalid, disabled, pending |
| Modal/drawer | ../patterns/modals.md | open, cancel, validation |
| Tooltip/toast | ../patterns/interactions.md | accessible description/live message |
| Date picker | ../patterns/forms.md | invalid range, keyboard grid |
| Skeleton/empty/error | ../patterns/cards.md | stable dimensions, retry |

Use native elements or the project's tested primitives. Do not invent incomplete ARIA widgets where a select, button, dialog or details element works. State tokens belong in tokens/semantic.json; actual state behavior belongs in the component controller.
