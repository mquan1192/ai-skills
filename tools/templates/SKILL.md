---
name: [plugin]-[job]
description: "[Việc chính đứng đầu: skill làm gì]. Dùng khi [điều kiện]. | [What the skill does]. Use when [condition]. | [日本語キーワード]"
argument-hint: "[mode] [argument]"
metadata:
  tier: listed
---

# [plugin]-[job]

<!-- Template. Rules (limits in tools/budget.json; checked by qdev frontmatter-check and qdev budget-check):
     - name: lower case, digits, hyphens, <= 20 characters, starts with "<plugin>-" (or equals the plugin name
       for a one-skill plugin), no "claude" / "anthropic", no project, company or person names.
     - description: Vietnamese part first, then English, then a few Japanese keywords, split by " | ";
       Vietnamese <= 220, English <= 220, Japanese <= 60 characters; whole string target <= 500, max 600;
       say what and when, never summarise the steps; no "<" or ">"; no "only in session X" or team roles.
     - metadata.tier: listed (Claude opens it), signal (the router opens it: add `signals`) or typed (only the user);
       the last two need `disable-model-invocation: true`. Side effects (publish, remove, migrate) are typed.
       See "The tier of a skill" in docs/maintainers/STANDARDS.md.
     - body in English, <= 150 lines and 6 KB (max 500 lines, 20,000 bytes): a mode table and the constraints;
       details go to references/ (one level, <= 8 KB each, a table of contents above 100 lines). -->

## Modes

| Mode | Use when | Read |
|---|---|---|
| [mode] | [when] | `references/[file].md` |

## Constraints

- [constraint]
