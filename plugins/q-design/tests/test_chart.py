"""Tests of the chart skill: structure, chart.py on the fake data of evals/data/, the openpyxl fallback.

Run from the repository root:  python -B plugins/q-design/tests/test_chart.py
Standard library only. The Excel tests need openpyxl and are skipped with the reason printed when it is missing.
Red proof: CHART_PLUGIN_DIR=<a changed copy of plugins/q-design> runs the same tests against that copy.
"""
import contextlib
import csv
import hashlib
import importlib.util
import io
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import xml.dom.minidom
from unittest import mock

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.environ.get("CHART_PLUGIN_DIR") or os.path.dirname(HERE)
SKILL = os.path.join(PLUGIN, "skills", "chart")
SCRIPT = os.path.join(SKILL, "scripts", "chart.py")
DATA = os.path.join(os.path.dirname(HERE), "evals", "data")
ENV = dict(os.environ, PYTHONIOENCODING="utf-8", PYTHONUTF8="1")
HAS_OPENPYXL = importlib.util.find_spec("openpyxl") is not None


def read(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def sha(path):
    with open(path, "rb") as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def csv_columns(name):
    with open(os.path.join(DATA, name), encoding="utf-8", newline="") as handle:
        rows = list(csv.reader(handle))
    return rows[0], rows[1:]


def desc_of(svg_path):
    doc = xml.dom.minidom.parseString(read(svg_path).encode("utf-8"))
    return doc.getElementsByTagName("desc")[0].firstChild.data


def expected_desc(name, x, ys):
    """The <desc> line svg_chart writes: 'col: label value, label value; col: ...' with each value as in its cell."""
    header, rows = csv_columns(name)
    xi = header.index(x)
    return "; ".join("%s: %s" % (c, ", ".join("%s %s" % (r[xi], r[header.index(c)]) for r in rows)) for c in ys)


class ChartCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="chart-test-")
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def data(self, name):
        return os.path.join(DATA, name)

    def out(self, name):
        return os.path.join(self.tmp, name)

    def run_cli(self, *args):
        proc = subprocess.run([sys.executable, "-I", "-B", SCRIPT] + list(args), stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, env=ENV, cwd=self.tmp)
        return proc.returncode, proc.stdout.decode("utf-8", "replace")

    def run_inproc(self, args, no_openpyxl=False):
        """Run chart.main() in this process; with no_openpyxl the package looks missing (find_spec and import)."""
        spec = importlib.util.spec_from_file_location("chart_under_test", SCRIPT)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        real = importlib.util.find_spec
        out, err = io.StringIO(), io.StringIO()
        with contextlib.ExitStack() as stack:
            if no_openpyxl:
                stack.enter_context(mock.patch.object(importlib.util, "find_spec",
                                                      side_effect=lambda n, *a, **k: None if n == "openpyxl" else real(n, *a, **k)))
                stack.enter_context(mock.patch.dict(sys.modules, {"openpyxl": None}))
            stack.enter_context(contextlib.redirect_stdout(out))
            stack.enter_context(contextlib.redirect_stderr(err))
            rc = mod.main(args)
        return rc, out.getvalue() + err.getvalue()


