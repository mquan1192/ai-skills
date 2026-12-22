"""test_donewatch.py - flow_donewatch.py: one soft block when a team session leaves its [DONE] / [BLOCKED] for LEAD
only in its reply text; silent when off, in solo mode, for LEAD itself, after a successful send, on a second stop
and on bad input. Also the installer option --donewatch.

Run: python -I -B tests/test_donewatch.py   (or tests/run_tests.py)
"""
import json
import os
import subprocess
import sys
import tempfile
import shutil
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from flowtest import HOOK_FLAGS, HOOKS, LIB, PLUGIN, SampleProject  # noqa: E402

LEAD_ID = "sample-lead-id"                     # not a real session id (the scan would flag one)
REPORT = "[T-1 · PART-01] Build → Lead [DONE] 10:05: out/x.md ready."


class DoneWatch(SampleProject):
    def on(self, **extra):
        team = {"roles": {"LEAD": {"session_title": "Lead", "session_id": LEAD_ID}}}
        return self.config_with(mode="team", donewatch={"enabled": True}, team=team, **extra)

    def turn(self, title="Build", final=REPORT, send=None, ok=True, name="t.jsonl", meta_prompt=False):
        """A transcript: title, one prompt, optional send tool call + result, final reply text."""
        lines = [{"type": "custom-title", "customTitle": title}] if title else []
        lines.append({"type": "user", "message": {"content": [{"type": "text", "text": "do PART-01"}]}})
        if send is not None:
            tool, to = send
            lines.append({"type": "assistant", "message": {"content": [
                {"type": "tool_use", "id": "tu1", "name": tool, "input": {"to": to, "message": REPORT}}]}})
            result = '{"success":true}' if ok else '{"success":false}'
            lines.append({"type": "user", "message": {"content": [
                {"type": "tool_result", "tool_use_id": "tu1", "content": result}]}})
        lines.append({"type": "assistant", "message": {"content": [{"type": "text", "text": final}]}})
        return self.write(".sample/" + name, "".join(json.dumps(l, ensure_ascii=False) + "\n" for l in lines))

    def stop(self, path, **extra):
        payload = {"hook_event_name": "Stop", "session_id": "s1", "transcript_path": path}
        payload.update(extra)
        return self.hook("flow_donewatch.py", payload)

    def blocked(self, result):
        code, _out, data = result
        self.assertEqual(code, 0)
        return isinstance(data, dict) and data.get("decision") == "block"

    def test_off_by_default_and_in_solo_mode(self):
        self.assertFalse(self.blocked(self.stop(self.turn())), "no donewatch key -> silent")
        self.config_with(mode="solo", donewatch={"enabled": True})
        self.assertFalse(self.blocked(self.stop(self.turn())), "solo mode -> silent")

    def test_report_left_in_text_is_blocked_once(self):
        self.on()
        result = self.stop(self.turn())
        self.assertTrue(self.blocked(result))
        self.assertIn(LEAD_ID, result[2]["reason"])
        self.assertFalse(self.blocked(self.stop(self.turn(), stop_hook_active=True)), "never twice")

    def test_successful_send_is_silent_failed_send_blocks(self):
        self.on()
        for tool in ("SendMessage", "mcp__ccd_session_mgmt__send_message"):
            for to in (LEAD_ID, "Lead"):
                self.assertFalse(self.blocked(self.stop(self.turn(send=(tool, to)))), (tool, to))
        self.assertTrue(self.blocked(self.stop(self.turn(send=("SendMessage", LEAD_ID), ok=False))))
        self.assertTrue(self.blocked(self.stop(self.turn(send=("SendMessage", "Review")))), "sent to someone else")

    def test_lead_itself_no_title_or_no_report_is_silent(self):
        self.on()
        self.assertFalse(self.blocked(self.stop(self.turn(title="Lead"))))
        self.assertFalse(self.blocked(self.stop(self.turn(title=""))))
        self.assertFalse(self.blocked(self.stop(self.turn(final="Done for today, nothing for anyone."))))
        self.assertFalse(self.blocked(self.stop(self.turn(final="[DONE] note in my own queue."))), "no -> LEAD")

    def test_role_name_and_ascii_arrow_count(self):
        self.on()
        self.assertTrue(self.blocked(self.stop(self.turn(final="[BLOCKED] Build -> LEAD: need the digest"))))

    def test_last_assistant_message_wins(self):
        self.on()
        path = self.turn(final="working")
        self.assertTrue(self.blocked(self.stop(path, last_assistant_message=REPORT)))

    def test_bad_input_is_silent(self):
        self.on()
        for payload in ({"hook_event_name": "Stop"}, {"hook_event_name": "Stop", "transcript_path": 5},
                        {"hook_event_name": "Stop", "transcript_path": self.path("missing.jsonl")},
                        {"hook_event_name": "UserPromptSubmit", "transcript_path": self.turn()}):
            self.assertFalse(self.blocked(self.hook("flow_donewatch.py", payload)), payload)
        proc = subprocess.run([sys.executable] + HOOK_FLAGS + [os.path.join(HOOKS, "flow_donewatch.py"),
                                                                "--root", self.root],
                              input=b"{broken", capture_output=True, timeout=60)
        self.assertEqual((proc.returncode, proc.stdout), (0, b""))

    def test_reason_follows_language(self):
        self.on(language="vi")
        self.assertIn("công cụ", self.stop(self.turn())[2]["reason"])


