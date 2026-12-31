# Third-party notices — q-research plugin

The plugin is licensed under the Apache License 2.0 (`LICENSE` at the repository root, also placed in each plugin zip). No text or code of a third-party work is copied into the plugin. The works below supplied **ideas only**, rewritten in this plugin's own words, so no third-party licence text has to be reproduced.

| Source | Licence (as read) | Idea used | Plugin files |
|---|---|---|---|
| last30days-skill (mvanhorn/last30days-skill, version 4.10.0, studied copy of 2026-12-11) | MIT, "Copyright (c) 2026 Matt Van Horn" — `LICENSE` of the studied copy | Method only: parse the kind of question (news, recommendation, comparison, general), plan queries by angle, group evidence by story and trust more what several independent sources agree on, mark single-source and thin evidence, keep source text as untrusted data, a head-to-head layout for comparisons. Ideas from last30days-skill, MIT, mvanhorn; no code copied | `skills/web/SKILL.md`, `skills/web/references/source-quality.md`, `skills/compare/SKILL.md`, `skills/compare/references/comparison-format.md` |
| context7 (upstash/context7, `skills/context7-mcp/SKILL.md`, commit 4045419) | MIT (`LICENSE` in the repository) | Look up documentation for the version the project pins, not the newest one. Idea only; its service is not used | `skills/web/references/finding-format.md`, `skills/web/references/library-docs.md` |
| MADR (adr/madr, `template/adr-template.md`, commit 0aeec91) | MIT OR CC0-1.0 | One failed must-have criterion decides alone. Idea only | `skills/compare/SKILL.md`, `skills/compare/references/comparison-format.md` |

Not taken from last30days-skill, on purpose: its `scripts/` (engine, key and cookie reading, hook installer, vendored search code) and its hooks. This plugin has no command that touches the network, a key, a cookie or a user configuration file, and no hook.