class StructureTests(unittest.TestCase):
    def test_skill_files_exist(self):
        for rel in ("SKILL.md", "references/chart-types.md", "references/checklist.md", "scripts/chart.py"):
            self.assertTrue(os.path.isfile(os.path.join(SKILL, rel)), rel)

    def test_frontmatter(self):
        text = read(os.path.join(SKILL, "SKILL.md"))
        match = re.match(r'^---\nname: chart\ndescription: "(.*)"\nargument-hint: "(.*)"\n(disable-model-invocation: true\n)?---\n', text)
        self.assertIsNotNone(match, "frontmatter shape")
        parts = match.group(1).split(" | ")
        self.assertEqual(len(parts), 3, "Vietnamese | English | Japanese")
        self.assertLessEqual(len(match.group(1)), 600)

    def test_relative_links_resolve(self):
        bad = []
        for name in ("SKILL.md", "references/chart-types.md", "references/checklist.md"):
            path = os.path.join(SKILL, name)
            for link in re.findall(r"\]\(([^)#\s]+)(?:#[^)]*)?\)", read(path)):
                if "://" not in link and not os.path.exists(os.path.join(os.path.dirname(path), link)):
                    bad.append("%s -> %s" % (name, link))
        self.assertEqual(bad, [])

    def test_script_uses_only_the_standard_library_at_import_time(self):
        """openpyxl may only be imported inside a function (it is optional); matplotlib never."""
        text = read(SCRIPT)
        top = [l for l in text.splitlines() if re.match(r"^(import|from) ", l)]
        for line in top:
            self.assertNotRegex(line, r"openpyxl|matplotlib|numpy")
        self.assertNotIn("matplotlib", text.replace("PNG is not made", ""))

    def test_skill_texts_have_no_machine_path_or_card_code(self):
        for name in ("SKILL.md", "references/chart-types.md", "references/checklist.md", "scripts/chart.py"):
            text = read(os.path.join(SKILL, name))
            self.assertNotRegex(text, r"[A-Za-z]:\\|/Use[r]s/|/hom[e]/", name)
            self.assertNotRegex(text, r"\b(TASK|CARD|REQ)-\d|\bcard \d{3}\b", name)


class SvgTests(ChartCase):
    def test_bar_numbers_and_note(self):
        out = self.out("bar.svg")
        rc, text = self.run_cli("--data", self.data("monthly_hours.csv"), "--type", "bar", "--x", "month",
                                "--y", "hours_support,hours_build", "--title", "Build hours are higher", "--out", out, "--lang", "en")
        self.assertEqual(rc, 0, text)
        self.assertEqual(desc_of(out), expected_desc("monthly_hours.csv", "month", ["hours_support", "hours_build"]))
        svg = read(out)
        self.assertIn("Source: monthly_hours.csv", svg)
        self.assertIn("columns: month, hours_support, hours_build", svg)

    def test_every_svg_type_is_valid_xml_with_the_file_numbers(self):
        cases = [
            ("stacked", "monthly_hours.csv", "month", ["hours_support", "hours_build", "hours_review"], []),
            ("line", "monthly_hours.csv", "month", ["hours_build"], []),
            ("compare", "compare_teams.csv", "team", ["before", "after"], []),
            ("kpi", "kpi_weekly.csv", "week", ["defects"], ["--target", "target"]),
        ]
        for kind, name, x, ys, extra in cases:
            with self.subTest(kind):
                out = self.out(kind + ".svg")
                rc, text = self.run_cli("--data", self.data(name), "--type", kind, "--x", x, "--y", ",".join(ys),
                                        "--title", "t", "--out", out, *extra)
                self.assertEqual(rc, 0, text)
                want = ys + (["target"] if kind == "kpi" else [])
                self.assertEqual(desc_of(out), expected_desc(name, x, want))

    def test_kpi_target_line_is_dashed(self):
        out = self.out("kpi.svg")
        self.run_cli("--data", self.data("kpi_weekly.csv"), "--type", "kpi", "--x", "week", "--y", "defects",
                     "--target", "target", "--title", "t", "--out", out)
        self.assertEqual(len(re.findall(r"<polyline[^>]*stroke-dasharray", read(out))), 1)

    def test_kpi_without_target_stops(self):
        rc, text = self.run_cli("--data", self.data("kpi_weekly.csv"), "--type", "kpi", "--x", "week", "--y", "defects",
                                "--title", "t", "--out", self.out("k.svg"))
        self.assertEqual(rc, 1)
        self.assertIn("target", text)
        self.assertFalse(os.path.exists(self.out("k.svg")))

    def test_size_decides_the_svg_size(self):
        out = self.out("ppt.svg")
        self.run_cli("--data", self.data("compare_teams.csv"), "--type", "compare", "--x", "team", "--y", "before,after",
                     "--title", "t", "--out", out, "--size", "ppt")
        self.assertRegex(read(out), r'width="338\.7mm" height="190\.5mm"')

    def test_data_file_is_never_changed(self):
        before = sha(self.data("monthly_hours.csv"))
        self.run_cli("--data", self.data("monthly_hours.csv"), "--type", "bar", "--x", "month", "--y", "hours_build",
                     "--title", "t", "--out", self.out("a.svg"))
        self.assertEqual(sha(self.data("monthly_hours.csv")), before)


