#!/usr/bin/env bash
set -euo pipefail
mkdir -p app config docs scripts tests
touch app/__init__.py tests/__init__.py
cat > README.md <<'EOF'
# Order export

Run the tests: `python3 -m unittest discover -s tests`
EOF
cat > app/cli.py <<'EOF'
import argparse


def build_parser():
    parser = argparse.ArgumentParser(prog="orders")
    parser.add_argument("command", choices=["export"])
    parser.add_argument("--dry-run", action="store_true", help="list the orders, write no file")
    return parser


def main(argv=None):
    args = build_parser().parse_args(argv)
    return "listed" if args.dry_run else "written"


if __name__ == "__main__":
    print(main())
EOF
cat > app/jobs.py <<'EOF'
from app.cli import main

WEEKLY = {"dry_run": True}


def flags(options):
    return ["--" + name.replace("_", "-") for name, on in options.items() if on]


def run_weekly():
    return main(["export"] + flags(WEEKLY))
EOF
cat > config/schedule.json <<'EOF'
{"nightly": {"module": "app.cli", "args": ["export", "--dry-run"]}}
EOF
cat > docs/usage.md <<'EOF'
# Usage

`python3 -m app.cli export --dry-run` lists the orders and writes no file.
EOF
cat > scripts/nightly.sh <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
python3 -m app.cli export --dry-run
EOF
cat > tests/test_cli.py <<'EOF'
import unittest

from app.cli import main


class CliTest(unittest.TestCase):
    def test_export(self):
        self.assertEqual(main(["export"]), "written")


if __name__ == "__main__":
    unittest.main()
EOF
git init -q .
git add -A
git -c user.name=Dev -c user.email=dev@localhost commit -q -m "Order export"
