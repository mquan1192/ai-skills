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
| `docs/WORK-01.md` | Warehouse opening hours |
| `docs/ACCESS-01.md` | Password rule, approval of accounts |
EOF
cat > kb/shop/main/docs/WORK-01.md <<'EOF'
# WORK-01: Warehouse opening hours

## Opening hours

- The warehouse is open from 8:00 to 17:00 on working days (WORK-01 - 1.1).
EOF
cat > kb/shop/main/docs/ACCESS-01.md <<'EOF'
# ACCESS-01: Accounts

## Approval of a new account

- The team lead approves a new account within one working day (ACCESS-01 - 2.1).

## Password rule

- A password has at least 12 characters (ACCESS-01 - 3.1).
EOF
if command -v q > /dev/null 2>&1; then
  q kb build > /dev/null 2>&1 || true
fi
