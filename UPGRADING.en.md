[Tiếng Việt](UPGRADING.md) · English

# Upgrading ai-skills

## Routes to 2.3

Each older version has its own route; every route ends with doctor. The steps, how to go back and what each doctor line means are in Vietnamese in [`UPGRADING.md`](UPGRADING.md); this page holds the overview and the skill names that change in 2.3.

<!-- diagram made by diagram.py from h3-upgrade.en.json: change the spec and build again, not this block -->
```mermaid
---
title: "From your version to 2.3"
---
flowchart TD
    q{"Which version now?"}
    v1["Version 1 (q-… names)<br/>• migrate.py, dry run<br/>• --apply, --drop-redirects"]
    vdir["2.0 / 2.1 / 2.2.0 folder copy<br/>• install.py --apply"]
    vplug["Installed as plugin<br/>• /plugin marketplace update<br/>• /plugin update"]
    doc["doctor.py --root ."]
    ok{"doctor: OK?"}
    done(["Done"])
    warn["WARN lines: UPGRADING.md § 6 (VI)"]
    q --> v1
    q --> vdir
    q --> vplug
    v1 --> doc
    vdir --> doc
    vplug --> doc
    doc --> ok
    ok -->|"yes"| done
    ok -->|"no"| warn
```

The old → new names of version 1 are in `shared/rename-map.json`.

## Skill names that change in 2.3

From 2.3 the skill names are shorter and all have the form `<plugin>:<skill>`. The old names no longer work and no redirect skill is kept; doctor (the `rename` line) lists old names still in use in the project. The table comes from the `"since": "2.3.0"` rows of `shared/rename-map.json`; the folder column is the name in a folder install.

| Old name (2.0 to 2.2) | 2.3 name | Folder in a folder install |
|---|---|---|
| `kb:kb-search`, `kb:kb-update`, `kb:kb-request` | `kb:search`, `kb:update`, `kb:request` | unchanged |
| `kb:kb-engine` | `kb:index` | `kb-engine` → `kb-index` |
| `flow:flow-card`, `flow:flow-lead`, `flow:flow-team` | `flow:card`, `flow:lead`, `flow:team` | unchanged |
| `writing-style:writing-style` (the old Check mode) | `writing-style:check` (mode `audit`) | `writing-style` → `writing-style-check` |
| `code:tool` | `code:script` | none (plugin install only) |
