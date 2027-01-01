# Diagram spec

One JSON object per diagram, UTF-8. `q design diagram --example <type>` prints a working spec of each type; change it rather than starting empty.

## Top level

| Key | Value | Default |
|---|---|---|
| `type` | `flow`, `block`, `sequence`, `state`, `er` | required |
| `title` | the message of the diagram, one line (max 80 characters) | none |
| `direction` | `TB` (top to bottom) or `LR` (left to right); not used by `sequence` | `TB`; `LR` for `block`, `er` |
| `lang` | `vi`, `en`, `ja`: language tag and font order | `en` |
| `order` | `auto` (a `flow` from top to bottom has its longest path in one straight column, short exits beside it, returns on an outer lane; the others: layers ordered for fewer crossings, 40 other orders when a rule L fails) or `input` (keeps the order of `nodes`) | `auto` |
| `role_fill` | `flow` only: `false` = no fill per role | `true` |
| `nodes` | list of nodes (max 9; `flow` 24, `er` 16) | required |
| `edges` | list of edges (max 12; `flow` 36, `er` 24) | `[]` |
| `groups` | `block` only: list of `{"id", "label"}`; with groups, every node names one | `[]` |
| `note` | one line under the diagram: source, scope, `Inference: …` (max 120 characters) | none |

## Nodes

`{"id": "check", "label": "Check the order", "shape": "process", "items": ["customer exists", "items in stock"]}`

- `id`: letters, digits and `_`, starting with a letter, max 32. Words that Mermaid reserves (`end`, `graph`, `state`, `note`, `class`, `style` and similar) are refused: write `done`, not `end`.
- `label`: 2–5 words, max 40 characters and 2 lines. The command refuses a longer label (S06) instead of shrinking the text.
- `items`: up to 6 lines, max 60 characters each, drawn as a bullet list under the label. Use it for the detail that does not fit the label.
- `group`: the group id (`block` only).
- `role`: who does the step (`flow` only, max 40 characters), the last line in the box. With 2 to 6 roles, and no `tone` in the spec, each role has its own quiet fill.
- `tone`: optional colour of the node, one of `blue`, `green`, `purple`, `amber`, `rose`, `teal` (not on `initial` / `final`). Without it the colour follows the shape. Never the only carrier of meaning: the label says it too.

Shapes per type (first = default):

| Type | Shapes |
|---|---|
| `flow` | `process`, `start`, `end`, `decision` (one short question, no items, max 3 outgoing edges), `io` (input / output), `store` (database, file) |
| `block` | `box`, `store`, `external` (outside the system: dashed frame) |
| `state` | `state`, `initial` (black dot), `final` (ringed dot), `choice` (small diamond); `initial`, `final` and `choice` have no text |
| `sequence` | `participant`, `store`, `external`; nodes are the participants, left to right in list order |

### Tables (`er`)

`{"id": "orders", "label": "sales.orders", "fields": [{"name": "id", "type": "bigint", "key": "PK"}, {"name": "status", "type": "varchar(20)", "note": "new, paid, sent"}]}`

- A node is a table: `id`, `label`, `fields`, `tone`; no `items`, no `group`. A name with a dot goes into `label`.
- `fields`: at most 12, only the keys and the columns the diagram is about. `name` (max 40), `type` (30), `key` (`PK`, `FK`, `UK`, or two: `"PK, FK"`), `note` (40).
- An edge needs `card`, `"<from end>:<to end>"`; each end is `1`, `0..1`, `N` (zero or more) or `1..N`: customer to orders is `"card": "1:N"`. `solid` = identifying relation (the key of the parent is part of the key of the child), `dashed` = not identifying. A table may point to itself.

### Tones

Each tone is a light fill, a dark border and a dark text colour, with a contrast of at least 4.5:1 (WCAG AA). The names are neutral. The Q Kit plugins: `blue` `q-kb`, `green` `q-flow`, `purple` `q-write`, `amber` `q-design`, `rose` `q-review`, `teal` `q-code`.