def lib_knows_multi():
    """The plugin's lib/aiskills copy reads mode multi (copied from shared/ by tools/sync_shared.py, P5-1)."""
    with open(os.path.join(LIB, "aiskills", "config.py"), encoding="utf-8") as handle:
        return any(l.startswith("MODES =") and "multi" in l for l in handle.read().splitlines())


@unittest.skipUnless(lib_knows_multi(), "lib/aiskills copy is older than shared/ (sync_shared, P5-1): "
                     "run _k/P3-5b/run_p35b.py, which tests with the shared copy")
class DoneWatchSchema3(DoneWatch):
    """Schema 3 (4.0.0): mode multi, no team key, so no LEAD title or id; the role name alone counts (P3-5b)."""

    def on(self, **extra):
        data = json.loads(json.dumps(self.config))
        data.pop("team", None)
        data.update(schema=3, mode="multi", donewatch={"enabled": True}, **extra)
        self.write_config(data)
        return data

    def test_lead_names_without_team_key(self):
        sys.path.insert(0, HOOKS)
        try:
            import flow_donewatch
        finally:
            sys.path.remove(HOOKS)
        for cfg in ({"schema": 3, "mode": "multi"}, {"team": None}, {"team": {"roles": {"LEAD": "x"}}}, None):
            self.assertEqual(flow_donewatch.lead_names(cfg), ("", ""), cfg)

    def test_role_name_report_is_blocked(self):
        self.on()
        result = self.stop(self.turn(final="[DONE] Build -> LEAD: out/x.md ready"))
        self.assertTrue(self.blocked(result))
        self.assertIn("LEAD", result[2]["reason"])
        self.assertFalse(self.blocked(self.stop(self.turn(final="[DONE] -> LEAD", send=("SendMessage", "LEAD")))))

    def test_title_report_is_not_seen(self):
        self.on()
        self.assertFalse(self.blocked(self.stop(self.turn())), "-> Lead (a title) is unknown in schema 3")

    # the schema 2 cases of the parent class do not apply: they name the LEAD title / id
    test_report_left_in_text_is_blocked_once = None
    test_successful_send_is_silent_failed_send_blocks = None
    test_lead_itself_no_title_or_no_report_is_silent = None
    test_last_assistant_message_wins = None
    test_reason_follows_language = None


class InstallDoneWatch(unittest.TestCase):
    def setUp(self):
        self.target = tempfile.mkdtemp(prefix="flowtest-dw-")

    def tearDown(self):
        shutil.rmtree(self.target, ignore_errors=True)

    def run_install(self, *args):
        proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(PLUGIN, "setup", "install.py"),
                               "--target", self.target, "--mode", "team"] + list(args),
                              capture_output=True, timeout=300)
        return proc.returncode, proc.stdout.decode("utf-8", "replace")

    def read_json(self, rel):
        with open(os.path.join(self.target, *rel.split("/")), encoding="utf-8") as handle:
            return json.load(handle)

    def test_option_adds_and_removes_the_stop_hook(self):
        code, out = self.run_install("--donewatch", "--apply")
        self.assertEqual(code, 0, out)
        stop = self.read_json(".claude/settings.json")["hooks"]["Stop"]
        self.assertTrue(any("flow_donewatch.py" in h["command"] for e in stop for h in e["hooks"]))
        self.assertTrue(os.path.isfile(os.path.join(self.target, ".workflow", "hooks", "flow_donewatch.py")))
        self.assertIs(self.read_json(".workflow/workflow.config.json")["donewatch"]["enabled"], True)
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertIs(self.read_json(".workflow/workflow.config.json")["donewatch"]["enabled"], True, "kept")
        code, out = self.run_install("--no-donewatch", "--apply")
        self.assertEqual(code, 0, out)
        with open(os.path.join(self.target, ".claude", "settings.json"), encoding="utf-8") as handle:
            self.assertNotIn("flow_donewatch", handle.read())
        self.assertIs(self.read_json(".workflow/workflow.config.json")["donewatch"]["enabled"], False)


if __name__ == "__main__":
    unittest.main()