class DataRuleTests(ChartCase):
    def test_empty_cell_stops_with_the_row_number(self):
        rc, text = self.run_cli("--data", self.data("gaps.csv"), "--type", "line", "--x", "month", "--y", "hours",
                                "--title", "t", "--out", self.out("g.svg"))
        self.assertEqual(rc, 1)
        self.assertIn("row 3", text)
        self.assertFalse(os.path.exists(self.out("g.svg")), "no chart is written for bad data")

    def test_text_in_a_number_column_stops_with_the_row_number(self):
        rc, text = self.run_cli("--data", self.data("bad_values.csv"), "--type", "bar", "--x", "month", "--y", "hours",
                                "--title", "t", "--out", self.out("b.svg"))
        self.assertEqual(rc, 1)
        self.assertIn("row 3", text)
        self.assertIn("n/a", text)
        self.assertFalse(os.path.exists(self.out("b.svg")))

    def test_allow_gaps_leaves_a_gap_and_the_note_says_so(self):
        out = self.out("gap.svg")
        rc, text = self.run_cli("--data", self.data("gaps.csv"), "--type", "line", "--x", "month", "--y", "hours",
                                "--title", "t", "--out", out, "--allow-gaps", "--lang", "en")
        self.assertEqual(rc, 0, text)
        self.assertIn("empty cells not drawn", read(out))
        self.assertEqual(len(re.findall(r"<circle", read(out))), 2, "two real points, no invented third")

    def test_unknown_column_lists_the_columns(self):
        rc, text = self.run_cli("--data", self.data("monthly_hours.csv"), "--type", "bar", "--x", "month", "--y", "nope",
                                "--title", "t", "--out", self.out("c.svg"))
        self.assertEqual(rc, 1)
        self.assertIn("hours_support", text)

    def test_source_option_replaces_the_default_note_but_the_note_stays(self):
        out = self.out("s.svg")
        self.run_cli("--data", self.data("monthly_hours.csv"), "--type", "bar", "--x", "month", "--y", "hours_build",
                     "--title", "t", "--out", out, "--source", "Table 3 of the weekly report")
        self.assertIn("Table 3 of the weekly report", read(out))

    def test_existing_output_is_not_overwritten_without_force(self):
        out = self.out("o.svg")
        args = ["--data", self.data("monthly_hours.csv"), "--type", "bar", "--x", "month", "--y", "hours_build", "--title", "t", "--out", out]
        self.assertEqual(self.run_cli(*args)[0], 0)
        first = sha(out)
        rc, text = self.run_cli(*args)
        self.assertEqual(rc, 2, text)
        self.assertEqual(sha(out), first)
        self.assertEqual(self.run_cli(*args, "--force")[0], 0)

    def test_png_is_refused(self):
        rc, text = self.run_cli("--data", self.data("monthly_hours.csv"), "--type", "bar", "--x", "month", "--y", "hours_build",
                                "--title", "t", "--out", self.out("p.png"))
        self.assertEqual(rc, 2)
        self.assertFalse(os.path.exists(self.out("p.png")))

    def test_target_only_for_kpi_and_line(self):
        rc, _ = self.run_cli("--data", self.data("kpi_weekly.csv"), "--type", "bar", "--x", "week", "--y", "defects",
                             "--target", "target", "--title", "t", "--out", self.out("t.svg"))
        self.assertEqual(rc, 2)

    def test_pie_over_six_slices_stops(self):
        path = self.out("many.csv")
        with open(path, "w", encoding="utf-8", newline="") as handle:
            handle.write("k,v\n" + "".join("c%d,%d\n" % (i, i + 1) for i in range(7)))
        rc, text = self.run_cli("--data", path, "--type", "pie", "--x", "k", "--y", "v", "--title", "t", "--out", self.out("pie.xlsx"))
        self.assertEqual(rc, 1)
        self.assertIn("max 6", text)


