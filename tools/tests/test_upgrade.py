"""tools/install/upgrade.ps1: finds the version and the install kind of a project and calls the existing scripts.

The scripts it calls are fakes with the same interface (install-i3.ps1, rollback-i3.ps1, install-cli.ps1 and the
setup/install.py of q-kb, q-flow, q-design in a small fake repository): they log every call and write one marker file
when they get -Apply / --apply. The real scripts are tried by hand and by the card gate. Needs PowerShell 7 (pwsh);
skipped without it."""
import json
import os
import shutil
import subprocess
import unittest

import helpers

PWSH = shutil.which("pwsh")
UPGRADE = os.path.join(helpers.TOOLS, "install", "upgrade.ps1")

FAKE_I3 = r"""param([string]$Target, [string]$Source, [string]$Stash, [string]$From, [switch]$Apply)
Add-Content -LiteralPath $env:FAKE_LOG "i3 apply=$([bool]$Apply) from=$From"
if ($env:FAKE_FAIL -eq 'i3' -and $Apply) { exit 3 }
if ($env:FAKE_FAIL -eq 'i3-dry' -and -not $Apply) { exit 1 }
if ($env:FAKE_URLPW) { Write-Output "url https://user:$($env:FAKE_URLPW)@host/kho.git" }
if ($Apply) {
    New-Item -ItemType Directory -Force -Path (Join-Path $Target '.claude') | Out-Null
    Set-Content -LiteralPath (Join-Path $Target '.claude\i3-applied.txt') 'x'
    New-Item -ItemType Directory -Force -Path $Stash | Out-Null
}
exit 0
"""
FAKE_ROLLBACK_I3 = r"""param([string]$Target, [string]$Stash, [switch]$Apply)
Add-Content -LiteralPath $env:FAKE_LOG "rollback-i3 apply=$([bool]$Apply)"
if ($Apply) { Remove-Item -LiteralPath (Join-Path $Target '.claude\i3-applied.txt') -ErrorAction SilentlyContinue }
exit 0
"""
FAKE_CLI = r"""param([switch]$Apply, [switch]$Rollback, [string]$Stash, [string]$ConfigDir, [string]$Source)
Add-Content -LiteralPath $env:FAKE_LOG "cli apply=$([bool]$Apply) rollback=$([bool]$Rollback)"
if ($env:FAKE_FAIL -eq 'cli' -and $Apply -and -not $Rollback) { exit 3 }
if ($env:FAKE_FAIL -eq 'cli1' -and $Apply -and -not $Rollback) { exit 1 }
if ($env:FAKE_FAIL -eq 'cli1-written' -and $Apply -and -not $Rollback) { New-Item -ItemType Directory -Force -Path $Stash | Out-Null; Set-Content -LiteralPath (Join-Path $Stash 'stash.json') '{}'; exit 1 }
if ($Rollback -and $Apply -and (Test-Path -LiteralPath (Join-Path $Stash 'stash.json')) -and ((Get-Content -LiteralPath (Join-Path $Stash 'stash.json') -Raw) -match '"rolled_back"\s*:\s*true')) { exit 3 }
if ($Apply -and $Rollback) { Remove-Item -LiteralPath (Join-Path $ConfigDir 'cli-applied.txt') -ErrorAction SilentlyContinue }
elseif ($Apply) { New-Item -ItemType Directory -Force -Path $ConfigDir | Out-Null; Set-Content -LiteralPath (Join-Path $ConfigDir 'cli-applied.txt') 'x' }
exit 0
"""
FAKE_INSTALL_PY = r'''import argparse, os, sys
ap = argparse.ArgumentParser()
ap.add_argument("--target"); ap.add_argument("--apply", action="store_true")
ap.add_argument("--list-backups", action="store_true"); ap.add_argument("--rollback")
a = ap.parse_args()
plug = os.path.basename(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
state = {"q-kb": ".qkb", "q-flow": ".workflow", "q-design": ".design"}[plug]
base = os.path.join(a.target, state)
def log(text):
    with open(os.environ["FAKE_LOG"], "a", encoding="utf-8") as h:
        h.write(text + "\n")
if a.list_backups:
    folder = os.path.join(base, "backup")
    for n in sorted(os.listdir(folder)) if os.path.isdir(folder) else []:
        print(n)
    sys.exit(0)
if a.rollback:
    log("py %s rollback %s" % (plug, a.rollback))
    open(os.path.join(base, "rolled-back.txt"), "w").write(a.rollback)
    sys.exit(0)
log("py %s apply=%s" % (plug, a.apply))
if a.apply:
    if os.environ.get("FAKE_FAIL") == plug:
        sys.exit(1)
    os.makedirs(os.path.join(base, "backup", "20261216-1000-" + plug), exist_ok=True)
    open(os.path.join(base, "backup", "20261216-1000-" + plug, "backup-manifest.json"), "w").write("{}")
    open(os.path.join(base, "install-record.json"), "w").write('{"schema": 1, "version": "3.1.0"}')
'''


