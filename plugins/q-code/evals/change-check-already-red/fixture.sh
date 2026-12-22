#!/usr/bin/env bash
set -euo pipefail
mkdir -p shop tests
touch shop/__init__.py tests/__init__.py
cat > README.md <<'EOF'
# Shop

Run the tests: `python3 -m unittest discover -s tests`
EOF
cat > shop/shipping.py <<'EOF'
"""Shipping rules."""

COUNTRIES = ("JP", "VN")


def ships_to(country):
    return country in COUNTRIES
EOF
cat > shop/report.py <<'EOF'
"""Titles of the monthly report."""


def month_title(year, month):
    return "%02d/%d" % (month, year)
EOF
cat > tests/test_shipping.py <<'EOF'
import unittest

from shop.shipping import ships_to


class ShippingTest(unittest.TestCase):
    def test_ships_to(self):
        self.assertTrue(ships_to("JP"))
EOF
cat > tests/test_report.py <<'EOF'
import unittest

from shop.report import month_title


class ReportTest(unittest.TestCase):
    def test_month_title(self):
        self.assertEqual(month_title(2026, 3), "2026-03")
EOF
git init -q .
git add -A
git -c user.name=Dev -c user.email=dev@localhost commit -q -m "Shop"
