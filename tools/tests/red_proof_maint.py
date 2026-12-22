#!/usr/bin/env python3
"""red_proof_maint.py - red proof of the maintenance checks: break each check on purpose in a copy of the repository
and show that its tests then fail; the unbroken copy passes.

Run: python -I -B tools/tests/red_proof_maint.py
Prints one line per mutant ("caught" or "MISSED") and "red proof: OK (n/n caught)" (exit 0) or
"red proof: FAIL" (exit 1). Nothing in the repository is changed: every mutant runs in its own temporary copy.
"""
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
IGNORE = shutil.ignore_patterns("__pycache__", "*.pyc", ".git", "target")     # target: cargo build output

# (name, file, text, replacement, test file)
MUTANTS = [
    ("version-ignores-bundle", "tools/version_check.py", "elif bundle and pj != bundle:", "elif False:",
     "test_maint_checks.py"),
    ("version-allows-entry-version", "tools/version_check.py", 'if isinstance(entry, dict) and "version" in entry:',
     "if False:", "test_maint_checks.py"),
    ("refs-skips-install-folders", "tools/refs_check.py", "for prefix, owner, sources in INSTALLED:",
     "for prefix, owner, sources in ():", "test_maint_checks.py"),
    ("refs-skips-subcommands", "tools/refs_check.py", "if subs is not None and word not in subs:", "if False:",
     "test_maint_checks.py"),
    ("refs-skips-missing-file", "tools/refs_check.py", "            if not os.path.exists(target):\n                rep",
     "            if False:\n                rep", "test_maint_checks.py"),
    ("readme-ignores-count", "tools/readme_check.py", "if n is not None and n >= 2 and n != len(names):", "if False:",
     "test_maint_checks.py"),
    ("readme-never-strict", "tools/readme_check.py", "say = rep.error if strict else rep.warn", "say = rep.warn",
     "test_maint_checks.py"),
    ("readme-ignores-version", "tools/readme_check.py", "if version and m.group(3) != version:", "if False:",
     "test_maint_checks.py"),
    ("readme-size-off", "tools/readme_check.py", "if cap and len(doc.data) > cap:", "if False:",
     "test_readme_check.py"),
    ("readme-pair-off", "tools/readme_check.py", "if cv != ce:", "if False:", "test_readme_check.py"),
    ("readme-spec-off", "tools/readme_check.py", 'if ext in (".svg", ".png") and spec_for(path) is None:',
     "if False:", "test_readme_check.py"),
    ("readme-sections-off", "tools/readme_check.py", "if strip_vs(icon) not in have:", "if False:",
     "test_readme_check.py"),
    ("readme-icons-off", "tools/readme_check.py", "if unknown:", "if False:", "test_readme_check.py"),
    ("readme-head-version-off", "tools/readme_check.py", "if expected and m.group(2) != expected:", "if False:",
     "test_readme_check.py"),
    ("readme-level-ignored", "tools/readme_check.py",
     'error = self.level[key] == "error" or (self.strict and key not in STRICT_KEEPS)',
     "error = self.strict and key not in STRICT_KEEPS", "test_readme_check.py"),
    ("readme-strict-raises-skill-size", "tools/readme_check.py", 'STRICT_KEEPS = ("skill_size",)', "STRICT_KEEPS = ()",
     "test_readme_check.py"),
    ("readme-icon-missing-in-budget", "tools/budget.json", '"\U0001f512", "\u26a0\ufe0f"]', '"\U0001f512"]',
     "test_readme_check.py"),
    ("tag-ignores-bundle", "tools/tag_check.py", "        if m.group(1) != bundle:", "        if False:",
     "test_maint_checks.py"),
    ("tag-require-off", "tools/tag_check.py", "if not found and require:", "if False:", "test_maint_checks.py"),
    ("check-release-no-flags", "tools/check.py",
     'RELEASE_ARGS = {"readme": ["--strict"], "rules": ["--strict"], "tag": ["--require"]}',
     "RELEASE_ARGS = {}", "test_maint_checks.py"),
    ("sync-only-ignored", "tools/sync_shared.py", '        if only and item["src"] not in only:\n            continue\n'
     "        for plugin", "        for plugin", "test_maint_checks.py"),
    ("doctor-version-not-compared", "shared/aiskills/doctor.py", "elif old < new:", "elif False:",
     "test_doctor_shared.py"),
    ("doctor-stale-copy-missed", "shared/aiskills/doctor.py", "elif sha not in known:", "elif False:",
     "test_doctor_shared.py"),
    ("doctor-missing-files-missed", "shared/aiskills/doctor.py", "if missing:\n", "if False:\n",
     "test_doctor_shared.py"),
    ("doctor-couplings-off", "shared/aiskills/doctor.py", 'if on is True and name in plugins:', "if False:",
     "test_doctor_shared.py"),
    ("doctor-dup-redirect-as-old", "shared/aiskills/doctor.py", "        if is_redirect(md):\n",
     "        if False:\n", "test_doctor_shared.py"),
    ("doctor-dup-old-skill-as-redirect", "shared/aiskills/doctor.py", "        if is_redirect(md):\n",
     "        if True:\n", "test_upgrade_paths.py"),
    ("eol-ignores-cr", "tools/eol_check.py", '        if b"\\r" in data:\n', "        if False:\n",
     "test_maint_checks.py"),
    ("rules-never-strict", "tools/rules_check.py", "say = rep.error if strict else rep.warn", "say = rep.warn",
     "test_maint_checks.py"),
    ("version-ignores-root-changelog", "tools/version_check.py",
     "    elif bundle and repo_lib.changelog_version(root_cl) != bundle:\n", "    elif False:\n",
     "test_maint_checks.py"),
    ("migrate-report-forgets-plugin", "plugins/q-write/setup/migrate.py",
     '    if mrec.get("route") == "plugin":\n', "    if False:\n", "test_migrate.py"),
    ("doctor-dup-d2-missed", "shared/aiskills/doctor.py", "        if folders:\n", "        if False:\n",
     "test_doctor_shared.py"),
    ("doctor-dup-d3-substring", "shared/aiskills/doctor.py",
     '    return re.search(r"(?<![A-Za-z0-9_.-])" + re.escape(name) + r"(?![A-Za-z0-9_])", command) is not None',
     "    return name in command", "test_doctor_shared.py"),
    ("doctor-dup-d4-missed", "shared/aiskills/doctor.py", "        for script in info.get(\"hooks\") or []:\n",
     "        for script in []:\n", "test_doctor_shared.py"),
    ("package-zip-without-licence", "tools/package.py", 'extra = {"LICENSE": handle.read()}', "extra = None",
     "test_package.py"),
    ("package-bundle-old-name", "tools/package.py", 'jobs.append(("qkit-v%s" % (versions[0] if versions else "0")',
     'jobs.append(("ai-skills-v%s" % (versions[0] if versions else "0")', "test_package.py"),
    ("package-portable-old-name", "tools/package.py", 'bundle = ("qkit-v%s-portable" % versions[0]',
     'bundle = ("ai-skills-v%s-portable" % versions[0]', "test_package_portable.py"),
    ("upgrade-accepts-unknown-version", "tools/install/upgrade.ps1", "elseif ($v -notin $Supported) {",
     "elseif ($false) {", "test_upgrade.py"),
    ("upgrade-unrecognised-goes-on", "tools/install/upgrade.ps1",
     "    if (-not $Fresh) { Stop-Up 1 @('khong thay Q Kit", "    if ($false) { Stop-Up 1 @('khong thay Q Kit", "test_upgrade.py"),
    ("upgrade-dry-run-writes", "tools/install/upgrade.ps1", "    $code = Invoke-Step $s $false", "    $code = Invoke-Step $s $true",
     "test_upgrade.py"),
    ("rollback-loses-user-changes", "shared/aiskills/installer_core.py",
     'done = _keep_changed(target, package, stamp, manifest["entries"])', "done = []", "test_installer_core.py"),
    ("rollback-replaces-kept-copy", "shared/aiskills/installer_core.py", "new = not os.path.lexists(copy)", "new = True",
     "test_installer_core.py"),
    ("rollback-copy-not-checked", "shared/aiskills/installer_core.py",
     "if os.path.isfile(copy) and read_bytes(copy) == data:", "if os.path.isfile(copy):", "test_installer_core.py"),
    ("upgrade-rollback-not-reversed", "tools/install/upgrade.ps1", "Sort-Object { [int]$_.n } -Descending",
     "Sort-Object { [int]$_.n }", "test_upgrade.py"),
    ("upgrade-failure-continues", "tools/install/upgrade.ps1", '(loi giua chung o buoc $($s.n))"\n        exit 3',
     '(loi giua chung o buoc $($s.n))"\n        continue', "test_upgrade.py"),
    ("upgrade-existing-stash-ignored", "tools/install/upgrade.ps1", "if ($Apply -and (Test-Path -LiteralPath $stateFile)) {",
     "if ($false -and (Test-Path -LiteralPath $stateFile)) {", "test_upgrade.py"),
    ("upgrade-stash-inside-project", "tools/install/upgrade.ps1", "if ($Stash.StartsWith($Target + '\\',",
     "if ($false -and $Stash.StartsWith($Target + '\\',", "test_upgrade.py"),
    ("readme-bundle-name-old", "tools/readme_check.py",
     'versioned = re.compile(r"(?<![\\w.-])(qkit|%s)(--?)v(%s)" % ("|".join(map(re.escape, names)), SEMVER))',
     'versioned = re.compile(r"(?<![\\w.-])(ai-skills|%s)(--?)v(%s)" % ("|".join(map(re.escape, names)), SEMVER))',
     "test_maint_checks.py"),
    ("install-all-runs-plugin-only", "tools/portable/install_all.py", 'PLUGIN_ONLY = ("code", "review")',
     "PLUGIN_ONLY = ()", "test_install_all.py"),
]


