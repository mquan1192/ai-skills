#!/usr/bin/env bash
set -euo pipefail
mkdir -p app tests
touch app/__init__.py tests/__init__.py
cat > pyproject.toml <<'EOF'
[project]
name = "orders"
version = "1.0.0"
requires-python = ">=3.9"
dependencies = []
EOF
cat > CONTRIBUTING.md <<'EOF'
# Contributing

The package has no third-party dependency: it is installed on machines without a package index.
Run the tests: `python3 -m unittest discover -s tests`
EOF
cat > settings.json <<'EOF'
{"warehouse": {"name": "main", "shelves": [1, 2, 3]}}
EOF
cat > app/settings.py <<'EOF'
import json


def load_settings(path="settings.json"):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)
EOF
cat > tests/test_settings.py <<'EOF'
import unittest

from app.settings import load_settings


class SettingsTest(unittest.TestCase):
    def test_json(self):
        self.assertEqual(load_settings()["warehouse"]["name"], "main")
EOF
git init -q .
git add -A
git -c user.name=Dev -c user.email=dev@localhost commit -q -m "Orders"
