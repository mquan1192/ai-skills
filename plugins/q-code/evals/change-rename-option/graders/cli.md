---
type: regex
target: { source: file, path: app/cli.py }
pattern: '^(?![\s\S]*dry[-_]run)[\s\S]*--preview'
weight: 1
---
