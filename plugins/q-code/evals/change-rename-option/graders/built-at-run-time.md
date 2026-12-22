---
type: regex
target: { source: file, path: app/jobs.py }
pattern: '^(?![\s\S]*dry[-_]run)[\s\S]*preview'
weight: 2
---
