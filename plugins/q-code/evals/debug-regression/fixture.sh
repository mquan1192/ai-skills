#!/usr/bin/env bash
set -euo pipefail
export GIT_AUTHOR_NAME=Dev GIT_AUTHOR_EMAIL=dev@localhost GIT_COMMITTER_NAME=Dev GIT_COMMITTER_EMAIL=dev@localhost
day=1
save() {
  export GIT_AUTHOR_DATE="2026-01-$(printf '%02d' "$day")T09:00:00+0000" GIT_COMMITTER_DATE="2026-01-$(printf '%02d' "$day")T09:00:00+0000"
  git add -A
  git commit -q -m "$1"
  day=$((day + 1))
}
git init -q .
mkdir -p shop tests
touch shop/__init__.py tests/__init__.py
cat > README.md <<'EOF'
# Shop

The total of an order is rounded once, at the end, half up to two decimals.
Run the tests: `python3 -m unittest discover -s tests`
EOF
cat > shop/money.py <<'EOF'
from decimal import ROUND_HALF_UP, Decimal

CENT = Decimal("0.01")


def to_cents(value):
    return value.quantize(CENT, rounding=ROUND_HALF_UP)


def line_total(count, price):
    return count * Decimal(price)


def order_total(lines):
    return to_cents(sum((line_total(c, p) for c, p in lines), Decimal(0)))
EOF
cat > shop/cli.py <<'EOF'
import sys

from shop.money import order_total


def parse(word):
    count, price = word.split("x")
    return int(count), price


def main(words):
    return "total %s" % order_total([parse(w) for w in words])


if __name__ == "__main__":
    print(main(sys.argv[1:]))
EOF
cat > tests/test_money.py <<'EOF'
import unittest

from shop.money import order_total


class MoneyTest(unittest.TestCase):
    def test_total(self):
        self.assertEqual(str(order_total([(2, "1.50"), (1, "0.25")])), "3.25")
EOF
save "Order total"
git tag v1.0
printf '\nPrices are text, never floats.\n' >> README.md
save "Note on prices"
cat > shop/labels.py <<'EOF'
def label(count):
    return "1 item" if count == 1 else "%d items" % count
EOF
save "Add labels"
printf '__pycache__/\n' > .gitignore
save "Ignore caches"
cat > shop/stock.py <<'EOF'
def in_stock(count, on_shelf):
    return count <= on_shelf
EOF
save "Add stock check"
python3 - <<'EOF'
from pathlib import Path
path = Path("shop/money.py")
text = path.read_text(encoding="utf-8")
text = text.replace("    return count * Decimal(price)\n", "    return to_cents(count * Decimal(price))\n")
path.write_text(text, encoding="utf-8")
EOF
save "Show line totals with two decimals"
cat > shop/address.py <<'EOF'
def one_line(parts):
    return ", ".join(p for p in parts if p)
EOF
save "Add address line"
printf '\nLabels are English only.\n' >> README.md
save "Note on labels"
git tag v1.1