class NoSvgFormTests(ChartCase):
    def test_pie_and_gantt_have_no_svg_form(self):
        for kind, extra in (("pie", ["--x", "type", "--y", "count"]), ("gantt", ["--x", "task", "--start", "start", "--end", "end"])):
            with self.subTest(kind):
                name = "task_types.csv" if kind == "pie" else "schedule.csv"
                out = self.out(kind + ".svg")
                rc, text = self.run_cli("--data", self.data(name), "--type", kind, "--title", "t", "--out", out, *extra)
                self.assertEqual(rc, 3, text)
                self.assertIn("no SVG form", text)
                self.assertFalse(os.path.exists(out), "no file is faked")


@unittest.skipUnless(HAS_OPENPYXL, "openpyxl is not installed: the native Excel chart tests are skipped")
class ExcelTests(ChartCase):
    def test_native_chart_has_data_and_chart_sheets(self):
        import openpyxl
        out = self.out("bar.xlsx")
        rc, text = self.run_cli("--data", self.data("monthly_hours.csv"), "--type", "bar", "--x", "month",
                                "--y", "hours_support,hours_build", "--title", "t", "--out", out, "--lang", "en")
        self.assertEqual(rc, 0, text)
        self.assertNotIn("FALLBACK", text)
        wb = openpyxl.load_workbook(out)
        self.assertEqual(wb.sheetnames, ["Chart", "Data"])
        header, rows = csv_columns("monthly_hours.csv")
        got = [[c.value for c in r] for r in wb["Data"].iter_rows()]
        self.assertEqual(got[0], ["month", "hours_support", "hours_build"])
        self.assertEqual([[str(v) for v in r] for r in got[1:]], [[r[0], r[1], r[2]] for r in rows])
        self.assertEqual(len(wb["Chart"]._charts), 1)
        self.assertIn("Source: monthly_hours.csv", " ".join(str(c.value) for row in wb["Chart"].iter_rows() for c in row if c.value))

    def test_pie_and_gantt_as_native_charts(self):
        import openpyxl
        for kind, name, extra in (("pie", "task_types.csv", ["--x", "type", "--y", "count"]),
                                  ("gantt", "schedule.csv", ["--x", "task", "--start", "start", "--end", "end"])):
            with self.subTest(kind):
                out = self.out(kind + ".xlsx")
                rc, text = self.run_cli("--data", self.data(name), "--type", kind, "--title", "t", "--out", out, *extra)
                self.assertEqual(rc, 0, text)
                self.assertEqual(len(openpyxl.load_workbook(out)["Chart"]._charts), 1)

    def test_excel_data_file_can_be_charted_as_svg(self):
        import openpyxl
        wb = openpyxl.Workbook()
        ws = wb.active
        ws.title = "Hours"
        header, rows = csv_columns("monthly_hours.csv")
        ws.append(header)
        for r in rows:
            ws.append([r[0]] + [int(v) for v in r[1:]])
        src = self.out("in.xlsx")
        wb.save(src)
        out = self.out("from-xlsx.svg")
        rc, text = self.run_cli("--data", src, "--sheet", "Hours", "--type", "bar", "--x", "month", "--y", "hours_build",
                                "--title", "t", "--out", out)
        self.assertEqual(rc, 0, text)
        self.assertEqual(desc_of(out), expected_desc("monthly_hours.csv", "month", ["hours_build"]))
        self.assertIn("Hours", read(out), "the sheet name is in the source note")


