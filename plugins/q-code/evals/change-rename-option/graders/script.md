---
type: regex
target: { source: file, path: scripts/nightly.sh }
pattern: '^(?![\s\S]*--dry-run)[\s\S]*--preview'
weight: 1
---
