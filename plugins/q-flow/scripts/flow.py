#!/usr/bin/env python3
"""flow.py - the card flow commands of the flow plugin (installed as .workflow/scripts/flow.py).

Usage: python .workflow/scripts/flow.py <command> [args]
Commands: manifest, checkpoint, gate, ticket, intake, release, board, stale, preload, steplog, trash, daily,
scope-check, outscan, task, ci-check, repo-check (<command> --help).
Standard library only; Python 3.8 or newer. Exit code 0 = done, 1 = refused or failed (task: 4 = a STOP is pending).
"""
import os
import sys

if sys.version_info < (3, 8):
    sys.stdout.write("REFUSED: flow.py needs Python 3.8 or newer; this is Python %d.%d.\n" % sys.version_info[:2])
    sys.exit(1)

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

from cardflow import cli  # noqa: E402

if __name__ == "__main__":
    sys.exit(cli.main(sys.argv[1:], HERE))
