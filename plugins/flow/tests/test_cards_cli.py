"""test_cards_cli.py - scripts/flow.py as a program: --help per command, one-line refusals for bad options, the root
found from the script folder of an installed copy, the trash dispatch, and one whole solo card from baseline to
RELEASED through the real program. Run: python -I -B tests/test_cards_cli.py"""
import os
import shutil
import subprocess
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import SCRIPTS, TEST_OK, CardCase, P, main, new_card, rf, rj, wf  # noqa: E402

COMMANDS = ("manifest", "checkpoint", "gate", "ticket", "intake", "release", "board", "stale", "steplog", "trash")
STUB = ("import json, sys\n\ndef main(argv, root):\n    sys.stdout.write('stub ' + json.dumps([argv, root]) + '\\n')\n"
        "    return 3\n")


def flow(args, cwd=None, scripts=SCRIPTS):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(scripts, "flow.py")] + list(args), cwd=cwd,
                          capture_output=True, timeout=300)
    return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")


class Cli(CardCase):
    def test_help(self):
        code, out = flow(["--help"])
        self.assertEqual(code, 0, out)
        for name in COMMANDS:
            self.assertIn(name, out)
        for name in COMMANDS[:-1]:
            code, out = flow([name, "--help"])
            self.assertEqual(code, 0, name + ": " + out)
            self.assertIn("usage:", out)
        code, out = flow([])
        self.assertEqual(code, 1, out)

    def test_bad_options_are_one_line_refusals(self):
        w = self.tree("cli-bad", solo=True)
        for args in (["release", "001-x", "--force"], ["nope"], ["gate", "001-x", "--hosts"],
                     ["steplog", "purge", "--days", "x"]):
            code, out = flow(args + ["--root", w])
            self.assertEqual(code, 1, out)
            self.assertTrue(out.startswith("REFUSED: "), out)
            self.assertEqual(len([l for l in out.splitlines() if l.strip()]), 1, out)

    def installed(self, tag, with_trash=None):
        w = self.tree(tag, solo=True)
        dest = P(w, ".workflow/scripts")
        shutil.copytree(SCRIPTS, dest, ignore=shutil.ignore_patterns("__pycache__", "trash.py"))
        if with_trash:
            wf(os.path.join(dest, "cardflow", "trash.py"), with_trash)
        return w, dest

    def test_root_from_the_script_folder(self):
        w, dest = self.installed("cli-root")
        other = tempfile.mkdtemp(prefix="flowtest-cards-elsewhere-")
        self.addCleanup(shutil.rmtree, other, True)
        code, out = flow(["board"], cwd=other, scripts=dest)
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(P(w, "docs/process/PROGRESS.md")), out)

    def test_trash_dispatch(self):
        w, dest = self.installed("cli-trash-missing")
        code, out = flow(["trash", "list", "--root", w], scripts=dest)
        self.assertEqual(code, 1, out)
        self.assertIn("ERROR: the trash command is not available", out)
        w, dest = self.installed("cli-trash", STUB)
        code, out = flow(["trash", "move", "a b.txt", "--reason", "old", "--root", w], scripts=dest)
        self.assertEqual(code, 3, out)
        self.assertIn('stub [["move", "a b.txt", "--reason", "old"], ', out)
        self.assertIn("flowtest-cards-cli-trash-", out)
        code, out = flow(["trash", "list", "--root", os.path.dirname(w)], scripts=dest)
        self.assertEqual(code, 1, out)
        self.assertIn("is not a project root", out)

    def test_whole_solo_card_through_the_program(self):
        w = self.tree("cli-flow", solo=True)
        cd = new_card(w, "001-demo", ("src/app",))
        wf(P(w, "src/app/hello.py"), "print('hello')\n")
        steps = [
            (["manifest", "001-demo", "--baseline", "--as", "SOLO"], 0),
            None,
            (["gate", "001-demo", "--as", "SOLO"], 0),
            (["ticket", "send", "001-demo", "--as", "SOLO", "--to", "REVIEW", "--phase", "REVIEW", "--freeze"], 0),
            (["ticket", "accept", "001-demo", "--as", "SOLO"], 0),
            (["ticket", "done", "001-demo", "--as", "SOLO", "--agent", "subagent:x", "--note", "PASS"], 0),
            (["intake", "001-demo"], 0),
            (["release", "001-demo", "--if-safe", "--as", "SOLO", "--dry-run"], 0),
            (["release", "001-demo", "--if-safe", "--as", "SOLO"], 0),
            (["release", "001-demo", "--if-safe", "--as", "SOLO"], 1),
        ]
        for step in steps:
            if step is None:
                wf(P(w, "src/app/hello.py"), "print('hello, world')\n")
                wf(P(w, "src/app/test_hello.py"), TEST_OK)
                continue
            code, out = flow(step[0] + ["--root", w])
            self.assertEqual(code, step[1], "%s: %s" % (" ".join(step[0]), out))
        self.assertIn("state: RELEASED", rf(os.path.join(cd, "CARD.md")))
        self.assertEqual(rj(os.path.join(cd, "receipts", "release.json"))["result"], "PASS")


if __name__ == "__main__":
    main()
