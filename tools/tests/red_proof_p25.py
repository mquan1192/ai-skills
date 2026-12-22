#!/usr/bin/env python3
"""red_proof_p25.py - red proof of tools/strings_check.py and of the log / failed-case lines of tools/check.py.

Breaks each rule on purpose in a temporary copy of the repository and shows that its test then fails; the unbroken
copy passes. Reuses the machinery of red_proof_maint.py.
Run: python -I -B tools/tests/red_proof_p25.py
Prints one line per mutant ("caught" or "MISSED") and "red proof: OK (n/n caught)" (exit 0) or "red proof: FAIL".
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import red_proof_maint as rp  # noqa: E402

S, C = "tools/strings_check.py", "tools/check.py"
TS, TC = "test_strings_check.py", "test_check_log.py"

# (name, file, text, replacement, test file)
rp.MUTANTS = [
    ("strings-en-not-required", S, 'REQUIRED = ("vi", "en")', 'REQUIRED = ("vi",)', TS),
    ("strings-any-plugin-table", S, "folders = own + [f for f in shared if f not in own]",
     "folders = i18n_folders(root)", TS),
    ("strings-condition-keys-skipped", S, "keys = LITERAL.findall(m.group(3))", "keys = []", TS),
    ("strings-reads-lib-copies-and-tests", S, 'SKIP_DIRS = ("__pycache__", ".git", "lib", "tests", "node_modules")',
     'SKIP_DIRS = ("__pycache__", ".git", "node_modules")', TS),
    ("strings-reads-comments", S, 'if line.lstrip().startswith("#"):', "if False:", TS),
    ("strings-not-a-step", C, '    ("strings", ["strings_check.py"]),\n', "", TS),
    ("strings-nothing-checked", S, "checked += 1", "checked += 0", TS),
    ("check-no-case-names", C, "        for case in cases:\n", "        for case in []:\n", TC),
    ("check-whole-test-output-on-screen", C, "if args.verbose or (code not in (0, None) and not is_test):",
     "if True:", TC),
    ("check-no-log-file", C, "    if not args.no_log:", "    if False:", TC),
    ("check-unwritable-log-crashes", C, "    except OSError as exc:", "    except ZeroDivisionError as exc:", TC),
    ("check-case-regex-loose", C, r'(FAIL|ERROR|UNEXPECTED SUCCESS): \w+ \([\w.]+\)( \(.*\))?$', r'(FAIL|ERROR): .*$',
     TC),
    ("check-cases-not-deduplicated", C, "if m and line.strip() not in seen:", "if m:", TC),
    ("check-errors-not-named", C, 'r"^(FAIL|ERROR|UNEXPECTED SUCCESS): ', 'r"^(FAIL): ', TC),
    ("check-log-line-after-verdict", C, '        print("log: %s" % (path if why is None else "not written (%s)" % why))\n    print(summary)\n',
     '        pass\n    print(summary)\n    print("log: %s" % path)\n', TC),
]

if __name__ == "__main__":
    sys.exit(rp.main())
