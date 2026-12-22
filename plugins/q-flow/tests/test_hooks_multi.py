"""test_hooks_multi.py - the flow hooks read mode multi (schema 3) like the old value team.

flow_context.py names the role queue file, flow_donewatch.py watches the [DONE] report, flow_common.load() reads a
schema 1 file without mode as a multi-session project. A solo project stays as it was.
Run: python -I -B tests/test_hooks_multi.py   (or tests/run_tests.py)
"""
import json
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from flowtest import LIB, SampleProject, context  # noqa: E402
import test_donewatch  # noqa: E402 - the module, not its classes (discovery would run them twice)


def lib_knows_multi():
    """The plugin's lib/aiskills copy reads mode multi (it is copied from shared/ by tools/sync_shared.py, P5-1)."""
    with open(os.path.join(LIB, "aiskills", "config.py"), encoding="utf-8") as handle:
        line = [l for l in handle.read().splitlines() if l.startswith("MODES =")]
    return bool(line) and "multi" in line[0]


NEEDS_LIB = unittest.skipUnless(lib_knows_multi(), "lib/aiskills copy is older than shared/ (sync_shared, P5-1): "
                                "run _k/P3-5/run_p35.py, which tests with the shared copy")


@NEEDS_LIB
class ContextMulti(SampleProject):
    def line(self, sid):
        return context(self.context_hook(300000, sid=sid, prompt="the SAMPLE question")[2])

    def test_multi_and_old_team_name_the_queue_file_solo_does_not(self):
        self.assertNotIn("QUEUE", self.line("m0"), "solo")
        for index, mode in enumerate(("multi", "team")):
            self.config_with(mode=mode)
            self.assertIn("QUEUE_<ROLE>.md", self.line("m%d" % (index + 1)), mode)

    def test_schema_1_without_mode_is_multi(self):
        data = json.loads(json.dumps(self.config))
        data["schema"] = 1
        del data["mode"]
        self.write_config(data)
        self.assertIn("QUEUE_<ROLE>.md", self.line("m4"))


@NEEDS_LIB
class DoneWatchMulti(test_donewatch.DoneWatch):
    """The same DoneWatch cases would pass with mode multi; here only the mode switch."""

    def on_multi(self):
        return self.config_with(mode="multi", donewatch={"enabled": True},
                                team={"roles": {"LEAD": {"session_title": "Lead", "session_id": "sample-lead-id"}}})

    def test_multi_blocks_a_report_left_in_text(self):
        self.on_multi()
        self.assertTrue(self.blocked(self.stop(self.turn())))

    def test_solo_is_silent_even_when_enabled(self):
        self.config_with(mode="solo", donewatch={"enabled": True})
        self.assertFalse(self.blocked(self.stop(self.turn())))

    def test_unknown_mode_is_silent(self):
        self.config_with(mode="nonsense", donewatch={"enabled": True})
        self.assertFalse(self.blocked(self.stop(self.turn())))


for _name in [n for n in dir(test_donewatch.DoneWatch) if n.startswith("test_")]:   # base cases run in test_donewatch
    setattr(DoneWatchMulti, _name, None)

if __name__ == "__main__":
    unittest.main()
