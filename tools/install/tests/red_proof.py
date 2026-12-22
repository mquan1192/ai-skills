"""red_proof.py - the important checks of qkit_setup.py are real: each mutation below undoes one fix or check in a
temporary copy of the installer, and the named test must FAIL with that copy (then pass with the real file).

  python -I -B tools/install/tests/red_proof.py [--log <file>]
One line per mutation ("RED OK <name>: <test> failed with the mutation" or "RED MISSING ..."), then one summary line.
Exit 0 when every mutation turned its test red and the real installer passes the same tests.
"""
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
TOOL = os.path.normpath(os.path.join(HERE, "..", "qkit_setup.py"))
TESTS = os.path.join(HERE, "test_qkit_setup.py")

# (name, text in qkit_setup.py, replacement, test that must fail)
MUTATIONS = (
    ("K-2 --enable adds a package without key",
     "                   or n in enable]                                                     # K-2: --enable q-flow",
     "                   ]", "RedK2.test_enable_q_flow_from_2x"),
    ("K-3 child of a parent project accepted",
     "            plan.shared_parent = root                                    # K-3",
     "            raise Stop(EXIT_REFUSED, 'thu muc goi cua du an khac')", "RedK3.test_child_of_parent"),
    ("both ways at once refused without --way",
     "    if plan.dup and not args.way:\n        raise Stop(EXIT_REFUSED,",
     "    if False:\n        raise Stop(EXIT_REFUSED,", "RedDup.test_apply_refused_without_way"),
    ("rollback checks SHA-256",
     "    if got != state[\"before_digest\"]:",
     "    if False:", "Refusals.test_rollback_mismatch_exit5"),
    ("apply refuses a changed disk (--expect)",
     "    if args.expect and not plan.digest.startswith(args.expect.lower()):",
     "    if False:", "Refusals.test_expect_mismatch"),
    ("--env reaches environment.kind (P4-1b)",
     '    return ["--env", given] if given else []',
     "    return []", "Env.test_config_env_cloud_written_and_rolled_back"),
    ("L-1 rollback moves the installers' backup of the run (P5-2a)",
     "            if name not in keep:\n                move_into(",
     "            if False:\n                move_into(", "RedL1L2.test_cloud_rollback_over_folder_install"),
    ("L-1 rollback with something of the run left is exit 5 (P5-2a)",
     "    if left:\n        raise Stop(EXIT_ROLLBACK,",
     "    if False:\n        raise Stop(EXIT_ROLLBACK,", "RedL1L2.test_rollback_left_is_exit5"),
    ("L-2 plugin way refreshes folder records (P5-2a)",
     '    if plan.way != "plugin":\n        return\n    for r in plan.records:',
     '    if True:\n        return\n    for r in plan.records:', "RedL1L2.test_plugin_way_refreshes_folder_records"),
)


def run_tests(tool, names, env_extra=None):
    env = dict(os.environ)
    env["PYTHONIOENCODING"] = "utf-8"
    if tool:
        env["QKIT_SETUP_PATH"] = tool
    proc = subprocess.run([sys.executable, "-B", TESTS] + list(names), stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, env=env, timeout=1800)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    log_path = argv[1] if argv[:1] == ["--log"] and len(argv) > 1 else None
    with open(TOOL, encoding="utf-8") as handle:
        original = handle.read()
    lines, log, missing = [], [], 0
    with tempfile.TemporaryDirectory(prefix="qk-red-") as tmp:
        # the copy must import aiskills from this repository: keep it in a folder next to the real file's repo layout
        for name, old, new, test in MUTATIONS:
            if original.count(old) != 1:
                lines.append("RED MISSING %s: text to change found %d times" % (name, original.count(old)))
                missing += 1
                continue
            mutated = os.path.join(os.path.dirname(TOOL), "_red_qkit_setup.py")
            try:
                with open(mutated, "w", encoding="utf-8", newline="\n") as handle:
                    handle.write(original.replace(old, new))
                code, out = run_tests(mutated, [test])
            finally:
                if os.path.exists(mutated):
                    os.remove(mutated)
            log.append("== %s (%s) with mutation: exit %d\n%s" % (name, test, code, out))
            if code == 0:
                lines.append("RED MISSING %s: %s still passes with the mutation" % (name, test))
                missing += 1
            else:
                lines.append("RED OK %s: %s failed with the mutation" % (name, test))
        code, out = run_tests(None, [m[3] for m in MUTATIONS])
        log.append("== real installer: exit %d\n%s" % (code, out))
        lines.append("GREEN %s: the same %d tests with the real installer" % ("OK" if code == 0 else "FAIL", len(MUTATIONS)))
        assert os.path.isdir(tmp)
    if log_path:
        with open(log_path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write("\n".join(log) + "\n")
    for line in lines:
        sys.stdout.write(line + "\n")
    ok = not missing and code == 0
    sys.stdout.write("red_proof: %s - %d/%d red, green %s\n" % ("OK" if ok else "FAIL", len(MUTATIONS) - missing,
                                                              len(MUTATIONS), "OK" if code == 0 else "FAIL"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
