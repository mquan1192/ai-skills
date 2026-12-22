#!/usr/bin/env bash
# Workspace of this case: a small project KB. `q`, when it is on PATH, also builds the index.
set -eu
mkdir -p .qkb/engine/templates kb/shop/main/decisions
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
| `decisions/` | Decisions, one page each |
EOF
cat > kb/shop/main/decisions/0001-jwt.md <<'EOF'
---
type: decision
status: accepted
date: 2026-01-10
owner: Web team
---

# 0001: Login with JWT (ログイン方式)

## Decision and why

JWT, because the mobile app and the web page can use the same token.
EOF
cat > kb/shop/main/decisions/0002-session.md <<'EOF'
---
type: decision
status: accepted
date: 2026-11-30
owner: Web team
supersedes: 0001-jwt.md
---

# 0002: Login with a server session (ログイン方式)

## Decision and why

A server session, because a login can be ended at once when a device is lost.
EOF
if command -v q > /dev/null 2>&1; then
  q kb build > /dev/null 2>&1 || true
fi
