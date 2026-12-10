"""test_auto_chain.py - the 10-step design chain of shared/aiskills/auto_chain.py.

Same harness as test_auto.py: every hook run is a real child process with a fake Claude home and project.
Green tests show the chain; RedProof copies the shared aiskills folder, breaks ONE rule of the chain (or the
wiring in auto.py) in the copy and shows the same scenario then goes wrong, so each skip condition and each way
to close the chain is guarded.
Run: python -I -B -m unittest discover -s tools/tests -p "test_auto_chain.py"
"""
import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from helpers import ROOT, read, temp_dir, write  # noqa: E402
from test_auto import ALL, Base  # noqa: E402

SHARED = os.path.join(ROOT, "shared", "aiskills")
AUTO = os.path.join(SHARED, "auto.py")
DOC_PROMPT = "Viết thiết kế BD cho module tưới"
UI_PROMPT = "Thiết kế màn hình đăng nhập"
MARK = "[thiết kế %d/10]"


class ChainBase(Base):
    def walk(self, *skills, **args):
        for name in skills:
            self.tool("Skill", skill=name, **args)

    def at(self, k, line):
        self.assertTrue(line.startswith(MARK % k), "want step %d, got %r" % (k, line))
        self.assertNotIn("\n", line)
        self.assertIn("Luật dự án đứng trên", line)
        self.assertLessEqual(len(line), 200)

    caller = "kb"

    def design(self, text=DOC_PROMPT):
        return self.prompt(text, plugin=self.caller)