def sh_name(*parts):
    return os.path.join(*parts)


class Upgrade(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not PWSH:
            raise unittest.SkipTest("PowerShell 7 (pwsh) not found")

    def setUp(self):
        self.tmp = helpers.temp_dir(self)
        self.repo = os.path.join(self.tmp, "repo")
        self.proj = os.path.join(self.tmp, "proj")
        self.cfg = os.path.join(self.tmp, "cfg")
        self.stash = os.path.join(self.tmp, "stash")
        self.fakes = os.path.join(self.tmp, "fakes")
        self.log = os.path.join(self.tmp, "calls.log")
        os.makedirs(self.proj)
        os.makedirs(self.cfg)
        open(self.log, "w").close()
        helpers.write(os.path.join(self.repo, ".claude-plugin", "marketplace.json"), json.dumps({"name": "qkit", "plugins": []}))
        helpers.write(os.path.join(self.repo, "plugins", "q-core", ".claude-plugin", "plugin.json"),
                      json.dumps({"name": "q-core", "version": "3.1.0"}))
        for plugin in ("q-kb", "q-flow", "q-design"):
            helpers.write(os.path.join(self.repo, "plugins", plugin, "setup", "install.py"), FAKE_INSTALL_PY)
        helpers.write(os.path.join(self.fakes, "install-i3.ps1"), FAKE_I3)
        helpers.write(os.path.join(self.fakes, "rollback-i3.ps1"), FAKE_ROLLBACK_I3)
        helpers.write(os.path.join(self.fakes, "install-cli.ps1"), FAKE_CLI)

    # -- project builders
    def settings(self, data):
        helpers.write(os.path.join(self.proj, ".claude", "settings.json"), json.dumps(data))

    def script_install(self, version, market="qkit", with_state_file=True):
        rel = ".claude/ai-skills/v%s" % version
        folder = os.path.join(self.proj, *rel.split("/"))
        if with_state_file:
            helpers.write(os.path.join(folder, "qkit-install.json"), json.dumps({"version": version}))
        else:
            helpers.write(os.path.join(folder, ".claude-plugin", "marketplace.json"),
                          json.dumps({"name": market, "metadata": {"version": version}, "plugins": []}))
        self.settings({"extraKnownMarketplaces": {market: {"source": {"source": "directory", "path": folder}}},
                       "enabledPlugins": {"q-core@" + market: True}})

    def folder_install(self, plugin, version):
        state = {"q-kb": ".qkb", "q-flow": ".workflow", "q-design": ".design"}[plugin]
        helpers.write(os.path.join(self.proj, state, "install-record.json"), json.dumps({"schema": 1, "version": version}))

    def cli_install(self, version, market="ai-skills"):
        helpers.write(os.path.join(self.cfg, "plugins", "installed_plugins.json"), json.dumps(
            {"version": 2, "plugins": {"kb@" + market: [{"scope": "user", "version": version, "installPath": "x"}]}}))

    def known_marketplaces(self, name, path):
        helpers.write(os.path.join(self.cfg, "plugins", "known_marketplaces.json"), json.dumps(
            {name: {"source": {"source": "directory", "path": path}, "installLocation": path}}))

    def cli_project_entries(self, market, version, names=("kb", "flow")):
        """installed_plugins.json as `claude plugin install <pkg>@<market> --scope project` leaves it (README section 5)."""
        helpers.write(os.path.join(self.cfg, "plugins", "installed_plugins.json"), json.dumps(
            {"version": 2, "plugins": {"%s@%s" % (n, market): [{"scope": "project", "version": version, "installPath": "x",
                                                               "projectPath": self.proj}] for n in names}}))

    # -- run
    def run_up(self, *args, fail=None, stash=None, extra_env=None):
        env = dict(os.environ, FAKE_LOG=self.log)
        env.update(extra_env or {})
        env.pop("CLAUDE_CONFIG_DIR", None)
        if fail:
            env["FAKE_FAIL"] = fail
        else:
            env.pop("FAKE_FAIL", None)
        argv = [PWSH, "-NoProfile", "-File", UPGRADE, "-Target", self.proj, "-Source", self.repo, "-Stash", stash or self.stash,
                "-ConfigDir", self.cfg, "-ScriptDir", self.fakes, "-Python", "python"] + list(args)
        proc = subprocess.run(argv, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
        return proc.returncode, proc.stdout.decode("utf-8", errors="replace")

    def calls(self):
        with open(self.log, encoding="utf-8") as handle:
            return [line.strip() for line in handle if line.strip()]

    def exists(self, *parts):
        return os.path.exists(os.path.join(*parts))

    def last_line(self, out):
        return [line for line in out.splitlines() if line.strip()][-1]

    # -- tests
    def test_dry_run_script_301_writes_nothing(self):
        self.script_install("3.0.1")
        code, out = self.run_up()
        self.assertEqual(code, 0, out)
        self.assertIn("KET QUA: DRYRUN OK", self.last_line(out))
        self.assertEqual(self.calls(), ["i3 apply=False from=3.0.1"])
        self.assertFalse(self.exists(self.proj, ".claude", "i3-applied.txt"))
        self.assertFalse(self.exists(self.stash), "a dry run leaves no stash")

    def test_apply_script_old_alias_marketplace_240(self):
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)    # 2.x: marketplace.json only
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        self.assertIn("KET QUA: NANG OK 3.1.0", self.last_line(out))
        self.assertEqual(self.calls(), ["i3 apply=False from=2.4.0", "i3 apply=True from=2.4.0"])
        self.assertTrue(self.exists(self.proj, ".claude", "i3-applied.txt"))
        state = json.load(open(os.path.join(self.stash, "upgrade-state.json"), encoding="utf-8"))
        self.assertEqual([s["kind"] for s in state["steps"]], ["script"])

    def test_script_install_every_2x_version_accepted_and_older_refused(self):
        for version in ("2.1.0", "2.2.0", "2.2.1", "2.3.0", "2.3.1"):
            open(self.log, "w").close()
            self.script_install(version, with_state_file=False)
            code, out = self.run_up()
            self.assertEqual(code, 0, "%s: %s" % (version, out))
            self.assertEqual(self.calls(), ["i3 apply=False from=" + version], version)
        open(self.log, "w").close()
        self.script_install("2.0.1", with_state_file=False)      # older than 2.1.0: not taken
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 1, out)
        self.assertEqual(self.calls(), [])
        self.assertIn("KET QUA: exit 1", self.last_line(out))

    def test_folder_install_every_version_from_210(self):
        for version in ("2.1.0", "2.2.0", "2.2.1", "2.3.0", "3.0.1"):
            open(self.log, "w").close()
            self.folder_install("q-kb", version)
            code, out = self.run_up()
            self.assertEqual(code, 0, "%s: %s" % (version, out))
            self.assertEqual(self.calls(), ["py q-kb apply=False"], version)

    def test_folder_apply_records_stamp_and_rollback_uses_it(self):
        self.folder_install("q-kb", "2.2.1")
        self.folder_install("q-flow", "3.0.1")
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        for plugin, state in (("q-kb", ".qkb"), ("q-flow", ".workflow")):
            rec = json.load(open(os.path.join(self.proj, state, "install-record.json")))
            self.assertEqual(rec["version"], "3.1.0")
        steps = json.load(open(os.path.join(self.stash, "upgrade-state.json"), encoding="utf-8"))["steps"]
        self.assertEqual([(s["plugin"], s["stamp"]) for s in steps],
                         [("q-kb", "20261216-1000-q-kb"), ("q-flow", "20261216-1000-q-flow")])
        open(self.log, "w").close()
        code, out = self.run_up("-Rollback")                       # dry run: nothing runs
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), [])
        self.assertIn("KET QUA: DRYRUN OK", self.last_line(out))
        code, out = self.run_up("-Rollback", "-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), ["py q-flow rollback 20261216-1000-q-flow", "py q-kb rollback 20261216-1000-q-kb"])
        self.assertIn("KET QUA: ROLLBACK OK", self.last_line(out))

    def test_cli_install_detected_from_installed_plugins(self):
        self.cli_install("2.4.0")
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), ["cli apply=False rollback=False", "cli apply=True rollback=False"])
        self.assertTrue(self.exists(self.cfg, "cli-applied.txt"))

    def test_cli_other_project_not_touched(self):
        helpers.write(os.path.join(self.cfg, "plugins", "installed_plugins.json"), json.dumps(
            {"version": 2, "plugins": {"kb@qkit": [{"scope": "project", "version": "3.0.1", "projectPath": os.path.join(self.tmp, "other")}]}}))
        code, out = self.run_up()
        self.assertEqual(code, 1, out)                               # nothing found for this project
        self.assertEqual(self.calls(), [])

    def test_three_kinds_run_in_order_and_roll_back_together(self):
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        self.folder_install("q-kb", "2.4.0")
        self.cli_install("3.0.1", market="qkit")                     # other marketplace than the script one: its own cli step
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), [
            "i3 apply=False from=2.4.0", "py q-kb apply=False", "cli apply=False rollback=False",
            "i3 apply=True from=2.4.0", "py q-kb apply=True", "cli apply=True rollback=False"])
        open(self.log, "w").close()
        code, out = self.run_up("-Rollback", "-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), ["cli apply=True rollback=True", "py q-kb rollback 20261216-1000-q-kb",
                                        "rollback-i3 apply=True"])
        self.assertFalse(self.exists(self.cfg, "cli-applied.txt"))
        self.assertFalse(self.exists(self.proj, ".claude", "i3-applied.txt"))

    def test_failure_in_the_middle_stops_and_prints_rollback(self):
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        self.folder_install("q-kb", "2.4.0")
        self.cli_install("3.0.1", market="qkit")
        code, out = self.run_up("-Apply", fail="q-kb")
        self.assertEqual(code, 3, out)
        self.assertIn("-Rollback -Apply", out)
        self.assertIn("KET QUA: exit 3", self.last_line(out))
        self.assertNotIn("cli apply=True", self.calls(), "stops at the failed step")
        self.assertTrue(self.exists(self.proj, ".claude", "i3-applied.txt"))
        open(self.log, "w").close()
        code, out = self.run_up("-Rollback", "-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), ["rollback-i3 apply=True"], "q-kb wrote nothing (no stamp), the cli step never ran")
        self.assertFalse(self.exists(self.proj, ".claude", "i3-applied.txt"))

    def test_first_step_failure_with_exit_3_is_exit_3(self):
        self.script_install("3.0.1")
        code, out = self.run_up("-Apply", fail="i3")
        self.assertEqual(code, 3, out)

    # -- B-1 (FIX-QA): section 5 of tools/install/README.md leaves CLI packages that belong to the script install
    def section5_project(self, version="2.4.0", market="ai-skills", with_state_file=False):
        self.script_install(version, market=market, with_state_file=with_state_file)
        folder = os.path.join(self.proj, ".claude", "ai-skills", "v" + version)
        self.known_marketplaces(market, folder)
        self.cli_project_entries(market, version, names=("q-kb", "q-flow") if version.startswith("3.") else ("kb", "flow"))
        return folder

    def test_section5_cli_packages_of_script_install_add_no_cli_step(self):
        self.section5_project("2.4.0")
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), ["i3 apply=False from=2.4.0", "i3 apply=True from=2.4.0"], "install-cli would refuse and stop the whole upgrade")
        state = json.load(open(os.path.join(self.stash, "upgrade-state.json"), encoding="utf-8"))
        self.assertEqual([s["kind"] for s in state["steps"]], ["script"])
        self.assertIn("KET QUA: NANG OK 3.1.0", self.last_line(out))

    def test_section5_commands_printed_after_apply_and_after_rollback(self):
        folder = self.section5_project("2.4.0")
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        new_dir = os.path.join(self.proj, ".claude", "qkit", "v3.1.0")
        self.assertIn("claude plugin marketplace add '%s' --scope project" % new_dir, out)
        self.assertIn("claude plugin install q-kb@qkit --scope project", out)
        self.assertIn("claude plugin install q-flow@qkit --scope project", out)
        self.assertIn("claude plugin install q-core@qkit --scope project", out, "2.x has no q-core: it is installed too")
        code, out = self.run_up("-Rollback", "-Apply")
        self.assertEqual(code, 0, out)
        self.assertIn("claude plugin marketplace add '%s' --scope project" % folder, out)
        self.assertIn("kb@ai-skills", out)

    def test_section5_from_301_prints_update_not_install(self):
        self.section5_project("3.0.1", market="qkit", with_state_file=True)
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        self.assertIn("claude plugin update q-kb@qkit --scope project", out)

    def test_cli_package_from_another_marketplace_still_gets_its_cli_step(self):
        self.section5_project("2.4.0")
        helpers.write(os.path.join(self.cfg, "plugins", "installed_plugins.json"), json.dumps({"version": 2, "plugins": {
            "kb@ai-skills": [{"scope": "project", "version": "2.4.0", "installPath": "x", "projectPath": self.proj}],
            "q-write@qkit": [{"scope": "user", "version": "3.0.1", "installPath": "y"}]}}))
        helpers.write(os.path.join(self.cfg, "plugins", "known_marketplaces.json"), json.dumps({
            "ai-skills": {"source": {"source": "directory", "path": os.path.join(self.proj, ".claude", "ai-skills", "v2.4.0")}},
            "qkit": {"source": {"source": "git", "url": "https://example.invalid/q/kit.git"}}}))
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), ["i3 apply=False from=2.4.0", "cli apply=False rollback=False",
                                        "i3 apply=True from=2.4.0", "cli apply=True rollback=False"])

    def test_marketplace_in_the_script_folder_of_another_project_stops(self):
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        other = os.path.join(self.tmp, "other", ".claude", "ai-skills", "v2.4.0")
        self.known_marketplaces("ai-skills", other)
        helpers.write(os.path.join(self.cfg, "plugins", "installed_plugins.json"), json.dumps({"version": 2, "plugins": {
            "kb@ai-skills": [{"scope": "user", "version": "2.4.0", "installPath": "x"}]}}))
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 1, out)
        self.assertEqual(self.calls(), [], "nothing is called, nothing is written")
        self.assertIn("du an khac", out)
        self.assertFalse(self.exists(self.stash))

    # -- FIX-QA 3..6 (upgrade.ps1 part)
    def test_cli_step_exit1_after_install_cli_started_keeps_written(self):
        # B-3: install-cli wrote <Stash>\cli\stash.json before its first CLI command, then exited 1: it DID write; rollback must run it
        self.cli_install("2.4.0")
        code, out = self.run_up("-Apply", fail="cli1-written")
        self.assertEqual(code, 3, out)
        open(self.log, "w").close()
        code, out = self.run_up("-Rollback", "-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), ["cli apply=True rollback=True"], "the cli step is rolled back")

    def test_cli_step_exit1_before_anything_written_is_skipped_by_rollback(self):
        self.cli_install("2.4.0")
        code, out = self.run_up("-Apply", fail="cli1")
        self.assertEqual(code, 3, out)
        open(self.log, "w").close()
        code, out = self.run_up("-Rollback", "-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), [], "no stash.json: nothing was written, nothing to roll back")

    def test_rerun_after_failed_upgrade_is_not_reported_as_done(self):
        # B-4: a run that failed in the middle is not "DA O BAN" even when the project already reads 3.1.0
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        self.cli_install("3.0.1", market="qkit")
        code, out = self.run_up("-Apply", fail="cli")
        self.assertEqual(code, 3, out)
        self.script_install("3.1.0")
        helpers.write(os.path.join(self.cfg, "plugins", "installed_plugins.json"), json.dumps(
            {"version": 2, "plugins": {"q-kb@qkit": [{"scope": "user", "version": "3.1.0", "installPath": "x"}]}}))
        open(self.log, "w").close()
        for extra in ((), ("-Apply",)):
            code, out = self.run_up(*extra)
            self.assertEqual(code, 1, out)
            self.assertNotIn("DA O BAN", out)
            self.assertIn("-Rollback -Apply", out)
            self.assertEqual(self.calls(), [], "nothing is run")

    def test_completed_upgrade_then_rerun_is_done_and_rolled_back_flag_is_kept(self):
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        state = json.load(open(os.path.join(self.stash, "upgrade-state.json"), encoding="utf-8"))
        self.assertTrue(state["completed"])
        self.assertFalse(state["rolled_back"])
        self.script_install("3.1.0")
        code, out = self.run_up()
        self.assertEqual(code, 0, out)
        self.assertIn("DA O BAN 3.1.0", out)
        code, out = self.run_up("-Rollback", "-Apply")
        self.assertEqual(code, 0, out)
        state = json.load(open(os.path.join(self.stash, "upgrade-state.json"), encoding="utf-8"))
        self.assertTrue(state["rolled_back"])

    def test_old_state_without_the_keys_counts_as_completed(self):
        self.script_install("3.1.0")
        helpers.write(os.path.join(self.stash, "upgrade-state.json"), json.dumps(
            {"schema": 1, "target": self.proj, "steps": [{"n": 1, "kind": "script", "written": True}]}))
        code, out = self.run_up()
        self.assertEqual(code, 0, out)
        self.assertIn("DA O BAN 3.1.0", out)

    def test_script_step_prints_section5_commands_for_enabled_packages(self):
        # B-5: no CLI packages at all, only enabledPlugins: the commands are still printed (apply and rollback)
        self.script_install("3.0.1", market="qkit")
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        new_dir = os.path.join(self.proj, ".claude", "qkit", "v3.1.0")
        self.assertIn("claude plugin marketplace add '%s' --scope project" % new_dir, out)
        self.assertIn("claude plugin install q-core@qkit --scope project", out, "enabled but not installed by the CLI: install, update would fail")
        self.assertNotIn("claude plugin update", out)
        code, out = self.run_up("-Rollback", "-Apply")
        self.assertEqual(code, 0, out)
        self.assertIn("claude plugin marketplace add", out)

    def test_apply_warns_about_secrets_in_the_stash(self):
        # B-6
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"CANH BAO: thu muc sao luu .* khoa / token")

    def test_stash_inside_a_git_repository_warns(self):
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        os.makedirs(os.path.join(self.tmp, ".git"))
        code, out = self.run_up()
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"CANH BAO: thu muc sao luu .* kho git")

    def test_token_in_a_git_url_is_not_echoed(self):
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        code, out = self.run_up("-Apply", extra_env={"FAKE_URLPW": "pw-marker-42"})
        self.assertEqual(code, 0, out)
        self.assertNotIn("pw-marker-42", out)
        self.assertIn("***@host", out)

    def test_two_script_projects_known_marketplace_points_at_the_other_one(self):
        # B-1b: project A and B both did section 5; the machine-wide registry names `qkit` / `ai-skills` point at B (added last)
        self.script_install("3.0.1", market="qkit")
        other = os.path.join(self.tmp, "b", ".claude", "ai-skills", "v3.0.1")
        self.known_marketplaces("qkit", other)
        helpers.write(os.path.join(self.cfg, "plugins", "installed_plugins.json"), json.dumps({"version": 2, "plugins": {
            "q-kb@qkit": [{"scope": "project", "version": "3.0.1", "installPath": "x", "projectPath": self.proj},
                          {"scope": "project", "version": "3.0.1", "installPath": "y", "projectPath": os.path.join(self.tmp, "b")}]}}))
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), ["i3 apply=False from=3.0.1", "i3 apply=True from=3.0.1"], "A is a script project: no cli step")

    def test_user_scope_package_of_another_project_names_the_way_out(self):
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        other = os.path.join(self.tmp, "other", ".claude", "ai-skills", "v2.4.0")
        self.known_marketplaces("ai-skills", other)
        helpers.write(os.path.join(self.cfg, "plugins", "installed_plugins.json"), json.dumps({"version": 2, "plugins": {
            "kb@ai-skills": [{"scope": "user", "version": "2.4.0", "installPath": "x"}]}}))
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 1, out)
        self.assertIn("marketplace add '%s' --scope project" % os.path.join(self.proj, ".claude", "ai-skills", "v2.4.0"), out)

    def test_hints_never_contain_an_empty_path(self):
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        code, out2 = self.run_up("-Rollback", "-Apply")
        self.assertNotIn("add ''", out + out2)

    def test_failed_cli_step_with_nothing_installed_yet_still_prints_rollback_on_rerun(self):
        # N-0 (B-4 leftover): the cli step failed before any package could be installed again: rerun must not say "no Q Kit, add -Fresh"
        self.cli_install("2.4.0")
        code, out = self.run_up("-Apply", fail="cli")
        self.assertEqual(code, 3, out)
        os.remove(os.path.join(self.cfg, "plugins", "installed_plugins.json"))      # the failed run removed the old packages
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 1, out)
        self.assertIn("-Rollback -Apply", out)
        self.assertNotIn("-Fresh", out)

    def test_rollback_skips_a_cli_step_that_install_cli_already_rolled_back(self):
        # N-1: the user ran install-cli's own rollback command first: upgrade -Rollback must go on with the other steps
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        self.cli_install("3.0.1", market="qkit")
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        helpers.write(os.path.join(self.stash, "cli", "stash.json"), json.dumps({"completed": True, "rolled_back": True}))
        open(self.log, "w").close()
        code, out = self.run_up("-Rollback", "-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), ["rollback-i3 apply=True"])
        self.assertIn("da tra lai", out)

    def test_section5_commands_skip_disabled_packages_and_disable_installed_ones(self):
        # N-2: `plugin install` would switch a disabled package on
        self.script_install("3.0.1", market="qkit")
        sj = os.path.join(self.proj, ".claude", "settings.json")
        data = json.load(open(sj, encoding="utf-8"))
        data["enabledPlugins"] = {"q-core@qkit": True, "q-kb@qkit": False}
        helpers.write(sj, json.dumps(data))
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        self.assertIn("claude plugin install q-core@qkit --scope project", out)
        self.assertNotIn("q-kb@qkit", out, "disabled and not installed by the CLI: not printed")

    def test_section5_from_2x_installed_but_disabled_package_gets_disable_after_install(self):
        self.section5_project("2.4.0")
        sj = os.path.join(self.proj, ".claude", "settings.json")
        data = json.load(open(sj, encoding="utf-8"))
        data["enabledPlugins"] = {"kb@ai-skills": False, "flow@ai-skills": True}
        helpers.write(sj, json.dumps(data))
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        lines = [l.strip() for l in out.splitlines() if l.strip().startswith("claude plugin")]
        self.assertIn("claude plugin install q-kb@qkit --scope project", lines)
        self.assertIn("claude plugin disable q-kb@qkit --scope project", lines)
        self.assertLess(lines.index("claude plugin install q-kb@qkit --scope project"), lines.index("claude plugin disable q-kb@qkit --scope project"))
        self.assertNotIn("claude plugin disable q-flow@qkit --scope project", lines)

    def test_rollback_command_carries_config_dir_and_the_target_of_the_state(self):
        # lenh 14: -ConfigDir given by the user is printed back; 2d uses the target recorded in the state
        self.cli_install("2.4.0")
        code, out = self.run_up("-Apply", fail="cli")
        self.assertEqual(code, 3, out)
        self.assertIn('-ConfigDir "%s"' % self.cfg, out)
        os.remove(os.path.join(self.cfg, "plugins", "installed_plugins.json"))
        state_path = os.path.join(self.stash, "upgrade-state.json")
        state = json.load(open(state_path, encoding="utf-8"))
        state["target"] = self.proj
        helpers.write(state_path, json.dumps(state))
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 1, out)
        self.assertIn('-Target "%s"' % self.proj, out)
        self.assertIn('-ConfigDir "%s"' % self.cfg, out)

    def test_section5_from_2x_with_only_disabled_keys_still_installs_q_core(self):
        self.script_install("2.4.0", market="ai-skills", with_state_file=False)
        sj = os.path.join(self.proj, ".claude", "settings.json")
        data = json.load(open(sj, encoding="utf-8"))
        data["enabledPlugins"] = {"kb@ai-skills": False}
        helpers.write(sj, json.dumps(data))
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        self.assertIn("claude plugin install q-core@qkit --scope project", out)
        self.assertNotIn("q-kb@qkit", out)

    def test_dry_run_failure_stops_before_any_write(self):
        self.script_install("3.0.1")
        self.folder_install("q-kb", "2.4.0")
        code, out = self.run_up("-Apply", fail="i3-dry")
        self.assertEqual(code, 1, out)
        self.assertEqual(self.calls(), ["i3 apply=False from=3.0.1"])
        self.assertFalse(self.exists(self.stash))
        self.assertFalse(self.exists(self.proj, ".qkb", "backup"))

    # -- refusals: nothing is written and no installer is called
    def refused(self, build, *args):
        build()
        code, out = self.run_up(*args)
        self.assertEqual(code, 1, out)
        self.assertEqual(self.calls(), [], out)
        self.assertIn("KET QUA: exit 1 (khong ghi gi)", self.last_line(out))
        self.assertFalse(self.exists(self.stash))
        return out

    def test_refuses_unsupported_versions(self):
        for version in ("3.0.0", "2.0.1", "2.5.0", "1.9.0"):
            self.refused(lambda v=version: self.folder_install("q-kb", v), "-Apply")

    def test_refuses_version_that_cannot_be_read(self):
        self.refused(lambda: self.folder_install("q-kb", "banana"), "-Apply")
        shutil.rmtree(os.path.join(self.proj, ".qkb"))
        # marketplace folder without any version file
        folder = os.path.join(self.proj, ".claude", "ai-skills", "v2.4.0")
        os.makedirs(folder)
        self.settings({"extraKnownMarketplaces": {"qkit": {"source": {"source": "directory", "path": folder}}}})
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 1, out)
        self.assertEqual(self.calls(), [])

    def test_refuses_newer_than_repo(self):
        self.refused(lambda: self.folder_install("q-kb", "3.2.0"), "-Apply")

    def test_refuses_when_nothing_is_recognised(self):
        out = self.refused(lambda: None, "-Apply")
        self.assertIn("-Fresh", out)

    def test_refuses_old_traces_without_a_kind(self):
        os.makedirs(os.path.join(self.proj, ".webdesign"))            # version 1 state folder
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 1, out)
        self.assertEqual(self.calls(), [])

    def test_refuses_broken_settings_json(self):
        helpers.write(os.path.join(self.proj, ".claude", "settings.json"), "{ not json")
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 1, out)
        self.assertEqual(self.calls(), [])

    def test_refuses_wrong_source(self):
        helpers.write(os.path.join(self.repo, ".claude-plugin", "marketplace.json"), json.dumps({"name": "other"}))
        self.folder_install("q-kb", "2.4.0")
        code, out = self.run_up()
        self.assertEqual(code, 1, out)
        self.assertEqual(self.calls(), [])

    def test_existing_stash_refused_on_apply(self):
        self.folder_install("q-kb", "2.4.0")
        helpers.write(os.path.join(self.stash, "upgrade-state.json"), "{}")
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 1, out)
        self.assertEqual(self.calls(), [])

    def test_stash_inside_project_refused(self):
        self.folder_install("q-kb", "2.4.0")
        code, out = self.run_up("-Apply", stash=os.path.join(self.proj, "stash"))
        self.assertEqual(code, 1, out)
        self.assertIn("khong duoc nam trong du an", out)
        self.assertEqual(self.calls(), [])
        self.assertFalse(self.exists(self.proj, "stash"))

    # -- already current, fresh
    def test_already_current_does_nothing(self):
        self.folder_install("q-kb", "3.1.0")
        code, out = self.run_up("-Apply")
        self.assertEqual(code, 0, out)
        self.assertIn("KET QUA: DA O BAN 3.1.0", self.last_line(out))
        self.assertEqual(self.calls(), [])

    def test_fresh_calls_install_i3_fresh(self):
        code, out = self.run_up("-Fresh", "-Apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.calls(), ["i3 apply=False from=fresh", "i3 apply=True from=fresh"])

    def test_fresh_refused_when_a_kind_is_found(self):
        self.folder_install("q-kb", "2.4.0")
        code, out = self.run_up("-Fresh")
        self.assertEqual(code, 1, out)
        self.assertEqual(self.calls(), [])

    def test_rollback_without_record_refused(self):
        code, out = self.run_up("-Rollback", "-Apply")
        self.assertEqual(code, 1, out)
        self.assertEqual(self.calls(), [])


if __name__ == "__main__":
    unittest.main()
