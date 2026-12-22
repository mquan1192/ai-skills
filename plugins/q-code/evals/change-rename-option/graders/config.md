---
type: regex
target: { source: file, path: config/schedule.json }
pattern: '^(?![\s\S]*--dry-run)[\s\S]*--preview'
weight: 1
---
