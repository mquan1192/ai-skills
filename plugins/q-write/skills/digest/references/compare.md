# Compare two versions

1. **Fix the order** old → new from file names, version numbers or dates. If it is not clear, ask, or state the assumption at the top.
2. **Read every version in full.** Align them by section, heading or ID, not by line position.
3. **Classify each difference:**
   - added
   - removed
   - changed requirement or behaviour
   - changed number, date, condition, limit or ID
   - wording or format only (meaning unchanged): list briefly, or give a count
4. **Possible impact** of each meaningful change (who or what is affected) is an inference: mark it.
5. **Quote** the exact old and new text of important changes; keep IDs, numbers and terms exactly.
6. Never invent a change. A section that cannot be matched is listed under "Unclear".

## Output template

```markdown
# Comparison: <old> → <new>

## Summary
<number of meaningful changes; the most important ones>

## Meaningful changes
| # | Section / ID | Type | Old | New | Possible impact |
|---|--------------|------|-----|-----|-----------------|

## Wording / format only
- ...

## Unclear / to confirm
- ...
```

Answer in the chat unless the user wants a file (`SKILL.md` rule 7).
