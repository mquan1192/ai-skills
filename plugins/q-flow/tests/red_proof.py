#!/usr/bin/env python3
"""red_proof.py - show that the tests catch real faults: each mutant is a copy of the plugin with one deliberate
bug; its test file must FAIL on the mutant and PASS on the real plugin.

Usage: python -I -B tests/red_proof.py
Prints one line per mutant ("mutant <name>: FAILED (<n> test(s)) - caught" is the expected result), then one line
per test file on the real plugin and "red proof: OK". Exit code 0 when every mutant failed and the real plugin
passed. Copies go to a temporary folder that is removed at the end.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
sys.path.insert(0, HERE)
from flowtest import rehash  # noqa: E402

# name, file, old text, new text, test file that must fail
MUTANTS = [
    # 4.0.0 R3 (P3-5b): the folder install leaves out its prompt hook when q-core is on
    ("r3-context-with-core", "setup/install.py", "        if not router:", "        if True:", "test_install.py"),
    ("prints-below-warn", "hooks/flow_context.py",
     "    if total is None or total < warn:\n        return None", "    if total is None:\n        return None",
     "test_hooks.py"),
    ("repeats-in-session", "hooks/flow_common.py", "    if kind in kinds:\n        return False",
     "    if False:\n        return False", "test_hooks.py"),
    ("state-via-link", "hooks/flow_common.py", 'return inside(root, "%s/local/%s" % (STATE_DIR, name))',
     'return os.path.join(root, STATE_DIR, "local", *name.split("/"))', "test_hooks.py"),
    ("log-via-link", "hooks/flow_turnlog.py",
     '    return fc.inside(root, "%s/turns/%s.jsonl" % (rel, time.strftime("%Y-%m-%d", now)))',
     '    return os.path.join(root, *rel.split("/"), "turns", time.strftime("%Y-%m-%d", now) + ".jsonl")',
     "test_hooks.py"),
    ("no-line-limit", "hooks/flow_common.py",
     'return text if len(text) <= limit else text[:limit - 1].rstrip() + "…"', "return text", "test_hooks.py"),
    ("prompt-in-log", "hooks/flow_turnlog.py", '"session_id": sid}', '"session_id": sid, "prompt": data.get("prompt")}',
     "test_hooks.py"),
    ("writes-without-apply", "setup/install.py", "    if not args.apply:\n        if plan.changes():",
     "    if False:\n        if plan.changes():", "test_install.py"),
    ("no-manifest-check", "setup/install.py", "            bad.append(rel)\n", "            pass\n", "test_install.py"),
    ("overwrites-user-file", "setup/install.py",
     "        if os.path.lexists(os.path.join(target, *dest.split(\"/\"))):", "        if False:", "test_install.py"),
    ("team-skills-in-solo", "setup/install.py", "CARD_SKILLS + (TEAM_SKILLS if is_multi(mode) else ())",
     "CARD_SKILLS + TEAM_SKILLS", "test_install.py"),
    ("long-fragment-accepted", "setup/install.py", "        if len(fragment) > FRAGMENT_MAX:",
     "        if False:", "test_install.py"),
    ("drops-user-config-values", "setup/install.py",
     "    data = copy.deepcopy(existing) if isinstance(existing, dict) else {}", "    data = {}", "test_install.py"),
    ("solo-writes-team-keys", "setup/install.py", "    for key in (team_keys(template) if schema1 else ()):",
     "    for key in team_keys(template):", "test_install.py"),
    ("uninstall-keeps-state", "setup/install.py", "            if not plan.blocked:\n                remove_state(plan)",
     "            if False:\n                remove_state(plan)", "test_install.py"),
    ("uninstall-leaves-empty-dirs", "setup/install.py", "            if args.apply and code == 0 and not plan.blocked:\n"
     "                prune_state_dirs(target)", "            if False:\n                prune_state_dirs(target)",
     "test_install.py"),
    ("schema-1-read-as-solo", "hooks/flow_common.py", "        values[\"mode\"] = \"multi\"", "        pass",
     "test_hooks.py"),
    ("turn-log-in-git", "setup/install.py", "*.local.json\\nlog/turns/\\n\"", "*.local.json\\n\"", "test_install.py"),
    # card flow (scripts/cardflow): each mutant switches one release / gate / ticket / scan check off
    ("release-ignores-policy", "scripts/cardflow/release.py",
     'rp, cp = s(core.prop(g, "policy_sha256")), gate.policy_hash(p)', "rp = cp = gate.policy_hash(p)",
     "test_cards_policy.py"),
    ("release-ignores-tests-hash", "scripts/cardflow/release.py", "                if rh != ch:",
     "                if False:", "test_cards_declared.py"),
    ("solo-review-not-independent", "scripts/cardflow/cards.py",
     "    return core.SUBAGENT_RE.match(verdict_agent(t)) is not None", "    return True", "test_cards_solo.py"),
    ("secret-scan-off", "scripts/cardflow/core.py", "            if rx.search(line):", "            if False:",
     "test_cards_gate.py"),
    ("release-ignores-approval", "scripts/cardflow/release.py",
     "            elif not cards.has_approval(p, e, card.decisions):", "            elif False:",
     "test_cards_release.py"),
    ("release-ignores-gate-digest", "scripts/cardflow/release.py",
     "        if res.manifest and gd != res.manifest.digest:", "        if False:", "test_cards_release.py"),
    ("release-without-if-safe", "scripts/cardflow/release.py", "    if not if_safe:\n", "    if False:\n",
     "test_cards_release.py"),
    ("release-ignores-drift", "scripts/cardflow/release.py", "        if drift" + ":\n            reasons.append(",
     "        if False:\n            reasons.append(", "test_cards_release.py"),
    ("waiver-with-protected-change", "scripts/cardflow/release.py",
     "            blk = [ch for ch in res.manifest.changes if p.shared(ch.path)]", "            blk = []",
     "test_cards_solo.py"),
    ("gate-passes-without-tests", "scripts/cardflow/gate.py", "    if not files and not decl:\n        reasons.append(",
     "    if False:\n        reasons.append(", "test_cards_declared.py"),
    ("gate-ignores-test-failure", "scripts/cardflow/gate.py", '            result = "PASS" if code == 0 else "FAIL"',
     '            result = "PASS"', "test_cards_gate.py"),
    ("review-at-other-digest", "scripts/cardflow/ticket.py",
     '                    if m.digest != o["manifest_digest"]:', "                    if False:",
     "test_cards_ticket.py"),
    ("two-open-tickets", "scripts/cardflow/cards.py", "    if len(opened) > 1:", "    if False:",
     "test_cards_ticket.py"),
    ("second-path-list-routine", "scripts/cardflow/cards.py", "def join_rel(base, rel):",
     "def changed_files(d):\n    return list(os.walk(d))\n\n\ndef join_rel(base, rel):", "test_cards_pathlist.py"),
    # v2.2: clear guard
    ("clearguard-lets-other-sessions", "hooks/flow_clearguard.py", '    return tool_input.get("session_id") == "self"',
     "    return True", "test_hooks.py"),
    ("clearguard-on-by-default", "hooks/flow_clearguard.py",
     '    return isinstance(section, dict) and section.get("enabled") is True', "    return True",
     "test_hooks.py"),
    # v2.2.1
    ("clearguard-broken-config-passes", "hooks/flow_clearguard.py",
     "    except Exception:  # noqa: BLE001 - config there but unreadable (syntax, encoding, access) -> fail closed\n"
     "        return True",
     "    except Exception:  # noqa: BLE001\n        return False", "test_hooks.py"),
    ("clearguard-config-not-object-passes", "hooks/flow_clearguard.py",
     "    if not isinstance(cfg, dict):\n        return True", "    if not isinstance(cfg, dict):\n        return False",
     "test_hooks.py"),
    ("clearguard-fails-open", "hooks/flow_clearguard.py", "    if not isinstance(data, dict):\n        return False",
     "    if not isinstance(data, dict):\n        return True", "test_hooks.py"),
    ("window-percent-ignored", "hooks/flow_context.py", "        if window and 0 < percent <= 100:",
     "        if False:", "test_hooks.py"),
    ("preload-counts-scoped-rules", "scripts/cardflow/preload.py", "            if has_paths_key(text):",
     "            if False:", "test_cards_preload.py"),
    ("preload-counts-imports-in-code", "scripts/cardflow/preload.py",
     "    for name in IMPORT_RE.findall(strip_code(text)):", "    for name in IMPORT_RE.findall(text):",
     "test_cards_preload.py"),
    ("preload-never-fails", "scripts/cardflow/preload.py", "    if problems:\n", "    if False:\n",
     "test_cards_preload.py"),
    ("preload-line-limit-ignored", "scripts/cardflow/preload.py", "        if lines > limit:",
     "        if False:", "test_cards_preload.py"),
    ("preload-line-limit-off-by-one", "scripts/cardflow/preload.py", "        if lines > limit:",
     "        if lines >= limit:", "test_cards_preload.py"),
    ("preload-line-limit-on-by-default", "scripts/cardflow/preload.py", "DEFAULT_LINE_LIMIT = 0",
     "DEFAULT_LINE_LIMIT = 60", "test_cards_preload.py"),
    ("compact-ignores-mode", "setup/install.py", '    want = "team" if is_multi(mode) else "solo"',
     '    want = "solo"', "test_install.py"),
    ("tasks-skill-not-copied", "setup/install.py", 'TEAM_SKILLS = ("tasks",)', "TEAM_SKILLS = ()",
     "test_install.py"),
    ("report-length-back-to-6-8", "skills/tasks/references/coordination.md",
     "Cleanup: <what>`: at most 2 lines", "Cleanup: <what>`: 6 to 8 lines", "test_skills.py"),
    ("doctor-ignores-marker", "lib/aiskills/doctor.py", "    if os.path.isfile(marker) and not os.path.islink(marker):",
     "    if False:", "test_doctor.py"),
    ("usage-rule-removed", "skills/tasks/references/coordination.md", "`usage.warn_percent` (default 80)",
     "the usage limit",
     "test_skills.py"),
    ("doctor-result-hides-warn","lib/aiskills/doctor.py", '"WARN (%d)" % warn if warn else "OK"', '"OK"',
     "test_doctor.py"),
    ("marker-through-link","hooks/run-hook.sh", ' && [ ! -L "$mark/.workflow/local" ]', "", "test_doctor.py"),
    # daily report (never transcripts), scope-check, outscan; the trash scan has red_proof_trash.py
    ("daily-exclude-ignored", "scripts/cardflow/daily.py", "if exclude and session.lower() in exclude:", "if False:",
     "test_daily.py"),
    ("daily-prefix-ignored", "scripts/cardflow/daily.py",
     "        return not prefixes or any(task.lower().startswith(x) for x in prefixes)", "        return True",
     "test_daily.py"),
    ("daily-writes-without-apply", "scripts/cardflow/daily.py", "if args.apply and not empty:", "if not empty:",
     "test_daily.py"),
    ("daily-other-days", "scripts/cardflow/daily.py",
     'if e.event == "start" and start <= e.at < end and ok(e.task, e.session):',
     'if e.event == "start" and ok(e.task, e.session):', "test_daily.py"),
    ("daily-task-rows-uncapped", "scripts/cardflow/daily.py", 'for x in data["tasks"][:SCREEN_TASKS]:',
     'for x in data["tasks"]:', "test_daily.py"),
    ("daily-no-char-cap", "scripts/cardflow/daily.py", "if len(text) <= MAX_CHARS:", "if True:", "test_daily.py"),
    ("daily-bad-date", "scripts/cardflow/daily.py", 'if not DATE_RE.match(value or ""):', "if False:", "test_daily.py"),
    ("daily-out-anywhere", "scripts/cardflow/daily.py",
     "if os.path.normcase(real) != base and not os.path.normcase(real).startswith(base + os.sep):", "if False:",
     "test_daily.py"),
    ("scope-zone-prefix", "scripts/cardflow/scope.py", 'low.startswith(z + "/")', "low.startswith(z)", "test_scope.py"),
    ("scope-link-followed", "scripts/cardflow/scope.py", "if not os.path.isfile(full) or core.is_link(full):",
     "if False:", "test_scope.py"),
    ("scope-exit-0", "scripts/cardflow/scope.py", 'return 1 if data["files"] else 0', "return 0", "test_scope.py"),
    ("scope-no-line-cap", "scripts/cardflow/scope.py", "budget = MAX_LINES - len(head) - len(tail) - 1",
     "budget = 9999", "test_scope.py"),
    ("outscan-prints-secret", "scripts/cardflow/outscan.py", 'add(n, "SECRET-" + rule)',
     'add(n, "SECRET-" + rule + " " + text.split("\\n")[n - 1])', "test_outscan.py"),
    ("outscan-prints-word", "scripts/cardflow/outscan.py", 'add(i + 1, "WORD")', 'add(i + 1, "WORD " + line)',
     "test_outscan.py"),
    ("outscan-exit-0", "scripts/cardflow/outscan.py", 'return 1 if d["hits"] else 0', "return 0", "test_outscan.py"),
    ("outscan-no-line-cap", "scripts/cardflow/outscan.py", "budget = MAX_LINES - len(head) - len(tail) - 1",
     "budget = 9999", "test_outscan.py"),
    ("outscan-out-replaces-file", "scripts/cardflow/outscan.py", "    if os.path.lexists(full):", "    if False:",
     "test_outscan.py"),
    ("outscan-out-outside-project", "scripts/cardflow/outscan.py", "    if rel is None:\n        raise error(\"--out",
     "    if False:\n        raise error(\"--out", "test_outscan.py"),
    ("scope-out-unchecked", "scripts/cardflow/scope.py",
     'out_path = outscan.new_out_file(root, args.out, Usage) if args.out else ""',
     'out_path = os.path.abspath(args.out) if args.out else ""', "test_scope.py"),
    ("uninstall-extra-blank-line", "lib/aiskills/installer_core.py",
     '        return head[:-1] if head.endswith("\\n\\n") else head\n', "        return head\n", "test_install.py"),
]


def run_tests(test_file, plugin):
    env = dict(os.environ, FLOW_PLUGIN_ROOT=plugin)
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(HERE, test_file)], capture_output=True, env=env,
                          timeout=900)
    text = proc.stderr.decode("utf-8", "replace")
    m = re.search(r"FAILED \((?:failures=(\d+))?(?:, )?(?:errors=(\d+))?", text)
    broken = (int(m.group(1) or 0) + int(m.group(2) or 0)) if m else 0
    skipped = len(re.findall(r"skipped", text))
    return proc.returncode, broken, skipped


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    tmp = tempfile.mkdtemp(prefix="flowtest-red-")
    ok = True
    try:
        for name, rel, old, new, test_file in MUTANTS:
            copy = os.path.join(tmp, name)
            shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
            path = os.path.join(copy, *rel.split("/"))
            with open(path, encoding="utf-8") as handle:
                text = handle.read()
            if text.count(old) != 1:
                print("mutant %-24s: cannot apply (text not found once in %s)" % (name, rel))
                ok = False
                continue
            with open(path, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(text.replace(old, new))
            if os.path.isfile(os.path.join(copy, "MANIFEST.json")):
                rehash(copy)
            code, broken, _skipped = run_tests(test_file, copy)
            if code != 0 and broken > 0:
                print("mutant %-24s: FAILED (%d test(s)) - caught" % (name, broken))
            else:
                print("mutant %-24s: passed - NOT caught" % name)
                ok = False
            shutil.rmtree(copy, ignore_errors=True)
        for test_file in sorted(set(m[4] for m in MUTANTS)):
            code, broken, _skipped = run_tests(test_file, PLUGIN)
            print("real plugin %s: %s" % (test_file, "OK" if code == 0 else "FAILED (%d)" % broken))
            ok = ok and code == 0
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    print("red proof: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