class FallbackTests(ChartCase):
    """openpyxl missing: the first line says so, the SVG is written, pie and gantt stop (exit 3)."""

    def test_xlsx_request_without_openpyxl_writes_an_svg_and_says_so_first(self):
        want = self.out("fb.xlsx")
        rc, text = self.run_inproc(["--data", self.data("monthly_hours.csv"), "--type", "bar", "--x", "month",
                                    "--y", "hours_build", "--title", "t", "--out", want], no_openpyxl=True)
        self.assertEqual(rc, 0, text)
        self.assertTrue(text.splitlines()[0].startswith("FALLBACK:"), text)
        self.assertIn("openpyxl", text.splitlines()[0])
        self.assertFalse(os.path.exists(want), "no Excel file is faked")
        svg = self.out("fb.svg")
        self.assertTrue(os.path.isfile(svg))
        self.assertEqual(desc_of(svg), expected_desc("monthly_hours.csv", "month", ["hours_build"]))
        self.assertIn(svg, text.splitlines()[0], "the line names the file that was made")

    def test_pie_and_gantt_without_openpyxl_stop_with_exit_3_and_write_nothing(self):
        for kind, name, extra in (("pie", "task_types.csv", ["--x", "type", "--y", "count"]),
                                  ("gantt", "schedule.csv", ["--x", "task", "--start", "start", "--end", "end"])):
            with self.subTest(kind):
                rc, text = self.run_inproc(["--data", self.data(name), "--type", kind, "--title", "t",
                                            "--out", self.out(kind + ".xlsx"), *extra], no_openpyxl=True)
                self.assertEqual(rc, 3, text)
                self.assertIn("openpyxl", text)
                self.assertEqual(os.listdir(self.tmp), [], "no file at all")

    def test_excel_data_file_without_openpyxl_asks_for_csv(self):
        fake = self.out("in.xlsx")
        with open(fake, "wb") as handle:
            handle.write(b"PK\x03\x04 not read")
        rc, text = self.run_inproc(["--data", fake, "--type", "bar", "--x", "a", "--y", "b", "--title", "t",
                                    "--out", self.out("x.svg")], no_openpyxl=True)
        self.assertEqual(rc, 1, text)
        self.assertIn("CSV UTF-8", text)

    def test_fallback_does_not_overwrite_an_existing_svg(self):
        svg = self.out("keep.svg")
        with open(svg, "w", encoding="utf-8") as handle:
            handle.write("keep")
        rc, text = self.run_inproc(["--data", self.data("monthly_hours.csv"), "--type", "bar", "--x", "month",
                                    "--y", "hours_build", "--title", "t", "--out", self.out("keep.xlsx")], no_openpyxl=True)
        self.assertEqual(rc, 2, text)
        self.assertEqual(read(svg), "keep")


class LayoutTests(ChartCase):
    def test_works_in_a_folder_install_layout(self):
        """Folder install: .claude/skills/design-chart and .claude/skills/design-print side by side."""
        root = os.path.join(self.tmp, "skills")
        shutil.copytree(os.path.join(PLUGIN, "skills", "chart"), os.path.join(root, "design-chart"), ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copytree(os.path.join(PLUGIN, "skills", "print"), os.path.join(root, "design-print"), ignore=shutil.ignore_patterns("__pycache__"))
        out = os.path.join(self.tmp, "folder.svg")
        proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(root, "design-chart", "scripts", "chart.py"), "--data",
                               self.data("monthly_hours.csv"), "--type", "bar", "--x", "month", "--y", "hours_build",
                               "--title", "t", "--out", out], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=ENV)
        self.assertEqual(proc.returncode, 0, proc.stdout.decode("utf-8", "replace"))
        self.assertEqual(desc_of(out), expected_desc("monthly_hours.csv", "month", ["hours_build"]))

    def test_missing_report_skill_is_a_clear_error(self):
        root = os.path.join(self.tmp, "alone")
        shutil.copytree(os.path.join(PLUGIN, "skills", "chart"), os.path.join(root, "chart"), ignore=shutil.ignore_patterns("__pycache__"))
        proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(root, "chart", "scripts", "chart.py"), "--data",
                               self.data("monthly_hours.csv"), "--type", "bar", "--x", "month", "--y", "hours_build",
                               "--title", "t", "--out", os.path.join(self.tmp, "none.svg")], stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, env=ENV)
        self.assertNotEqual(proc.returncode, 0)
        text = proc.stdout.decode("utf-8", "replace")
        self.assertIn("svg_chart.py not found", text)
        self.assertNotIn("Traceback", text)
        self.assertFalse(os.path.exists(os.path.join(self.tmp, "none.svg")))


if __name__ == "__main__":
    unittest.main(verbosity=1)
