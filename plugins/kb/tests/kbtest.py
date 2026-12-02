"""kbtest.py - shared helpers of the kb plugin tests. Standard library only.

PLUGIN is the plugin folder under test: $KB_PLUGIN_ROOT when set (tests/red_proof.py points it at a broken copy),
else the folder above tests/. Sample projects are made in temporary folders named "kbtest-sample-..."; the data in
them is invented and easy to recognise (project "demo", part "main", values like SAMPLE-8080).
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

PLUGIN = os.path.abspath(os.environ.get("KB_PLUGIN_ROOT") or os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HOOKS = os.path.join(PLUGIN, "hooks")
LIB = os.path.join(PLUGIN, "lib")
HOOK_FLAGS = ["-I", "-S", "-B", "-X", "utf8"]       # as hooks/run-hook.sh starts them


def need_lib(case):
    if not os.path.isdir(os.path.join(LIB, "aiskills")):
        case.skipTest("lib/aiskills missing: this plugin folder has no copy of the shared core "
                      "(run tools/sync_shared.py --write in the repository)")


class SampleProject(unittest.TestCase):
    """A temporary project with .qkb/ and a kb.config.json (solo mode, language auto)."""

    config = {"mode": "solo", "language": "auto", "kb_root": "kb", "projects_root": "projects",
              "requests_folder": ".qkb/work/requests", "request_prefixes": ["REQ-"],
              "issue_id_patterns": ["OPEN-\\d+"], "hooks": {"mode": "on"}}

    def setUp(self):
        need_lib(self)
        self._tmp = tempfile.mkdtemp(prefix="kbtest-sample-")
        self.root = self._tmp
        os.makedirs(os.path.join(self.root, ".qkb"))
        self.write_config(self.config)

    def tearDown(self):
        shutil.rmtree(self._tmp, ignore_errors=True)

    def path(self, rel):
        return os.path.join(self.root, *rel.split("/"))

    def write(self, rel, text):
        p = self.path(rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        return p

    def write_config(self, data):
        self.write("kb.config.json", json.dumps(data, ensure_ascii=False))

    def hook(self, script, payload, *args):
        """(exit code, stdout text, parsed JSON or None) of one hook run."""
        proc = subprocess.run([sys.executable] + HOOK_FLAGS + [os.path.join(HOOKS, script)] + list(args) +
                              ["--root", self.root], input=json.dumps(payload).encode("utf-8"),
                              capture_output=True, timeout=60)
        out = proc.stdout.decode("utf-8")
        data = json.loads(out) if out.strip() else None
        return proc.returncode, out, data


def context(data):
    """additionalContext of a hook JSON (or '')."""
    return ((data or {}).get("hookSpecificOutput") or {}).get("additionalContext", "")