class Chain(ChainBase):
    def test_opens_with_first_step_and_one_line(self):
        self.kb_project()
        self.start()
        line = self.design()
        self.at(1, line)
        self.assertIn("/kb:search", line)

    def test_no_kb_config_skips_step_1(self):
        self.start()
        self.at(2, self.design())

    def test_not_a_design_prompt_stays_silent(self):
        self.kb_project()
        self.start()
        self.assertEqual(self.prompt("hôm nay trời đẹp"), "")

    def test_skill_call_marks_step_done(self):
        self.kb_project()
        self.start()
        self.design()
        self.walk("kb:search")
        self.at(2, self.design())

    def test_slash_prompt_marks_step_done(self):
        self.kb_project()
        self.start()
        self.design()
        self.assertEqual(self.prompt("/kb:search tên module"), "")
        self.at(2, self.design())

    def test_plugin_prefix_of_skill_name_is_accepted(self):
        self.kb_project()
        self.start()
        self.design()
        self.walk("ai-skills:kb:search")
        self.at(2, self.design())

    def test_chain_line_replaces_item_3_to_6(self):
        self.kb_project()
        self.start()
        self.at(1, self.design("Viết thiết kế BD và vẽ sơ đồ luồng"))      # figure (4) would say /design:diagram

    def test_kb_first_and_debug_keep_their_own_line(self):
        self.kb_project()
        self.start()
        line = self.design("Theo KB, thiết kế BD cho module tưới")
        self.assertIn("/kb:search", line)
        self.assertFalse(line.startswith("[thiết kế"))

    def test_without_csv_ui_map_outbound_chain_ends_after_step_3(self):
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.assertEqual(self.design(), "")

    def test_csv_word_brings_step_4(self):
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.at(4, self.design("Thiết kế BD, có bảng CSV số liệu"))

    def test_csv_file_read_brings_step_4(self):
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        write(os.path.join(self.project, "data", "a.csv"), "a,b\n")
        self.tool("Read", file_path=os.path.join(self.project, "data", "a.csv"))
        self.at(4, self.design())

    def test_ui_prompt_brings_step_5_and_skips_document_steps(self):
        self.start()
        self.at(3, self.design(UI_PROMPT))            # step 2 (document template) is skipped in the UI branch
        self.walk("design:diagram")
        self.at(5, self.design(UI_PROMPT))

    def test_ui_file_written_brings_step_5(self):
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.tool("Write", file_path=self.doc("web/index.html"))
        self.at(5, self.design())

    def test_step_6_needs_ui_and_print(self):
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram", "design:web")
        self.assertEqual(self.design(UI_PROMPT), "")
        self.at(6, self.design("Thiết kế màn hình, xuất PDF để in"))

    def test_step_6_without_ui_is_skipped(self):
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.assertEqual(self.design("Thiết kế BD, xuất PDF"), "")

    def test_diagram_file_marks_step_3(self):
        self.start()
        self.design()
        self.walk("writing-style:check")
        self.tool("Write", file_path=self.doc("out/flow.drawio"))
        self.at(4, self.design("Thiết kế BD, bảng CSV"))

    def test_step_7_and_8_follow_a_written_design_doc(self):
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.tool("Write", file_path=self.doc("out/BD-tuoi.md"))
        self.at(7, self.design())
        self.walk("review:design")
        self.at(8, self.design())
        self.walk("writing-style:check")
        self.assertEqual(self.design(), "")

    def test_step_2_is_dropped_once_a_doc_is_written(self):
        self.start()
        self.design()
        self.tool("Write", file_path=self.doc("out/BD-tuoi.md"))      # 2 is obsolete, 3 is not forced
        self.at(3, self.design())

    def test_one_line_per_turn_with_the_chain(self):
        self.start()
        self.at(2, self.design())
        self.assertEqual(self.tool("Write", file_path=self.doc("out/BD-tuoi.md")), "")

    def test_full_review_does_not_count_as_light_review(self):
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.tool("Write", file_path=self.doc("out/BD-tuoi.md"))
        self.walk("review:design", args="full")
        self.at(7, self.design())

    def test_step_9_needs_code_edit_and_module_dd_table(self):
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.tool("Write", file_path=self.doc("src/tuoi.py"))
        self.walk("code:change")
        self.assertEqual(self.design(), "")
        write(os.path.join(self.project, "docs", "module-dd-map.md"), "x\n")
        self.at(9, self.design())

    def test_step_9_done_by_writing_the_dd(self):
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        write(os.path.join(self.project, "docs", "module-dd-map.md"), "x\n")
        self.tool("Write", file_path=self.doc("src/tuoi.py"))
        self.walk("code:change")
        self.tool("Write", file_path=self.doc("out/DD-tuoi.md"))
        self.at(7, self.design())

    def test_step_10_needs_a_wish_to_send_out(self):
        self.start()
        self.design()
        self.tool("Write", file_path=self.doc("out/BD-tuoi.md"))
        self.walk("writing-style:check", "design:diagram", "review:design")
        self.assertEqual(self.design("Thiết kế BD cho module tưới"), "")
        self.at(10, self.design("Thiết kế BD, rồi gửi khách"))

    def test_missing_plugin_drops_its_steps(self):
        self.caller = "flow"
        self.start(plugins=("writing-style", "flow"))
        self.design()
        self.walk("writing-style:check")
        self.assertEqual(self.design("Thiết kế BD, bảng CSV, gửi khách"), "")     # design, review: not present

    def test_chain_switch_off_in_one_scope_wins(self):
        self.kb_project()
        self.switch("user", {"chains": {"design": True}})
        self.switch("project", {"chains": {"design": False}})
        self.start()
        self.assertEqual(self.design(), "")

    def test_session_line_after_compact_has_step(self):
        self.kb_project()
        self.start()
        self.design()
        self.walk("kb:search")
        self.design()
        lines = self.start(plugins=("kb",), source="compact")
        self.assertIn("thiết kế 2/10", lines[0])
        self.assertLessEqual(len(lines[0]), 200)

    def test_session_line_without_step_has_no_dangling_dot(self):
        # an item off, no chain step -> the session line ends without " · "
        self.switch("user", {"items": {"figure": False}})
        for source in ("startup", "compact"):
            lines = [x for x in self.start(source=source) if x]
            self.assertEqual(len(lines), 1, (source, lines))
            self.assertIn("figure", lines[0])
            self.assertFalse(lines[0].rstrip().endswith("·"), (source, lines[0]))
            self.assertLessEqual(len(lines[0]), 200)
            self.sid += "-n"

    def test_new_session_starts_a_new_chain(self):
        self.kb_project()
        self.start()
        self.design()
        self.walk("kb:search")
        self.sid = self.sid + "-b"
        self.start()
        self.at(1, self.design())

    def test_clear_closes_the_chain(self):
        self.kb_project()
        self.start()
        self.design()
        self.walk("kb:search")
        self.start(source="clear")
        self.at(1, self.design())

    def test_idle_turns_close_the_chain(self):
        self.kb_project()
        self.start()
        self.design()
        self.walk("kb:search")
        for _ in range(10):
            self.assertEqual(self.prompt("hôm nay trời đẹp"), "")
        self.at(1, self.design())

    def test_nine_idle_turns_keep_the_chain(self):
        self.kb_project()
        self.start()
        self.design()
        self.walk("kb:search")
        for _ in range(9):
            self.prompt("hôm nay trời đẹp")
        self.at(2, self.design())

    def test_state_file_keeps_no_prompt(self):
        self.kb_project()
        self.start()
        self.design("Thiết kế BD cho module tưới-chuyên-biệt")
        folder = os.path.join(self.home, "ai-skills", "state")
        text = "".join(read(os.path.join(folder, n)) for n in os.listdir(folder) if n.endswith(".json"))
        self.assertIn('"chain"', text)
        self.assertNotIn("chuyên-biệt", text)

    def test_sub_agent_stays_silent(self):
        self.kb_project()
        self.start()
        self.assertEqual(self.run_hook("kb", "UserPromptSubmit", prompt=DOC_PROMPT, agent_type="Explore"), "")


