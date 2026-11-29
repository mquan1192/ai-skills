# Search, tabs, dropdowns, tooltips, toasts

## Topbar and search
Keep title/context separate from global actions. Use a labeled input, clear action, result count and keyboard-accessible result links. Show a useful empty state. A command palette is a modal/combobox pattern; do not assign combobox semantics without implementing active option, Escape, Enter and arrow-key behavior. Keyboard shortcuts must not intercept editable fields or conflict with platform shortcuts.

## Tabs and filters
Tabs switch panels in one context; links navigate routes. For tabs use a tested primitive with tablist/tab/tabpanel, aria-selected, roving tabindex and arrow-key navigation. Filters change data and can use native select/checkbox or aria-pressed buttons. Do not label every segmented filter as a tab. Preserve selection when theme changes. Proposed feedback is 180ms background/color; no sliding indicator is required.

## Dropdown
Prefer native select for a value. Action menus need button aria-expanded/aria-controls, a real focus strategy, Escape and return focus; distinguish menu actions from form options. Limit height and flip within viewport. If a project primitive exists, use it. Entrance 120–180ms opacity/translate; final content immediately under reduced motion.

## Tooltip
Use for supplemental explanation; visible on hover and focus with aria-describedby, dismissed by Escape. Never rely on tooltip for the only control label. Interactive content needs a popover/dialog pattern instead. Delay is PROPOSED and task-dependent; source delay is UNKNOWN unless measured.

## Toast
Ordinary local feedback uses role=status with polite announcement and no focus theft. Errors needing action remain visible in the relevant form. A timed Undo needs enough time or a persistent alternative. Pause dismissal on hover/focus if applicable; reduced motion removes slide. Do not announce every background metric update.

## Evidence
Research captures presence, styles and route states with confidence labels. Reference snapshots are in the Research pack; source hover/focus/pressed, dropdown dismissal and modal keyboard behavior are UNKNOWN where no active interaction receipt exists. Canonical lifecycle above is PROPOSED and must be tested in the consuming project. The local example supplies live table filters, dialog, theme and navigation interactions.

Effects: E-TAB-1 tab indicator, E-POP-1 popover, E-TIP-1 tooltip, E-TST-1 toast — see [effects catalog](../references/effects-catalog.md). Optional.
