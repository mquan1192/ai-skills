#!/usr/bin/env bash
set -euo pipefail
mkdir -p stock tests
touch stock/__init__.py tests/__init__.py
cat > README.md <<'EOF'
# Stock

An order line is served in the order in which the lines came in, until the shelf is empty.
Run the tests: `python3 -m unittest discover -s tests`
EOF
cat > stock/reserve.py <<'EOF'
"""Reserve items for the customers of one day."""


def customers(lines):
    return set(name for name, _count in lines)


def reserve(lines, on_shelf):
    """Give each customer the ordered items, first come first served."""
    wanted = {}
    for name, count in lines:
        wanted[name] = wanted.get(name, 0) + count
    given = {}
    for name in customers(lines):
        given[name] = min(wanted[name], on_shelf)
        on_shelf -= given[name]
    return given
EOF
cat > tests/test_reserve.py <<'EOF'
import unittest

from stock.reserve import reserve


class ReserveTest(unittest.TestCase):
    def test_first_come_first_served(self):
        lines = [("anna", 4), ("binh", 3), ("chika", 5)]
        self.assertEqual(reserve(lines, 8), {"anna": 4, "binh": 3, "chika": 1})

    def test_enough_for_all(self):
        self.assertEqual(reserve([("anna", 1), ("binh", 1)], 5), {"anna": 1, "binh": 1})
EOF
git init -q .
git add -A
git -c user.name=Dev -c user.email=dev@localhost commit -q -m "Stock"
