"""Red proof of test_liquid_glass.py: each defect below, put into a copy of the plugin, must make the tests fail.

Run from the repository root:  python -I -B plugins/q-design/tests/red_proof_liquid_glass.py
Exit 0 = the unchanged copy passes and every defect is caught; 1 = a defect was not caught.
"""
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
LG = "skills/liquid-glass/"
CSS = LG + "assets/css/liquid-glass.css"
JS = LG + "assets/css/liquid-glass.js"
REACT = LG + "assets/react/"
# (name, file, old text, new text)
DEFECTS = [
    ("filter-region-in-percent", JS, 'setAttribute("width", w)', 'setAttribute("width", "100%")'),
    ("no-reduced-transparency", CSS, "@media (prefers-reduced-transparency: reduce)", "@media (min-width: 1px)"),
    ("lens-stays-in-forced-colours", CSS, "color: CanvasText; border: 1px solid CanvasText; }\n  .lg > .lg__lens { display: none; }",
     "color: CanvasText; border: 1px solid CanvasText; }"),
    ("tint-too-clear", CSS, "rgb(255 255 255 / 0.78)", "rgb(255 255 255 / 0.30)"),
    ("solid-is-transparent", CSS, "--lg-solid: #1b2130;", "--lg-solid: #1b213080;"),
    ("blur-without-supports", CSS, ".lg__lens { position: absolute;", ".lg__lens { backdrop-filter: blur(9px); position: absolute;"),
    ("sample-loads-from-network", LG + "assets/css/demo.html", 'href="liquid-glass.css"', 'href="https://example.com/liquid-glass.css"'),
    ("bundled-file-edited", REACT + "liquid-glass/glass-card.tsx", "const TINT = 0.85", "const TINT = 0.8"),
    ("example-ignores-transparency", REACT + "extras/example.tsx", "tint={solid ? 1 : 0.75}", "tint={0.75}"),
    ("install-without-asking", LG + "SKILL.md", "without the user's yes", "without care"),
    ("install-latest", LG + "references/react.md", "npx shadcn@4.24.1 add", "npx shadcn@latest add"),
    ("triggers-on-any-ui", LG + "SKILL.md", "only when the user asks for it by name", "for any web UI"),
    ("web-applies-it", "skills/web/SKILL.md", "never apply it yourself, ", ""),
    ("notice-loses-author", "THIRD-PARTY-NOTICES.md", "Copyright (c) 2026 Peilin Wu", "Copyright (c) 2026"),
    ("path-b-hides-its-limit", LG + "SKILL.md", "built and run in headless Chromium only", "ready"),
    ("path-b-loses-versions", LG + "references/react.md", "TypeScript 7.1.2", "TypeScript"),
    ("path-b-loses-build-step", LG + "references/react.md", "erasableSyntaxOnly", "a compiler option"),
    ("docs-hide-the-limit", "README.en.md", "Safari", "Browser"),
    ("bundled-work-loses-licence", REACT + "liquid-glass/THIRD-PARTY-LICENSES.txt", "Copyright (c) 2026 Noman Ijaz", "Noman Ijaz"),
    ("web-loses-counter-case", "evals/web.triggers.json", '"near": "liquid-glass"', '"near": "none"'),
]


def run(copy):
    env = dict(os.environ, LG_PLUGIN_DIR=copy)
    proc = subprocess.run([sys.executable, "-B", os.path.join(HERE, "test_liquid_glass.py")], env=env,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    return proc.returncode


def main():
    missed = 0
    with tempfile.TemporaryDirectory(prefix="lg-red-") as work:
        copy = os.path.join(work, "q-design")
        shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
        if run(copy) != 0:
            print("red proof liquid_glass: FAIL - the unchanged copy does not pass")
            return 1
        for name, rel, old, new in DEFECTS:
            path = os.path.join(copy, *rel.split("/"))
            with open(path, "rb") as handle:
                before = handle.read()
            changed = before.replace(old.encode("utf-8"), new.encode("utf-8"))
            if changed == before:
                print("STALE  %s: text not found in %s" % (name, rel))
                missed += 1
                continue
            with open(path, "wb") as handle:
                handle.write(changed)
            red = run(copy) != 0
            with open(path, "wb") as handle:
                handle.write(before)
            print("%s %s" % ("RED   " if red else "MISSED", name))
            missed += not red
    print("red proof liquid_glass: %s (%d defect(s), %d not caught)" % ("FAIL" if missed else "OK", len(DEFECTS), missed))
    return 1 if missed else 0


if __name__ == "__main__":
    sys.exit(main())
