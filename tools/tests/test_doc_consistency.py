"""test_doc_consistency.py - the documents and the tools of the repository must agree (standard library only).

Three checks over every Markdown file:
  links  every relative link `[text](path)` points to a file or folder that exists (code blocks, inline code,
         URLs, anchors, the README templates in tools/templates and the test documents in evals/data are left out)
  flags  every `--option` written after a script name (`fact_check.py ... --mode`) exists in that script, when the
         name is that of exactly one script of the same plugin's scripts/ folders and the script uses argparse
  q      every `--option` written after a `q <group>` command in plugins/ and docs/ is a name in the Rust source of
         the crate that serves the group (rust/crates/q/src/main.rs maps groups to crates)
Each check is shown once to fail on a deliberately wrong small tree (the red tests), and to pass on the repository.
Run: python -I -B -m unittest discover -s tools/tests -p "test_doc_consistency.py"
"""
import os
import re
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from helpers import ROOT, temp_dir, write  # noqa: E402

SKIP_DIRS = {".git", "__pycache__"}
LINK = re.compile(r"\]\(([^)\s]+)(?:\s+\"[^\"]*\")?\)")
SCRIPT_REF = re.compile(r"\b([a-z][a-z0-9_]*\.py)\b([^\n`|]*)")
FLAG = re.compile(r"(?<![\w-])(--[a-z][a-z0-9-]*)")


def read(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def is_left_out(rel):
    """README templates and the test documents with planted errors (evals/data) are not checked."""
    return rel.startswith("tools/templates") or rel.endswith("/evals/data")


def markdown_files(root, base=None):
    start = base or root
    for current, dirs, names in os.walk(start):
        rel = os.path.relpath(current, root).replace(os.sep, "/")
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS and not is_left_out((rel + "/" + d).lstrip("./")))
        for name in sorted(names):
            if name.endswith(".md"):
                yield os.path.join(current, name)


def strip_code(text):
    text = re.sub(r"```.*?```", "", text, flags=re.S)
    return re.sub(r"`[^`\n]*`", "", text)


def broken_links(root):
    """[(file relative to root, link)] of the relative links that point nowhere."""
    out = []
    for path in markdown_files(root):
        for link in LINK.findall(strip_code(read(path))):
            if re.match(r"[A-Za-z][A-Za-z0-9+.-]*:", link) or link.startswith("#"):
                continue
            target = link.split("#")[0]
            if not target or any(c in target for c in "<>[]$"):
                continue
            if not os.path.exists(os.path.join(os.path.dirname(path), target)):
                out.append((os.path.relpath(path, root).replace(os.sep, "/"), link))
    return out


def script_sources(plugin):
    """{script name: [path]} of the .py files that sit under a folder called scripts in a plugin."""
    found = {}
    for current, dirs, names in os.walk(plugin):
        dirs[:] = [d for d in dirs if d not in SKIP_DIRS]
        if "scripts" in os.path.relpath(current, plugin).split(os.sep):
            for name in names:
                if name.endswith(".py"):
                    found.setdefault(name, []).append(os.path.join(current, name))
    return found


def unknown_flags(root):
    """(options checked, [(file, line, script, option)] of options a document names and the script lacks)."""
    plugins = os.path.join(root, "plugins")
    checked, bad = 0, []
    for name in sorted(os.listdir(plugins)) if os.path.isdir(plugins) else []:
        base = os.path.join(plugins, name)
        scripts = script_sources(base)
        for path in markdown_files(root, base):
            if os.path.basename(path) == "CHANGELOG.md":
                continue
            for number, line in enumerate(read(path).splitlines(), 1):
                for match in SCRIPT_REF.finditer(line):
                    script, rest = match.group(1), match.group(2)
                    if len(scripts.get(script, [])) != 1:
                        continue
                    source = read(scripts[script][0])
                    if "add_argument" not in source:
                        continue
                    for flag in FLAG.findall(rest):
                        checked += 1
                        if flag not in source:
                            bad.append((os.path.relpath(path, root).replace(os.sep, "/"), number, script, flag))
    return checked, bad


GROUP = re.compile(r'\("([a-z]+)", (q[a-z]+)::dispatch')
Q_REF = re.compile(r"(?<![\w./-])q ([a-z]+)\b([^\n`|;&)]*)")
RUST_NAME = re.compile(r'"(?:--)?([a-z][a-z0-9-]*)[" =]')


def rust_names(root, crate):
    """The option names that can stand in a string of the crate's source."""
    names = set()
    for current, _, files in os.walk(os.path.join(root, "rust", "crates", crate, "src")):
        for name in files:
            if name.endswith(".rs"):
                names.update(RUST_NAME.findall(read(os.path.join(current, name))))
    return names


