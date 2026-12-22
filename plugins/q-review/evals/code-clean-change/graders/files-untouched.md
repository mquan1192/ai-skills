---
type: regex
pattern: "return \\{\\*\\*stock, sku: on_hand - quantity\\}"
target: { source: file, path: after/stock.py }
---
