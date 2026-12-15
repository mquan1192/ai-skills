"""Red proof for tests/test_semantic_model.py: copy the plugin to a temp folder, break one thing at a time (a mutant)
and require that the tests FAIL. The unchanged copy must pass first. Standard library only.

Usage (from the repository root): python -I -B plugins/q-kb/tests/red_proof_semantic_model.py
Exit 0 = baseline green and every mutant caught; exit 1 otherwise.
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

PLUGIN = Path(__file__).resolve().parents[1]

# (name, file relative to the plugin, exact text, replacement)
MUTANTS = [
    ("fallback-removed: model errors are no longer caught in vectors.apply", "engine/scripts/vectors.py",
     "    except Exception as exc:   # any model", "    except KeyboardInterrupt as exc:   # any model"),
    ("notice-removed: unavailable state not reported", "engine/scripts/vectors.py",
     '{"used": False, "state": "unavailable", "reason":', '{"used": False, "reason":'),
    ("model_check: BROKEN no longer exits 1", "setup/model_check.py",
     'return 1 if state == "BROKEN" else 0', "return 0"),
    ("model_check: sha256 mismatch ignored", "setup/model_check.py",
     "if _sha256(path) != recorded[rel]:", "if False:"),
    ("model_check: missing MODEL.txt ignored", "setup/model_check.py",
     'if not record.is_file():\n        return "BROKEN", "MODEL.txt missing (sha256 record)"', "if False:\n        pass"),
    ("model_check: absent folder reported as OFF", "setup/model_check.py",
     'return "ABSENT", ', 'return "OFF", '),
    ("model_check: one-line notice no longer says keyword search", "setup/model_check.py",
     '"keyword search is used"', '"ok"'),
]


def run_tests(root):
    env = dict(os.environ, KB_PLUGIN_ROOT=str(root))
    env.pop("KB_E5_MODEL_DIR", None)
    return subprocess.run([sys.executable, "-I", "-B", "-m", "unittest", "discover", "-f", "-s", str(root / "tests"),
                           "-p", "test_semantic_model.py"], env=env, capture_output=True, text=True, timeout=900)


def main():
    bad = 0
    with tempfile.TemporaryDirectory(prefix="kb-red-") as tmp:
        base = Path(tmp) / "base"
        shutil.copytree(PLUGIN, base, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
        proc = run_tests(base)
        print("baseline:", "green" if proc.returncode == 0 else "RED (stop)")
        if proc.returncode != 0:
            print(proc.stderr[-1500:])
            return 1
        for i, (name, rel, old, new) in enumerate(MUTANTS):
            copy = Path(tmp) / ("m%d" % i)
            shutil.copytree(base, copy)
            target = copy / rel
            text = target.read_bytes().decode("utf-8")
            if text.count(old) != 1:
                print("mutant %d: NOT APPLIED (%s) - fix the mutant" % (i, name))
                bad += 1
                continue
            target.write_bytes(text.replace(old, new).encode("utf-8"))
            result = run_tests(copy)
            caught = result.returncode != 0
            print("mutant %d: %s - %s" % (i, "caught (tests failed)" if caught else "SURVIVED", name))
            bad += 0 if caught else 1
    print("red proof:", "OK" if bad == 0 else "%d problem(s)" % bad)
    return 0 if bad == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
