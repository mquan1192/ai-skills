"""Tier map of the quality gates: the documents and report_check.py must say the same (standard library only).

Run from the repository root:  python -I -B plugins/q-design/tests/test_gate_tiers.py
  report  skills/print/references/quality-gates.md (table Rule | Tier) against skills/print/scripts/report_check.py:
          the same rules; the tier-2 rules of the table are exactly WAIVABLE; a rule that only gives CHECK lines is
          tier 3; a rule that gives a FAIL which cannot be waived has tier 1
          rules that only the q command has (NEW_IN_Q) must stand in the table with exactly the tier named here
  web     skills/web/references/quality-gates.md: every gate (W / E / L numbers) has one tier T1 / T2 / T3, an ID is
          never used twice, the tier text and the "Waived:" line of the report format are there
Each check is shown to fail on a deliberately wrong text (the red tests).
"""
import os
import re
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
REPORT_DOC = os.path.join(PLUGIN, "skills", "print", "references", "quality-gates.md")
REPORT_SCRIPT = os.path.join(PLUGIN, "skills", "print", "scripts", "report_check.py")
# rules of `q design report-check` that the Python script never had: {rule: tiers in the table}
NEW_IN_Q = {"H18": [1], "P09": [3], "P10": [3]}
WEB_DOC = os.path.join(PLUGIN, "skills", "web", "references", "quality-gates.md")