SVG and `.drawio` use the tone colours. In Mermaid (`flow`, `block`, `state`) a node with a tone gets a `classDef tone_<name>` and a `class` line; a `sequence` diagram has no per-participant colour in Mermaid, so the tone appears only in SVG and `.drawio`. The viewer draws the Mermaid colours; they are not checked here.

## Edges

`{"from": "ok", "to": "save", "label": "yes", "style": "solid"}`

- `from`, `to`: node ids. `label`: 1–4 words (max 40 characters). `style`: `solid` or `dashed`.
- An edge back to an earlier step (a loop) is drawn around the side; a state may point to itself.
- `sequence`: edges are messages in time order. `kind`: `call` (default, solid), `reply` (dashed, open arrow) or `note` (a box over `from`, or spanning `from`…`to`; text in `label`, max 120 characters). `from` = `to` is a message to itself.

## What the command checks

Spec rules (S) are checked first; the layout rules (L) only when the spec passes. Any S or L line = exit 1, nothing written.

| Code | Problem | Usual fix |
|---|---|---|
| S01 | Not UTF-8, not valid JSON (line and column given), not an object | Fix the JSON at that place |
| S02 | Unknown key (a close match is suggested) | Use the suggested key |
| S03 | Wrong value type, unknown `type` / `direction` / `lang` / `order` / `tone`, bad `card` or `key` of a table, a key used with the wrong type | Use a listed value |
| S04 | More than 9 nodes or 12 edges (`flow` 24 and 36, `er` 16 and 24) | Overview + detail diagrams, or merge steps into one node with `items` and tell the user |
| S05 | Bad or repeated id, edge to an unknown node, node without a valid group, column listed twice | Use the ids listed in the message |
| S06 | Label, item, edge label, title or note too long; empty label; more than 12 columns | Short label + `items`; 1–4 words on edges |
| S07 | Shape not of this type, text on a dot shape, decision with items or more than 3 exits, loop in a flow, edge into `initial` or out of `final`, `tone` on a dot shape | As the message says |
| L01 | Two nodes overlap, or a node lies inside another group's frame | List each group's nodes together; change the order of `nodes` |
| L02 | An edge runs over a node | Move that node before or after its neighbours in `nodes` (with `"order": "input"`), switch `direction`, or split |
| L03 | An edge label overlaps a node or another label | Shorter edge label, or move the detail into `items` |
| L05 | Two edges run on the same line | Reorder `nodes` or switch `direction` |

Warnings do not stop the command: W01 more than 2 crossings of the drawn lines, W02 drawing larger than 1800 × 2400 px, W03 dashed state edges become solid in Mermaid, W04 a column name that Mermaid does not accept is renamed there and the real name kept as its comment, W05 a line runs behind the label of another edge.

`print: on A4 portrait (170 x 247 mm) the smallest label is 8.6 pt.` is the size in print; under 7 pt the line starts with `CHECK` and says what to change (exit 0, the file is written). An `er` diagram is readable there with about 4 tables (5 or 6 with few columns); a larger one is for the screen: for print, list only the key columns or split it.

## Output notes

- `.svg` and `.drawio` share one layout; the draw.io file keeps the waypoints, so it opens as drawn. draw.io places edge labels itself.
- `.md` holds a comment line and one ```` ```mermaid ```` block; `.mmd` the Mermaid text alone. Mermaid lays out the diagram in the viewer, so the L rules do not cover it. An `er` diagram loses its direction and tones there.
- A sequence `store` gets the Mermaid database shape only with `--mermaid-shapes`; without it `store` and `external` are plain participants, since older versions fail on the whole diagram (11.4.1 does, 11.17.2 draws it).
- Description in words: `<desc>` in the SVG and `accDescr:` in Mermaid list every edge with its label, in the language of `lang`; roles, items and columns are listed in the SVG only. So write labels that make sense when read aloud.
- Text width is estimated, not measured with the font: look at the SVG once (`q design shot`).
- Summary: one head line (`OK` / `FAIL`, type, counts, crossings, size), then at most 20 problem lines and 5 warnings. `--json` gives the same as one object (`ok`, `problems`, `warnings`, `written` or `would_write`, `size_px`, `a4_portrait_pt`).
