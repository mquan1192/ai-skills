# Page templates

Read before the first page of a kind. Full templates: `.qkb/engine/templates/pages/` (document, module, topic, decision,
notes, INDEX, _sources). Short forms below; paths follow `conventions.md` § 1.

**Front matter** (first lines of every new document, module, topic and decision page; an old page gets it when you
change it, not before):

| Key | Value |
|---|---|
| `type` | `document`, `module`, `topic` or `decision` |
| `owner` | The person or team that answers for the page. Nobody named → ask; never guess |
| `verified` | `YYYY-MM-DD`: the last day the page was compared with its sources (not for `decision`) |
| `review_by` | Optional, `YYYY-MM-DD`: the day the page must be looked at again. `q kb verify` warns `review_overdue` after it. No such day → delete the line |

`q kb verify` warns `frontmatter` when a key that `page_frontmatter` of `.qkb/config.json` lists for the type is missing.
A project set up with 3.x has no such list: offer it, do not add it by yourself.

**Every section** with two lines or more gets a hidden `<!-- kb-ask: … -->` line under its heading (`conventions.md` § 5).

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
## Dependencies     calls → / called by ← (from `q kb brief <folder>/`)
## Differences between source trees (if more than one)
## Open points
```

**Topic → `KB/topics/<topic>.md`**: cross-source synthesis; every statement cites its source; conflicts list every
version and the priority rule from `notes.md` / the policy file; never pick one silently.

**Decision → `KB/decisions/<NNNN>-<short-name>.md`** (next free number): front matter also has `status` (`proposed`,
`accepted`, `replaced`, `dropped`), `date` and, when it replaces an older decision, `supersedes: 0001-jwt.md`: the file
name as seen from the new page's folder. A path from the project root, a name in backticks or a link is ignored without
a warning. No older decision → delete the line. Cite the code the decision binds as `path:start-end`. Sections: Context, Options considered, Decision and why, Consequences,
How to confirm. Set the older page to `status: replaced`; never delete it. After `q kb update`,
`q kb related <new page> --direction out --depth 1` must show the `SUPERSEDES` edge; no edge → correct the name.

**notes.md**: source priority, decisions (newest first, `- YYYY-MM-DD · <ref> · <fact> → <page>`), open points.
