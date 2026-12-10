#!/usr/bin/env python3
"""eol_check.py - every text file of the repository ends its lines with LF only (no CR byte).

Usage: python tools/eol_check.py [--root <repo>] [-q]

.gitattributes says "* text=auto eol=lf": git stores text files with LF. A file saved with CRLF on Windows has a
different SHA-256 in MANIFEST.json than the copy git checks out elsewhere, and a hook script with CRLF can fail in
bash. Read: every file under the repository root except __pycache__, .git and the binary kinds that .gitattributes
names (*.png, *.jpg, *.zip); a file holding a NUL byte also counts as binary and is skipped.
An error names the file and the number of lines with a CR; fix: save the file with LF line endings (in an editor:
"LF"), then run python -I -B tools/build_manifest.py --write when the file is inside plugins/. At most 30 file lines
are printed; the count of the rest follows.
Exit code: 0 = no CR in any text file, 1 = at least one file with a CR.
"""
import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402

BINARY = (".png", ".jpg", ".zip")
SHOWN = 30


def cr_files(root):
    """[(relative path, lines with a CR)] of the text files that hold a CR byte, sorted by path; and the count read."""
    found, read = [], 0
    for rel in repo_lib.walk_files(root):
        if rel.lower().endswith(BINARY):
            continue
        with open(os.path.join(root, rel), "rb") as handle:
            data = handle.read()
        if b"\0" in data:
            continue
        read += 1
        if b"\r" in data:
            found.append((rel, sum(1 for line in data.split(b"\n") if b"\r" in line)))
    return found, read


def run(root, quiet=False):
    rep = repo_lib.Report("eol")
    found, read = cr_files(root)
    for rel, lines in found[:SHOWN]:
        rep.error("%s: %d line(s) with a CR; save the file with LF line endings (.gitattributes eol=lf)%s"
                  % (rel, lines, ", then build_manifest.py --write" if rel.startswith("plugins/") else ""))
    if len(found) > SHOWN:
        rep.error("%d more file(s) with a CR not listed; fix the ones above and run again" % (len(found) - SHOWN))
    return rep.finish(quiet, "%d text file(s) read, %d with a CR" % (read, len(found)))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=None)
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.quiet)


if __name__ == "__main__":
    sys.exit(main())
