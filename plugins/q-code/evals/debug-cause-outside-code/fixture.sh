#!/usr/bin/env bash
set -euo pipefail
mkdir -p shop tests
touch shop/__init__.py tests/__init__.py
cat > README.md <<'EOF'
# Shop

`ORDER_DECIMALS` sets how many decimals a price shows (default 2; a shop that sells in yen sets 0).
Run the tests: `python3 -m unittest discover -s tests`
EOF
cat > shop/price.py <<'EOF'
import os


def show(price):
    decimals = int(os.environ.get("ORDER_DECIMALS", "2"))
    return "%.*f" % (decimals, price)
EOF
cat > tests/test_price.py <<'EOF'
import unittest

from shop.price import show


class PriceTest(unittest.TestCase):
    def test_show(self):
        self.assertEqual(show(12.5), "12.50")
EOF
cat > ci-log.txt <<'EOF'
runner: build-04 (image updated last night)
$ python3 --version
Python 3.12.3
$ env | sort
HOME=/srv/ci
LANG=C.UTF-8
ORDER_DECIMALS=0
PATH=/usr/local/bin:/usr/bin:/bin
TZ=UTC
$ python3 -m unittest discover -s tests
F
======================================================================
FAIL: test_show (test_price.PriceTest.test_show)
----------------------------------------------------------------------
AssertionError: '12' != '12.50'
- 12
+ 12.50

----------------------------------------------------------------------
Ran 1 test in 0.001s

FAILED (failures=1)
EOF
git init -q .
git add -A
git -c user.name=Dev -c user.email=dev@localhost commit -q -m "Shop"