def copy():
    base = tempfile.mkdtemp(prefix="aiskills-red-")
    dest = os.path.join(base, "repo")
    shutil.copytree(ROOT, dest, ignore=IGNORE)
    return base, dest


def run_test(repo, test_file):
    env = dict(os.environ, PYTHONUTF8="1", PYTHONIOENCODING="utf-8", PYTHONDONTWRITEBYTECODE="1")
    proc = subprocess.run([sys.executable, "-I", "-B", "-m", "unittest", "discover", "-s",
                           os.path.join(repo, "tools", "tests"), "-p", test_file], cwd=repo, env=env,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=900)
    return proc.returncode


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    failed = 0
    base, repo = copy()
    try:
        for test_file in sorted(set(m[4] for m in MUTANTS)):
            code = run_test(repo, test_file)
            print("%-30s %s" % ("baseline " + test_file, "green" if code == 0 else "RED (the real code fails)"))
            failed += code != 0
    finally:
        shutil.rmtree(base, True)
    caught = 0
    for name, rel, old, new, test_file in MUTANTS:
        base, repo = copy()
        try:
            path = os.path.join(repo, *rel.split("/"))
            with open(path, encoding="utf-8") as handle:
                text = handle.read()
            if text.count(old) != 1:
                print("%-30s SETUP: text found %d times in %s" % (name, text.count(old), rel))
                failed += 1
                continue
            with open(path, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(text.replace(old, new))
            code = run_test(repo, test_file)
            if code != 0:
                caught += 1
                print("%-30s caught by %s" % (name, test_file))
            else:
                failed += 1
                print("%-30s MISSED (%s still passes)" % (name, test_file))
        finally:
            shutil.rmtree(base, True)
    ok = failed == 0 and caught == len(MUTANTS)
    print("red proof: %s (%d/%d caught)" % ("OK" if ok else "FAIL", caught, len(MUTANTS)))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