def read(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def report_doc_tiers(text):
    """{rule: [tier, ...]} from the table rows `| H15 | 2 | meaning | fix |` (a tier cell may read `1 / 3`)."""
    out = {}
    for rule, cell in re.findall(r"^\| ([HP]\d{2}) \| ([123](?: / [123])*) \|", text, re.M):
        out[rule] = [int(t) for t in cell.split(" / ")]
    return out


def script_rules(source):
    """(rules with a FAIL line, rules with a CHECK line, every rule name written in quotes, WAIVABLE)."""
    fail = set(re.findall(r'add\("FAIL", "([HP]\d{2})"', source))
    check = set(re.findall(r'add\("CHECK", "([HP]\d{2})"', source))
    named = set(re.findall(r"[\"']([HP]\d{2})[\"']", source))
    match = re.search(r"^WAIVABLE = \(([^)]*)\)", source, re.M)
    waivable = set(re.findall(r"[HP]\d{2}", match.group(1))) if match else set()
    return fail, check, named, waivable


def report_problems(doc, source):
    tiers = report_doc_tiers(doc)
    fail, check, named, waivable = script_rules(source)
    out = []
    for rule in sorted(named - set(tiers)):
        out.append("%s is in report_check.py and not in the table" % rule)
    for rule in sorted(set(tiers) - named):
        out.append("%s is in the table and not in report_check.py" % rule)
    for rule in sorted(r for r, t in tiers.items() if 2 in t and r not in waivable):
        out.append("%s is tier 2 in the table and not in WAIVABLE" % rule)
    for rule in sorted(waivable - {r for r, t in tiers.items() if 2 in t}):
        out.append("%s is in WAIVABLE and not tier 2 in the table" % rule)
    for rule, t in sorted(tiers.items()):
        if rule in check and rule not in fail and t != [3]:
            out.append("%s only gives CHECK lines and must be tier 3, the table says %s" % (rule, t))
        if rule in fail and rule not in waivable and 1 not in t:
            out.append("%s gives a FAIL that cannot be waived and must have tier 1, the table says %s" % (rule, t))
    return out


def web_gates(text):
    """[(ID, tier)] of every `W1 Functional (T1)`, `E2 (T1)`, `L3 (T2)` gate, `(T1; …)` also read."""
    return [(i, int(t)) for i, t in re.findall(r"\b([WEL]\d+)(?: [A-Za-z][A-Za-z ]*)? \(T([123])[;)]", text)]


def web_problems(text):
    gates = web_gates(text)
    out = []
    ids = [i for i, _ in gates]
    for gate in sorted({i for i in ids if ids.count(i) > 1}):
        out.append("%s is used twice" % gate)
    for prefix in "WEL":
        if not [i for i in ids if i.startswith(prefix)]:
            out.append("no %s gate has a tier" % prefix)
    if "T1 must" not in text or "T2 waivable" not in text or "T3 advice" not in text:
        out.append("the Tiers paragraph does not name T1 must / T2 waivable / T3 advice")
    if "Waived:" not in text:
        out.append("the report format has no `Waived:` line")
    untiered = re.findall(r"^(?:- |\d+\. )([WEL]\d+)\b(?!.*\(T[123])", text, re.M)
    for gate in untiered:
        out.append("%s has no tier" % gate)
    return out


class TierMap(unittest.TestCase):
    def test_report_doc_and_script_agree(self):
        doc = read(REPORT_DOC)
        tiers = report_doc_tiers(doc)
        self.assertEqual({r: tiers.get(r) for r in NEW_IN_Q}, NEW_IN_Q)
        old = "\n".join(l for l in doc.splitlines() if not l.startswith(tuple("| %s |" % r for r in NEW_IN_Q)))
        self.assertEqual(report_problems(old, read(REPORT_SCRIPT)), [])

    def test_web_gates_have_tiers(self):
        text = read(WEB_DOC)
        self.assertGreaterEqual(len(web_gates(text)), 20, "the scan found too few gates")
        self.assertEqual(web_problems(text), [])


class RedTests(unittest.TestCase):
    SOURCE = ('WAIVABLE = ("H04", "H05")\n'
              'rep.add("FAIL", "H04", "x")\nrep.add("FAIL", "H05", "x")\nrep.add("CHECK", "H05", "x")\n'
              'rep.add("FAIL", "H06", "x")\nrep.add("CHECK", "H07", "x")\n')
    DOC = ("| Rule | Tier | Meaning | Usual fix |\n|---|---|---|---|\n| H04 | 2 | a | b |\n| H05 | 2 / 3 | a | b |\n"
           "| H06 | 1 | a | b |\n| H07 | 3 | a | b |\n")

    def test_green_sample(self):
        self.assertEqual(report_problems(self.DOC, self.SOURCE), [])

    def test_red_wrong_tiers_and_missing_rules(self):
        cases = [
            (self.DOC.replace("| H04 | 2 |", "| H04 | 1 |"), "H04 is in WAIVABLE and not tier 2"),
            (self.DOC.replace("| H06 | 1 |", "| H06 | 2 |"), "H06 is tier 2 in the table and not in WAIVABLE"),
            (self.DOC.replace("| H07 | 3 |", "| H07 | 1 |"), "H07 only gives CHECK lines"),
            (self.DOC.replace("| H06 | 1 |", "| H06 | 3 |"), "H06 gives a FAIL that cannot be waived"),
            (self.DOC.replace("| H07 | 3 | a | b |\n", ""), "H07 is in report_check.py and not in the table"),
            (self.DOC + "| H09 | 3 | a | b |\n", "H09 is in the table and not in report_check.py"),
        ]
        for doc, expected in cases:
            self.assertTrue(any(expected in p for p in report_problems(doc, self.SOURCE)), expected)

    WEB = ("Each gate: **T1 must** · **T2 waivable** · **T3 advice**.\n"
           "- W1 Functional (T1): a\n- W2 Visual (T2): b\n1. E1 (T2): c\n2. L1 (T1; note): d\n"
           "Outcome ... `Waived: <ID>: <reason>`\n")

    def test_web_green_sample(self):
        self.assertEqual(web_problems(self.WEB), [])

    def test_web_red_samples(self):
        cases = [
            (self.WEB + "- W1 Again (T2): e\n", "W1 is used twice"),
            (self.WEB.replace("- W2 Visual (T2): b", "- W2 Visual: b"), "W2 has no tier"),
            (self.WEB.replace("**T2 waivable**", ""), "does not name"),
            (self.WEB.replace("Waived:", "Waive:"), "no `Waived:` line"),
            (self.WEB.replace("2. L1 (T1; note): d\n", ""), "no L gate has a tier"),
        ]
        for text, expected in cases:
            self.assertTrue(any(expected in p for p in web_problems(text)), expected)


if __name__ == "__main__":
    unittest.main()