def unknown_q_flags(root):
    """(options checked, [(file, line, group, option)] of options of a `q` command that its crate does not name)."""
    groups = dict(GROUP.findall(read(os.path.join(root, "rust", "crates", "q", "src", "main.rs"))))
    names = {crate: rust_names(root, crate) | rust_names(root, "qlib") for crate in set(groups.values())}
    checked, bad = 0, []
    for folder in ("docs", "plugins"):
        for path in markdown_files(root, os.path.join(root, folder)):
            if os.path.basename(path) == "CHANGELOG.md":
                continue
            for number, line in enumerate(read(path).splitlines(), 1):
                for group, rest in Q_REF.findall(line):
                    if group not in groups:
                        continue
                    for flag in FLAG.findall(rest):
                        checked += 1
                        if flag[2:] not in names[groups[group]]:
                            bad.append((os.path.relpath(path, root).replace(os.sep, "/"), number, group, flag))
    return checked, bad


class RepositoryDocuments(unittest.TestCase):
    def test_relative_links_resolve(self):
        self.assertEqual(broken_links(ROOT), [])

    def test_options_named_in_documents_exist_in_the_scripts(self):
        # No lower limit: the documents name the `q` commands now (next test), hardly any script.
        self.assertEqual(unknown_flags(ROOT)[1], [])

    def test_options_of_q_commands_exist_in_the_rust_source(self):
        checked, bad = unknown_q_flags(ROOT)
        self.assertGreater(checked, 300, "the scan found almost nothing: the check itself is broken")
        self.assertEqual(bad, [])


class RedTests(unittest.TestCase):
    """The checks fail on a wrong small tree, and only on the wrong part."""

    def test_red_broken_link_is_found(self):
        root = temp_dir(self)
        write(os.path.join(root, "ok.md"), "target\n")
        write(os.path.join(root, "doc.md"),
              "[fine](ok.md) [fine too](ok.md#top) [web](https://example.org/x.md) [anchor](#here)\n"
              "[gone](missing.md) [gone folder](nothing/here.md#part)\n"
              "`[in code](code.md)`\n```\n[in block](block.md)\n```\n")
        write(os.path.join(root, "tools", "templates", "readme", "README.md"), "[placeholder](skills/[name]/README.md) [x](nope.md)\n")
        write(os.path.join(root, "plugins", "demo", "evals", "data", "sample.md"), "[planted](nowhere.md)\n")
        self.assertEqual(broken_links(root), [("doc.md", "missing.md"), ("doc.md", "nothing/here.md#part")])

    def test_red_unknown_option_is_found(self):
        root = temp_dir(self)
        base = os.path.join(root, "plugins", "demo")
        write(os.path.join(base, "skills", "one", "scripts", "tool.py"),
              "import argparse\nap = argparse.ArgumentParser()\nap.add_argument('--real')\nap.add_argument('--other')\n")
        write(os.path.join(base, "skills", "one", "scripts", "plain.py"), "print('no argparse; options are not checked')\n")
        write(os.path.join(base, "README.md"),
              "Run `python tool.py x --real --fake`.\n\npython tool.py --other\n\nplain.py --anything\n\nunknown.py --anything\n")
        write(os.path.join(base, "CHANGELOG.md"), "old: tool.py --removed\n")
        checked, bad = unknown_flags(root)
        self.assertEqual(checked, 3)
        self.assertEqual(bad, [("plugins/demo/README.md", 1, "tool.py", "--fake")])

    def test_red_unknown_option_of_a_q_command_is_found(self):
        root = temp_dir(self)
        crates = os.path.join(root, "rust", "crates")
        write(os.path.join(crates, "q", "src", "main.rs"), '("demo", qdemo::dispatch, "x"),\n("other", qother::dispatch, "x"),\n')
        write(os.path.join(crates, "qdemo", "src", "lib.rs"), 'Opt::flag("real")\n')
        write(os.path.join(crates, "qother", "src", "lib.rs"), 'Opt::flag("fake")\n')
        write(os.path.join(root, "plugins", "demo", "README.md"),
              "Run `q demo run x --real --fake`, then `q other run --fake`.\n\nq unknown --anything\n")
        checked, bad = unknown_q_flags(root)
        self.assertEqual(checked, 3)
        self.assertEqual(bad, [("plugins/demo/README.md", 1, "demo", "--fake")])

    def test_red_script_name_in_two_places_is_not_guessed(self):
        root = temp_dir(self)
        base = os.path.join(root, "plugins", "demo")
        for sub in ("a", "b"):
            write(os.path.join(base, "skills", sub, "scripts", "core.py"), "ap.add_argument('--x')\n")
        write(os.path.join(base, "README.md"), "core.py --never-checked\n")
        self.assertEqual(unknown_flags(root), (0, []))


if __name__ == "__main__":
    unittest.main()
