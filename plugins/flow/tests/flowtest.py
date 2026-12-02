"""flowtest.py - shared helpers of the flow plugin tests. Standard library only.

PLUGIN is the plugin folder under test: $FLOW_PLUGIN_ROOT when set (tests/red_proof.py points it at a broken copy),
else the folder above tests/. Sample projects are made in temporary folders named "flowtest-sample-..."; the data
in them is invented and easy to recognise (project "demo", values like SAMPLE-4242).

plugin_copy() makes a complete plugin in a temporary folder for the installer tests: a copy of PLUGIN, plus small
sample files for the parts another file set provides (scripts, skills, card templates, config example) when they
are missing, plus a fresh MANIFEST.json for that copy.
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

PLUGIN = os.path.abspath(os.environ.get("FLOW_PLUGIN_ROOT") or os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HOOKS = os.path.join(PLUGIN, "hooks")
LIB = os.path.join(PLUGIN, "lib")
HOOK_FLAGS = ["-I", "-S", "-B", "-X", "utf8"]       # as hooks/run-hook.sh starts them

SAMPLE_CONFIG = {
    "schema": 2, "mode": "solo", "language": "en", "approver": "owner", "project_name": "demo",
    "paths": {"cards": "docs/cards", "process_docs": "docs/process", "roles_docs": "docs/process/roles", "lead": "lead",
              "tasks": "", "scripts": ".workflow/scripts", "process_log": ".workflow/log", "trash": ".workflow/trash"},
    "zones": {"mode": "in-place"}, "solo": {"review": "subagent"}, "gate": {"hosts": ["python"], "tests": []},
    "release": {"apply": True},
    "protected_paths": ["AGENTS.md", "CLAUDE.md", ".claude/", ".workflow/scripts/", ".workflow/workflow.config.json",
                        ".github/workflows/", "hooks/", "migrations/"],
    "context": {"enabled": True, "warn_tokens": 200000, "strong_tokens": 500000},
    "turnlog": {"enabled": False},
    "integrations": {"writing_style_skill": "auto", "kb": "auto"},
}
SAMPLE_TEAM = {
    "team": {"roles": {"LEAD": {"session_title": "SAMPLE Lead"}}, "session_map_file": ".workflow/sessions.local.json",
             "report": {}, "sprint": {}, "docs": {}, "stale": {}},
}

FIXTURES = {
    "config/workflow.config.example.json": json.dumps(SAMPLE_CONFIG, indent=2) + "\n",
    "config/workflow.config.team.json": json.dumps(SAMPLE_TEAM, indent=2) + "\n",
    "scripts/flow.py": "# SAMPLE entry\n",
    "scripts/cardflow/__init__.py": "# SAMPLE package\n",
    "scripts/cardflow/board.py": "# SAMPLE board\n",
    "skills/flow-card/SKILL.md": "---\nname: flow-card\ndescription: \"SAMPLE\"\n---\n# flow-card\n",
    "skills/flow-team/SKILL.md": "---\nname: flow-team\ndescription: \"SAMPLE\"\ndisable-model-invocation: true\n---\n",
    "skills/flow-lead/SKILL.md": "---\nname: flow-lead\ndescription: \"SAMPLE\"\ndisable-model-invocation: true\n---\n",
    "templates/cards/README.md": "# SAMPLE cards\n",
    "templates/cards/_TEMPLATE/CARD.md": "# SAMPLE card\n",
    "templates/lead/board.md": "# SAMPLE board\n",
    "templates/roles/NOTES_ROLE.md": "# SAMPLE notes\n",
    "templates/ROLES.md": "# SAMPLE roles\n",
    "templates/NAMES.md": "# SAMPLE names\n",
    "templates/POLICY.default.md": "# SAMPLE policy\n",
}
FIXTURE_DIRS = ("config", "scripts", "skills/flow-card", "skills/flow-team", "skills/flow-lead", "templates/cards",
                "templates/lead", "templates/roles")


def need_lib(case=None):
    if not os.path.isdir(os.path.join(LIB, "aiskills")):
        reason = ("lib/aiskills missing: this plugin folder has no copy of the shared core "
                  "(run tools/sync_shared.py --write in the repository)")
        if case is None:
            raise unittest.SkipTest(reason)
        case.skipTest(reason)


def rehash(folder):
    """Write MANIFEST.json of a plugin copy (same form as tools/build_manifest.py)."""
    files = {}
    for base, dirs, names in os.walk(folder):
        dirs[:] = sorted(d for d in dirs if d != "__pycache__")
        for name in sorted(names):
            if name.endswith(".pyc"):
                continue
            full = os.path.join(base, name)
            rel = os.path.relpath(full, folder).replace(os.sep, "/")
            if rel == "MANIFEST.json":
                continue
            with open(full, "rb") as handle:
                raw = handle.read()
            files[rel] = {"sha256": hashlib.sha256(raw).hexdigest(), "bytes": len(raw)}
    with open(os.path.join(folder, "MANIFEST.json"), "w", encoding="utf-8", newline="\n") as handle:
        json.dump({"plugin": "flow", "files": files}, handle, indent=2)


def write_file(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def plugin_copy(parent):
    """A complete plugin under parent/flow (see the module text). Returns its path."""
    dest = os.path.join(parent, "flow")
    shutil.copytree(PLUGIN, dest, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
    for folder in FIXTURE_DIRS:
        if os.path.isdir(os.path.join(dest, *folder.split("/"))):
            continue
        for rel, text in FIXTURES.items():
            if rel.startswith(folder + "/"):
                write_file(os.path.join(dest, *rel.split("/")), text)
    for rel in ("templates/ROLES.md", "templates/NAMES.md", "templates/POLICY.default.md"):
        if not os.path.isfile(os.path.join(dest, *rel.split("/"))):
            write_file(os.path.join(dest, *rel.split("/")), FIXTURES[rel])
    meta = os.path.join(dest, ".claude-plugin", "plugin.json")
    if not os.path.isfile(meta):
        write_file(meta, json.dumps({"name": "flow", "version": "2.0.0"}) + "\n")
    rehash(dest)
    return dest


def make_dir_link(link, target):
    """A folder link: a symbolic link, or on Windows a junction when symbolic links need rights. False if neither."""
    try:
        os.symlink(target, link, target_is_directory=True)
        return True
    except (OSError, NotImplementedError):
        pass
    if os.name == "nt":
        proc = subprocess.run(["cmd", "/c", "mklink", "/J", link, target], capture_output=True)
        return proc.returncode == 0 and os.path.isdir(link)
    return False


def find_bash():
    if os.environ.get("AI_SKILLS_BASH") and os.path.isfile(os.environ["AI_SKILLS_BASH"]):
        return os.environ["AI_SKILLS_BASH"]
    if os.name != "nt":
        return shutil.which("bash")
    found = []
    git = shutil.which("git")
    if git:
        base = os.path.dirname(os.path.dirname(os.path.realpath(git)))
        found += [os.path.join(base, "bin", "bash.exe"), os.path.join(base, "usr", "bin", "bash.exe")]
    for folder in (os.environ.get("ProgramFiles", ""), os.environ.get("ProgramW6432", "")):
        if folder:
            found.append(os.path.join(folder, "Git", "bin", "bash.exe"))
    return next((p for p in found if os.path.isfile(p)), None)


class SampleProject(unittest.TestCase):
    """A temporary project with .workflow/workflow.config.json (solo mode, language en)."""

    config = SAMPLE_CONFIG

    def setUp(self):
        need_lib(self)
        self._tmp = tempfile.mkdtemp(prefix="flowtest-sample-")
        self.root = self._tmp
        self.write_config(self.config)

    def tearDown(self):
        shutil.rmtree(self._tmp, ignore_errors=True)

    def path(self, rel):
        return os.path.join(self.root, *rel.split("/"))

    def write(self, rel, text):
        p = self.path(rel)
        write_file(p, text)
        return p

    def write_config(self, data):
        self.write(".workflow/workflow.config.json", json.dumps(data, ensure_ascii=False))

    def config_with(self, **changes):
        data = json.loads(json.dumps(self.config))
        for key, value in changes.items():
            if isinstance(value, dict) and isinstance(data.get(key), dict):
                data[key].update(value)
            else:
                data[key] = value
        self.write_config(data)
        return data

    def transcript(self, tokens, name="t.jsonl", extra=()):
        """A transcript whose last main-chain assistant entry used `tokens` context tokens."""
        lines = [{"type": "user", "message": {"content": "SAMPLE"}},
                 {"type": "assistant", "message": {"usage": {"input_tokens": 10, "cache_read_input_tokens": tokens - 10,
                                                             "cache_creation_input_tokens": 0}}}]
        lines += list(extra)
        return self.write(".sample/" + name, "".join(json.dumps(l) + "\n" for l in lines))

    def hook(self, script, payload, *args, hooks=None):
        """(exit code, stdout text, parsed JSON or None) of one hook run."""
        proc = subprocess.run([sys.executable] + HOOK_FLAGS + [os.path.join(hooks or HOOKS, script)] + list(args) +
                              ["--root", self.root], input=json.dumps(payload).encode("utf-8"),
                              capture_output=True, timeout=60)
        out = proc.stdout.decode("utf-8")
        data = json.loads(out) if out.strip() else None
        return proc.returncode, out, data

    def context_hook(self, tokens, sid="s1", prompt="SAMPLE question about demo"):
        path = self.transcript(tokens)
        return self.hook("flow_context.py", {"hook_event_name": "UserPromptSubmit", "session_id": sid,
                                             "transcript_path": path, "prompt": prompt})


def context(data):
    """additionalContext of a hook JSON (or '')."""
    return ((data or {}).get("hookSpecificOutput") or {}).get("additionalContext", "")
