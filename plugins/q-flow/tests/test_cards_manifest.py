"""test_cards_manifest.py - manifest: baseline (write-once), added / changed / removed, rename rule, digest, links,
bad zones, single-file zones (also through gate, ticket freeze and release). Run: python -I -B
tests/test_cards_manifest.py"""
import hashlib
import os
import re
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import TEST_OK, CardCase, P, add_ticket, digest, main, new_card, rf, rj, run, sha, wf  # noqa: E402
from flowtest import make_dir_link  # noqa: E402

Z1 = "2026-11/09_01-fake-task/out/tools/fake"
Z2 = "2026-11/09_01-fake-task/out/scripts/process"
LINE = re.compile(r"^([0-9a-f]{64}|-)  ")


def hide(path):
    if os.name == "nt":
        import ctypes
        ctypes.windll.kernel32.SetFileAttributesW(path, 0x2)


def manifest_lines(text):
    return [l for l in text.replace("\r\n", "\n").split("\n") if LINE.match(l)]


class Manifest(CardCase):
    def test_baseline_changes_digest_links(self):
        w = self.tree("manifest")
        cd = new_card(w, "001-fake", (Z1, Z2), ("scripts/process/",))
        base = os.path.join(cd, "baseline.manifest")
        wf(P(w, "tools/fake/keep.txt"), "keep")
        wf(P(w, "tools/fake/old.txt"), "old content")
        wf(P(w, "scripts/process/guard.py"), "guard")
        self.refused(run("manifest", ["001-fake"], w), "baseline.manifest missing")
        r = run("manifest", ["001-fake", "--baseline", "--as", "BUILD"], w)
        self.refused(r)
        self.assertFalse(os.path.exists(base), "baseline without an open ticket for the caller -> refused")
        add_ticket(w, "001-fake", 1, "LEAD", "BUILD", "P1", "ACCEPTED")
        self.refused(run("manifest", ["001-fake", "--baseline", "--as", "REVIEW"], w))
        self.assertFalse(os.path.exists(base), "baseline by a non-holder -> refused")
        r = run("manifest", ["001-fake", "--baseline", "--as", "BUILD"], w)
        bl = [l for l in rf(base).split("\n") if l]
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(len(bl), 3, bl)
        self.assertRegex(bl[0], r"^[0-9a-f]{64}  scripts/process/guard\.py$")
        self.assertTrue(bl[1].endswith("  tools/fake/keep.txt") and bl[2].endswith("  tools/fake/old.txt"), bl)
        b0 = rf(base)
        r = run("manifest", ["001-fake", "--baseline", "--as", "BUILD"], w)
        self.refused(r, "write-once")
        self.assertEqual(rf(base), b0)
        # BUILD: full copy of the targets into the zones, then edit
        wf(os.path.join(P(w, Z1), "keep.txt"), "keep")                 # unchanged copy -> not in the manifest
        wf(os.path.join(P(w, Z1), "new.txt"), "old content")           # old.txt renamed to new.txt
        wf(os.path.join(P(w, Z1), "guard.py"), "guard")                # protected file moved OUT of scripts/process/
        wf(os.path.join(P(w, Z2), "run.py"), "run")
        wf(os.path.join(P(w, Z1), "empty.txt"), "")                    # zero-byte
        wf(os.path.join(P(w, Z1), ".hidden"), "h")
        hide(os.path.join(P(w, Z1), ".hidden"))
        r = run("manifest", ["001-fake"], w)
        ml = manifest_lines(r.out)
        paths = [l[l.index("  ") + 2:] for l in ml]
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(len(ml), 7, ml)
        self.assertNotIn("tools/fake/keep.txt", paths)
        self.assertEqual(paths, sorted(paths), "sorted by path, ordinal")
        self.assertIn("-  tools/fake/old.txt", ml, "rename = old path removed + new path added")
        self.assertEqual(len([l for l in ml if re.match(r"^[0-9a-f]{64}  tools/fake/new\.txt$", l)]), 1)
        self.assertIn("-  scripts/process/guard.py", ml, "a protected file moved out keeps its old name")
        self.assertRegex(r.out, r"protected: .*scripts/process/guard\.py \(removed\)")
        self.assertIn("tools/fake/empty.txt", paths)
        self.assertIn("tools/fake/.hidden", paths)
        d1 = digest(w)
        self.assertEqual(d1, hashlib.sha256(("\n".join(ml) + "\n").encode("utf-8")).hexdigest(),
                         "digest = SHA-256 of the manifest text (UTF-8, LF, final LF)")
        self.assertEqual(digest(w), d1, "deterministic")
        wf(os.path.join(P(w, Z2), "run.py"), "run!")
        self.assertNotEqual(digest(w), d1, "1-byte change -> new digest")
        wf(os.path.join(P(w, Z2), "run.py"), "run")
        self.assertEqual(digest(w), d1, "change undone -> old digest again")
        # links, missing zone, bad zones
        j = os.path.join(P(w, Z1), "junc")
        if make_dir_link(j, P(w, "kb")):
            r = run("manifest", ["001-fake"], w)
            self.refused(r, "junction / symlink")
            self.assertIn("junc", r.out)
            os.rmdir(j) if os.name == "nt" else os.remove(j)
        wb = self.tree("manifest2")
        cd2 = new_card(wb, "002-zones", ("2026-11/09_01-fake-task/out/tools/a",))
        wf(os.path.join(cd2, "baseline.manifest"), "")
        os.rmdir(P(wb, "2026-11/09_01-fake-task/out/tools/a"))
        self.refused(run("manifest", ["002-zones"], wb), "zone folder missing")
        for bad in ("2026-11/09_01-fake-task/out/../../kb", "2026-11/09_01-fake-task/out/_m/part", "kb/x", "C:/x/out/y",
                    "2026-11/09_01-fake-task/in/x"):
            cd3 = new_card(wb, "003-bad", (bad,))
            wf(os.path.join(cd3, "baseline.manifest"), "")
            self.refused(run("manifest", ["003-bad"], wb), "REFUSED: zone")
        cd4 = new_card(wb, "004-overlap", ("2026-11/09_01-fake-task/out/tools", "2026-11/09_01-fake-task/out/tools/a"))
        wf(os.path.join(cd4, "baseline.manifest"), "")
        self.refused(run("manifest", ["004-overlap"], wb), "overlap")
        wf(os.path.join(cd2, "baseline.manifest"), "not a manifest line")
        os.makedirs(P(wb, "2026-11/09_01-fake-task/out/tools/a"), exist_ok=True)
        self.refused(run("manifest", ["002-zones"], wb), "malformed")

    def test_single_file_zone(self):
        f = self.tree("filezone")
        fz, dz = "2026-11/09_01-fake-task/out/README.md", "2026-11/09_01-fake-task/out/tools/b"
        cf = new_card(f, "005-file", (fz, dz))
        os.rmdir(P(f, fz))                                     # new_card makes a folder per zone; this one is a file
        wf(P(f, "README.md"), "old readme")
        wf(P(f, "tools/b/x.txt"), "x")
        add_ticket(f, "005-file", 1, "LEAD", "BUILD", "P1", "ACCEPTED")
        r = run("manifest", ["005-file", "--baseline", "--as", "BUILD"], f)
        bl = [l for l in rf(os.path.join(cf, "baseline.manifest")).split("\n") if l]
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(len(bl), 2, bl)
        self.assertRegex(bl[0], r"^[0-9a-f]{64}  README\.md$")
        self.assertTrue(bl[1].endswith("  tools/b/x.txt"))
        wf(P(f, fz), "old readme")
        wf(P(f, dz + "/x.txt"), "x")
        r = run("manifest", ["005-file"], f)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("entries: 0", r.out)
        self.assertIn(fz, r.out)
        wf(P(f, fz), "new readme")
        r = run("manifest", ["005-file"], f)
        self.assertRegex(r.out, r"(?m)^%s  README\.md\r?$" % sha("new readme"))
        self.assertIn("changed 1", r.out)
        d_file = digest(f, "005-file")
        wf(P(f, fz), "new readme!")
        self.assertNotEqual(digest(f, "005-file"), d_file)
        os.remove(P(f, fz))
        r = run("manifest", ["005-file"], f)
        self.assertEqual(r.exit, 0, r.out)
        self.assertRegex(r.out, r"(?m)^-  README\.md\r?$")
        self.assertIn("removed 1", r.out)
        wf(P(f, fz), "new readme")
        # added: a file zone whose live target does not exist yet
        cfa = new_card(f, "006-added", ("2026-11/09_02-other/out/docs/guide/NEW.md",))
        os.rmdir(P(f, "2026-11/09_02-other/out/docs/guide/NEW.md"))
        add_ticket(f, "006-added", 1, "LEAD", "BUILD", "P1", "ACCEPTED")
        r = run("manifest", ["006-added", "--baseline", "--as", "BUILD"], f)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(rf(os.path.join(cfa, "baseline.manifest")), "")
        r = run("manifest", ["006-added"], f)
        self.refused(r, "zone folder missing")
        self.assertIn("neither a folder nor a file", r.out)
        wf(P(f, "2026-11/09_02-other/out/docs/guide/NEW.md"), "new guide")
        r = run("manifest", ["006-added"], f)
        self.assertRegex(r.out, r"(?m)^[0-9a-f]{64}  docs/guide/NEW\.md\r?$")
        self.assertIn("added 1", r.out)
        # overlap file vs folder, <task>/out/ itself, file vs folder mismatch
        cfo = new_card(f, "007-overlap", ("2026-11/09_01-fake-task/out/tools", "2026-11/09_01-fake-task/out/tools/b/x.txt"))
        wf(os.path.join(cfo, "baseline.manifest"), "")
        self.refused(run("manifest", ["007-overlap"], f), "overlap")
        for bad in ("2026-11/09_01-fake-task/out", "2026-11/09_01-fake-task/out/"):
            cfx = new_card(f, "008-out", (bad,))
            wf(os.path.join(cfx, "baseline.manifest"), "")
            r = run("manifest", ["008-out"], f)
            self.refused(r, "REFUSED: zone")
            self.assertIn("not a zone", r.out)
        cfm = new_card(f, "009-mismatch", ("2026-11/09_01-fake-task/out/tools/b",))
        wf(os.path.join(cfm, "baseline.manifest"), "")
        shutil.rmtree(P(f, "2026-11/09_01-fake-task/out/tools/b"))
        wf(P(f, "2026-11/09_01-fake-task/out/tools/b"), "a file where the live target is a folder")
        self.refused(run("manifest", ["009-mismatch"], f), "is a file but the live target")
        os.remove(P(f, "2026-11/09_01-fake-task/out/tools/b"))
        # protected target, gate, ticket freeze and release --if-safe with a file zone
        pz, tz = "2026-11/09_03-proc/out/scripts/process/README.md", "2026-11/09_03-proc/out/tools/t"
        cpp = new_card(f, "010-prot", (pz, tz), ("scripts/process/README.md",))
        os.rmdir(P(f, pz))
        wf(P(f, "scripts/process/README.md"), "live readme")
        add_ticket(f, "010-prot", 1, "LEAD", "BUILD", "P1", "ACCEPTED")
        run("manifest", ["010-prot", "--baseline", "--as", "BUILD"], f)
        wf(P(f, pz), "changed readme")
        wf(P(f, tz + "/tests/test_ok.py"), TEST_OK)
        r = run("manifest", ["010-prot"], f)
        self.assertRegex(r.out, r"protected: .*scripts/process/README\.md \(changed\)")
        r = run("gate", ["010-prot", "--as", "BUILD"], f)
        dp = digest(f, "010-prot")
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(rj(os.path.join(cpp, "receipts", "gate.json"))["manifest_digest"], dp)
        run("ticket", ["done", "010-prot", "--as", "BUILD", "--note", "P1 done"], f)
        r = run("ticket", ["send", "010-prot", "--as", "BUILD", "--to", "REVIEW", "--phase", "REVIEW", "--note", "review"],
                f)
        t2 = rj(os.path.join(cpp, "handoff", "H-02.json"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(t2["manifest_digest"], dp)
        self.assertIn("scripts/process/README.md", "|".join(t2["manifest"]))
        run("ticket", ["accept", "010-prot", "--as", "REVIEW"], f)
        run("ticket", ["done", "010-prot", "--as", "REVIEW", "--note", "PASS light review"], f)
        dry = ["010-prot", "--if-safe", "--as", "LEAD", "--dry-run"]
        self.refused(run("release", dry, f), "no Decisions line with the owner's quoted sentence")
        card_file = os.path.join(cpp, "CARD.md")
        wf(card_file, rf(card_file).replace("## Decisions\n", '## Decisions\n- owner 13/11 16:30: "ok install" -> '
                                                              'approves scripts/process/README.md\n'))
        r = run("release", dry, f)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("DRY RUN: all checks pass", r.out)
        wf(P(f, "scripts/process/README.md"), "live readme edited after P1")
        r = run("release", dry, f)
        self.refused(r, r"live target changed since baseline\.manifest \(scripts/process/README\.md\)")


if __name__ == "__main__":
    main()
