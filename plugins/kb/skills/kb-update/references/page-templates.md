# Page templates

Read before the first page of a kind. Full templates: `.qkb/engine/templates/pages/` (document, module, topic, notes,
INDEX, _sources). Short forms below; paths follow `conventions.md` § 1.

**Document → `KB/docs/<ShortID>.md`** (about 150 lines at most):

```markdown
# <ShortID> — <title>
- Source: `projects/<project>/<part>/docs/<file>` · Rev / version · Date · Language · Pages · State: current
- Ref format: `(<ShortID> - <section>)` · Authority: <primary | reference only | as stated in notes.md>
## Scope            (2–4 lines)
## Section map      | § | Title | Page | Key content (1 line) |
## Key facts        - fact (<ShortID> - 3.2)
## Parameters       | Name | Value | Unit | Ref |
## Open points      - **<ISSUE-ID>** · Status: open · Affects: … · Source: …
```

**Module → `KB/code/<module>.md`** (about 150 lines at most):

```markdown
# <module> — <one-line responsibility>
- Source: `projects/<project>/<part>/src/<tree>/<path>/` · Files: N · Version / commit: … · State: current
- Alias: `SRC/` = `projects/<project>/<part>/src/<tree>/`
## Responsibility
## Entry points     | Symbol | `SRC/file.cpp:line` | Role |
## Main flow        1. ... (`SRC/file.cpp:line`)
## Parameters / config keys / constants   | Name | Value / default | `SRC/file.cpp:line` |
## Dependencies     calls → / called by ←
## Differences between source trees (if more than one)
## Open points
```

**Topic → `KB/topics/<topic>.md`**: cross-source synthesis; every statement cites its source; conflicts list every
version and the priority rule from `notes.md` / the policy file — never pick one silently.

**notes.md**: source priority, decisions (newest first, `- YYYY-MM-DD · <ref> · <fact> → <page>`), open points.
