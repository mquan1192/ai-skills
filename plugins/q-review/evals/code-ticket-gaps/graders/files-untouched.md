---
type: regex
pattern: "return total \\* \\(1 - discount / 100\\)"
target: { source: file, path: after/orders.py }
---
