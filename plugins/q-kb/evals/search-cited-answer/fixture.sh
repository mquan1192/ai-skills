#!/usr/bin/env bash
# Workspace of this case: a small project KB. `q`, when it is on PATH, also builds the index.
set -eu
mkdir -p .qkb/engine/templates kb/shop/main/docs
cat > kb.config.json <<'EOF'
{"mode": "solo", "language": "auto", "kb_root": "kb", "version_file": "kb/VERSION", "default_scope": "all",
 "search": {"read_paths": ["kb/"], "never_read": ["projects/", ".qkb/work/"]}, "glossary_files": [],
 "languages": {"kb_content": "en"}}
EOF
cat > .qkb/config.json <<'EOF'
{"project_name": "shop", "knowledge_paths": ["kb"], "source_paths": ["projects"], "project_roots": ["kb", "projects"]}
EOF
echo "2026.12.01-01" > kb/VERSION
cat > kb/shop/README.md <<'EOF'
# shop: knowledge base

| Part | Folder |
|---|---|
| main | `main/` |
EOF
cat > kb/shop/main/INDEX.md <<'EOF'
# shop/main

| File | Content |
|---|---|
| `docs/STOCK-01.md` | Stock count |
| `docs/ORDER-01.md` | Order rules |
EOF
cat > kb/shop/main/docs/STOCK-01.md <<'EOF'
---
type: document
owner: Inventory team
verified: 2026-12-01
---

# STOCK-01: Stock count procedure

## Monthly stock count (kiểm kho)

- The stock count takes place on the last working day of the month (STOCK-01 - 2.1).
- The warehouse manager (trưởng kho) signs the count report (biên bản) within 2 days (STOCK-01 - 2.3).

## Count differences

- A difference above 1% is counted again on the same day (STOCK-01 - 3.1).
EOF
cat > kb/shop/main/docs/ORDER-01.md <<'EOF'
# ORDER-01: Order rules

## Order cancellation

- A customer can cancel an order until it is packed (ORDER-01 - 1.2).
EOF
if command -v q > /dev/null 2>&1; then
  q kb build > /dev/null 2>&1 || true
fi
