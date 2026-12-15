#!/usr/bin/env python3
"""run_tests.py - every test of the kb plugin: skills, hooks, installer, engine.

Usage: python -I -B tests/run_tests.py [--quick]     (--quick leaves out the engine tests, about 2 minutes)
Prints one line per skipped test, "[SKIP] <test>: <reason>", then "OK" or "FAILED (...)". Exit code 0 / 1.
"""
import os
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)


def main(argv):
    loader = unittest.TestLoader()
    suite = unittest.TestSuite()
    for name in ("test_skills", "test_hooks", "test_install", "test_codemap"):
        suite.addTests(loader.loadTestsFromName(name))
    if "--quick" not in argv:
        engine = os.path.join(HERE, "engine")
        suite.addTests(loader.discover(engine, pattern="test_*.py", top_level_dir=engine))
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
