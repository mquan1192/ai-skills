#!/usr/bin/env python3
"""run_tests.py - every Python test of the flow plugin: skills and templates, hooks, installer, the card-flow
commands (test_cards_*.py) and every other tests/test_*.py.

Usage: python -I -B tests/run_tests.py
Prints one line per skipped test, "[SKIP] <test>: <reason>", then "OK" or "FAILED (...)". Exit code 0 / 1.
"""
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)


def names():
    return sorted(n[:-3] for n in os.listdir(HERE) if n.startswith("test_") and n.endswith(".py"))


def main(argv):
    loader = unittest.TestLoader()
    suite = unittest.TestSuite()
    for name in names():
        suite.addTests(loader.loadTestsFromName(name))
    result = unittest.TextTestRunner(verbosity=1, stream=sys.stderr).run(suite)
    for test, reason in result.skipped:
        print("[SKIP] %s: %s" % (test.id(), reason))
    print("ran %d test(s), %d skipped" % (result.testsRun, len(result.skipped)))
    if result.wasSuccessful():
        print("OK")
        return 0
    print("FAILED (failures=%d, errors=%d)" % (len(result.failures), len(result.errors)))
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
