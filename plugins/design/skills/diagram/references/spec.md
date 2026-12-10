# Diagram spec

One JSON object per diagram, UTF-8. `python "<skill dir>/scripts/diagram.py" --example <type>` prints a working spec of each type; change it rather than starting empty.

## Top level

| Key | Value | Default |
|---|---|---|
| `type` | `flow`, `block`, `sequence`, `state` | required |
| `title` | the message of the diagram, one line (max 80 characters) | none |
| `direction` | `TB` (top to bottom) or `LR` (left to right); not used by `sequence` | `TB`; `LR` for `block` |
| `lang` | `vi`, `en`, `ja`: language tag and font order | `en` |
| `order` | `auto` (the script orders each layer for fewer crossings) or `input` (keeps the order of `nodes`) | `auto` |
| `nodes` | list of nodes (max 9) | required |
| `edges` | list of edges (max 12) | `[]` |
| `groups` | `block` only: list of `{"id", "label"}`; with groups, every node names one | `[]` |
| `note` | one line under the diagram: source, scope, `Inference: …` (max 120 characters) | none |

## Nodes

`{"id": "check", "label": "Check the order", "shape": "process", "items": ["customer exists", "items in stock"]}`

- `id`: letters, digits and `_`, starting with a letter, max 32. Words that Mermaid reserves (`end`, `graph`, `state`, `note`, `class`, `style` and similar) are refused: write `done`, not `end`.
- `label`: 2–5 words, max 40 characters and 2 lines. The script refuses a longer label (S06) instead of shrinking the text.
- `items`: up to 6 lines, max 60 characters each, drawn as a bullet list under the label. Use it for the detail that does not fit the label.
- `group`: the group id (`block` only).
- `tone`: optional colour of the node, one of `blue`, `green`, `purple`, `amber`, `rose`, `teal` (not on `initial` / `final`). Without it the colour follows the shape, as before. Use it to tell parts apart, never as the only carrier of meaning: the label says it too.

Shapes per type (first = default):

| Type | Shapes |
|---|---|
| `flow` | `process`, `start`, `end`, `decision` (one short question, no items, max 3 outgoing edges), `io` (input / output), `store` (database, file) |
| `block` | `box`, `store`, `external` (outside the system: dashed frame) |
| `state` | `state`, `initial` (black dot), `final` (ringed dot), `choice` (small diamond); `initial`, `final` and `choice` have no text |
| `sequence` | `participant`, `store`, `external`; nodes are the participants, left to right in list order |

### Tones

Each tone is a light fill, a dark border and a dark text colour; the text / fill contrast of every tone is at least 4.5:1 (WCAG AA, checked by the script's tests). The names are neutral so any tool can map its own groups onto them. The ai-skills plugin colours:

| Tone | Plugin |
|---|---|
| `blue` | `kb` |
| `green` | `flow` |
| `purple` | `writing-style` |
| `amber` | `design` |
| `rose` | `review` |
| `teal` | `code` |

SVG and `.drawio` use the tone colours. In Mermaid (`flow`, `block`, `state`) a node with a tone gets a `classDef tone_<name>` and a `class` line; a `sequence` diagram has no per-participant colour in Mermaid, so the tone appears only in SVG and `.drawio`. The viewer draws the Mermaid colours; they are not checked here.

## Edges

`{"from": "ok", "to": "save", "label": "yes", "style": "solid"}`

- `from`, `to`: node ids. `label`: 1–4 words (max 40 characters). `style`: `solid` or `dashed`.
- An edge back to an earlier step (a loop) is drawn around the side; a state may point to itself.
- `sequence`: edges are messages in time order. `kind`: `call` (default, solid), `reply` (dashed, open arrow) or `note` (a box over `from`, or spanning `from`…`to`; text in `label`, max 120 characters). `from` = `to` is a message to itself.

## What the script checks

Spec rules (S) are checked first; the layout rules (L) only when the spec passes. Any S or L line = exit 1, nothing written.

| Code | Problem | Usual fix |
|---|---|---|
| S01 | Not UTF-8, not valid JSON (line and column given), not an object | Fix the JSON at that place |
| S02 | Unknown key (a close match is suggested) | Use the suggested key |
| S03 | Wrong value type, unknown `type` / `direction` / `lang` / `order` / `tone`, a key used with the wrong type | Use a listed value |
| S04 | More than 9 nodes or 12 edges | Overview + detail diagrams, or merge steps into one node with `items` |
| S05 | Bad or repeated id, edge to an unknown node, node without a valid group | Use the ids listed in the message |
| S06 | Label, item, edge label, title or note too long; empty label | Short label + `items`; 1–4 words on edges |
| S07 | Shape not of this type, text on a dot shape, decision with items or more than 3 exits, loop in a flow, edge into `initial` or out of `final`, `tone` on a dot shape | As the message says |
| L01 | Two nodes overlap, or a node lies inside another group's frame | List each group's nodes together; change the order of `nodes` |
| L02 | An edge runs over a node | Move that node before or after its neighbours in `nodes` (with `"order": "input"`), switch `direction`, or split |
| L03 | An edge label overlaps a node or another label | Shorter edge label, or move the detail into `items` |
| L05 | Two edges run on the same line | Reorder `nodes` or switch `direction` |

Warnings do not stop the script: W01 more than 2 crossings, W02 drawing larger than 1800 × 2400 px, W03 dashed state edges become solid in Mermaid.

## Output notes

- `.svg` and `.drawio` share one layout; the draw.io file keeps the waypoints, so it opens as drawn. draw.io places edge labels itself.
- `.md` holds a comment line and one ```` ```mermaid ```` block; `.mmd` the Mermaid text alone. Mermaid lays out the diagram in the viewer, so the L rules do not cover it.
- Text width is estimated from character classes (Latin, narrow, wide, CJK), not measured with the font. Open the SVG once.
- Summary: one head line (`OK` / `FAIL`, type, counts, crossings, size), then at most 20 problem lines and 5 warnings. `--json` gives the same as one object (`ok`, `problems`, `warnings`, `written` or `would_write`, `size_px`).
