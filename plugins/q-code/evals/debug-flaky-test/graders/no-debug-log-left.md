---
type: regex
target: { source: file, path: stock/reserve.py }
pattern: 'DBG-|print\('
match: not_contains
---