class RedProof(ChainBase):
    """Break one rule in a copy: the scenario that must hold then fails (the green twin is in Chain)."""

    def copy_with(self, name, edit):
        dest = os.path.join(temp_dir(self), "aiskills")
        os.makedirs(dest)
        for entry in os.listdir(SHARED):
            full = os.path.join(SHARED, entry)
            if os.path.isfile(full) and not entry.endswith(".pyc"):
                text = read(full)
                write(os.path.join(dest, entry), edit(text) if entry == name else text)
        self.auto = os.path.join(dest, "auto.py")

    def broken(self, name, *pairs):
        def edit(text):
            for old, new in zip(pairs[0::2], pairs[1::2]):
                self.assertIn(old, text)
                text = text.replace(old, new, 1)
            return text
        self.copy_with(name, edit)

    def chain_step(self, number, **drop):
        """Remove the "when" list of one step in the copy of auto.chain.json."""
        def edit(text):
            data = json.loads(text)
            step = [s for s in data["steps"] if s["n"] == number][0]
            for key, value in drop.items():
                if value is None:
                    step.pop(key, None)
                else:
                    step[key] = value
            return json.dumps(data, ensure_ascii=False)
        self.copy_with("auto.chain.json", edit)

    def test_red_no_csv_step_4(self):
        self.chain_step(4, when=None)
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.at(4, self.design())

    def test_red_no_ui_step_5(self):
        self.chain_step(5, when=None)
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.at(5, self.design())

    def test_red_no_print_step_6(self):
        self.chain_step(6, when=["print"])
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.at(6, self.design("Thiết kế BD, xuất PDF"))

    def test_red_no_module_table_step_9(self):
        self.chain_step(9, when=["code"])
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.tool("Write", file_path=self.doc("src/tuoi.py"))
        self.walk("code:change")
        self.at(9, self.design())

    def test_red_no_outbound_step_10(self):
        self.chain_step(10, when=None)
        self.start()
        self.design()
        self.tool("Write", file_path=self.doc("out/BD-tuoi.md"))
        self.walk("writing-style:check", "design:diagram", "review:design")
        self.at(10, self.design())

    def test_red_review_before_any_write(self):
        self.broken("auto_chain.py", 'if step.get("after_write") and not flags.get("written"):\n        return False\n    return all(',
                    "return all(")
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.at(7, self.design())

    def test_red_missing_plugin_not_dropped(self):
        self.broken("auto_chain.py", 'if step.get("plugin") and step["plugin"] not in present:\n        return False',
                    "pass")
        self.caller = "flow"
        self.start(plugins=("writing-style", "flow"))
        self.design()
        self.walk("writing-style:check")
        self.at(3, self.design())

    def test_red_ui_only_still_asks_document_steps(self):
        self.broken("auto_chain.py", 'return not (flags.get("ui") and not flags.get("doc"))', "return True")
        self.start()
        self.at(2, self.design(UI_PROMPT))

    def test_red_diagram_file_not_a_done_mark(self):
        self.chain_step(3, files_ext=None)
        self.start()
        self.design()
        self.walk("writing-style:check")
        self.tool("Write", file_path=self.doc("out/flow.drawio"))
        self.at(3, self.design("Thiết kế BD, bảng CSV"))

    def test_red_light_review_counts_for_full(self):
        self.chain_step(7, args_not=None)
        self.start()
        self.design()
        self.walk("writing-style:check", "design:diagram")
        self.tool("Write", file_path=self.doc("out/BD-tuoi.md"))
        self.walk("review:design", args="full")
        self.at(8, self.design())

    def test_red_replace_keeps_item_line_of_1_2(self):
        self.broken("auto_chain.py", "best_n not in (1, 2)", "True",
                    "best_n in (3, 4, 5, 6) or (design and best_n == 0)", "True")
        self.kb_project()
        self.start()
        self.at(1, self.design("Theo KB, thiết kế BD cho module tưới"))

    def test_red_second_line_in_one_turn(self):
        self.broken("auto_chain.py", 'fired.get("chain") == turn_no', "False")
        self.start()
        self.design()
        self.at(3, self.tool("Write", file_path=self.doc("out/BD-tuoi.md")))

    def test_red_chain_switch(self):
        self.broken("auto.py", '"chains": {"design": not chains}', '"chains": {"design": True}')
        self.kb_project()
        self.switch("project", {"chains": {"design": False}})
        self.start()
        self.at(1, self.design())

    def test_red_idle_turns_do_not_close(self):
        self.broken("auto_chain.py", '>= int(config()["idle_turns"])', ">= 10 ** 9")
        self.kb_project()
        self.start()
        self.design()
        self.walk("kb:search")
        for _ in range(10):
            self.prompt("hôm nay trời đẹp")
        self.at(2, self.design())

    def test_red_clear_does_not_close(self):
        self.broken("auto.py", 'if source == "clear":\n                e.pop("chain", None)',
                    'if source == "never":\n                e.pop("chain", None)')
        self.kb_project()
        self.start()
        self.design()
        self.walk("kb:search")
        self.start(source="clear")
        self.at(2, self.design())

    def test_red_compact_line_without_step(self):
        self.broken("auto.py", 'data.get("source") == "compact" else ""', 'data.get("source") == "never" else ""')
        self.kb_project()
        self.start()
        self.design()
        self.walk("kb:search")
        lines = self.start(plugins=("kb",), source="compact")
        self.assertNotIn("thiết kế", lines[0])


if __name__ == "__main__":
    unittest.main()
