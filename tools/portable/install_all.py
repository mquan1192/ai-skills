#!/usr/bin/env python3
"""install_all.py - installs the plugins of the portable bundle (ai-skills-v<version>-portable) into a project.

tools/package.py --portable copies this file into the bundle, next to python/, the plugin zips, SHA256SUMS.txt and
install-all.cmd. install-all.cmd starts it with python\\python.exe of the bundle and sets AI_SKILLS_PYTHON to that
python.exe when it is not set yet.

Usage (in the unzipped bundle folder):
  install-all.cmd --target <project folder>                       dry run, all plugins, writes nothing
  install-all.cmd --target <project folder> kb flow               dry run, only these plugins
  install-all.cmd --target <project folder> [<plugin> ...] --apply              install or update
  install-all.cmd --target <project folder> [<plugin> ...] --uninstall [--apply]  remove (dry run without --apply)
  install-all.cmd --list                                          the plugins of this bundle
Plugin names: the zips <plugin>-v<version>.zip of this folder; "all" or no name = every plugin.
With exactly one plugin, every other option is passed on to its setup/install.py unchanged, for example
  install-all.cmd --target <project folder> flow --mode team --init-data

What it does, plugin by plugin (kb, flow, design, writing-style; reverse order for --uninstall):
1. Before anything: every chosen zip must match its line in SHA256SUMS.txt, and every name in it must stay inside
   the folder <plugin>-v<version>/. One mismatch stops the run before anything is unpacked or written.
2. Unpacks the zip once into plugins/<plugin>-v<version>/ of this folder (kept: the installers run from there, and
   --uninstall needs them again). The installers check every file against MANIFEST.json themselves.
3. A plugin with setup/install.py: runs it with this Python, --target, --apply / --uninstall as given; flow also
   gets --folder (this bundle is for machines that install without the plugin system).
   writing-style has no installer: its skill folders skills/check and skills/digest are copied into
   <project>/.claude/skills/writing-style-check/ and .claude/skills/digest/ (SKILL.md of the first with the front
   matter name set to the folder name). A folder that is already there is only reported (never overwritten); --uninstall
   removes a folder only when its files are exactly the plugin files (MANIFEST.json), otherwise keeps it.
4. A non-zero exit of one installer stops the run; the plugins done before it stay as they are.
Exit code: 0 done or dry run, 1 error, 2 stopped (usage, checksum, an existing folder that differs).
Standard library only; no network.
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
ORDER = ("kb", "flow", "design", "writing-style")
# plugin -> ((skill folder in the plugin, folder in .claude/skills/), ...); a different folder name gets the
# same name in the SKILL.md front matter
COPY_SKILLS = {"writing-style": (("check", "writing-style-check"), ("digest", "digest"))}
NAME_LINE = re.compile(r"\A(---\r?\nname:[ \t]*)([a-z0-9-]+)([ \t]*\r?\n)")
# Plugins with no folder installer: used as Claude Code plugins only; "all plugins" leaves them out.
PLUGIN_ONLY = ("code", "review")
FOLDER_FLAG = {"flow": ["--folder"]}
OWN = {"--apply", "--uninstall", "--list"}


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def bundle_zips():
    """{plugin: (zip name, expected sha256)} from SHA256SUMS.txt of this folder."""
    found = {}
    with open(os.path.join(HERE, "SHA256SUMS.txt"), encoding="utf-8") as handle:
        for line in handle:
            parts = line.split()
            if len(parts) != 2 or not parts[1].endswith(".zip") or "-v" not in parts[1]:
                continue
            name = parts[1][:-4].rsplit("-v", 1)[0]
            found[name] = (parts[1], parts[0].lower())
    return found


def ordered(names):
    return sorted(names, key=lambda n: (ORDER.index(n) if n in ORDER else len(ORDER), n))


def usage_block():
    """The paragraph of the module docstring that starts with "Usage" (found by its heading, not by position)."""
    for block in (__doc__ or "").split("\n\n"):
        if block.startswith("Usage"):
            return block
    return "Usage: install-all.cmd --target <project folder> [<plugin> ...] [--apply | --uninstall]"


def parse(argv):
    """(target, plugins, apply, uninstall, list, passthrough) or a usage message (str)."""
    zips = bundle_zips()
    target, chosen, rest, flags = None, [], [], set()
    i = 0
    while i < len(argv):
        arg = argv[i]
        if arg == "--target":
            if i + 1 >= len(argv):
                return "--target needs a folder"
            target = argv[i + 1]
            i += 2
            continue
        if arg.startswith("--target="):
            target = arg.split("=", 1)[1]
        elif arg in OWN:
            flags.add(arg)
        elif arg == "all":
            chosen.extend(n for n in zips if n not in PLUGIN_ONLY)
        elif arg in zips:
            chosen.append(arg)
        else:
            # A bare word is a plugin name unless it is the value of an option for the installer (--mode team).
            before = argv[i - 1] if i else ""
            value_of_option = before.startswith("-") and before not in OWN and not before.startswith("--target=")
            if not arg.startswith("-") and not value_of_option:
                return "no plugin named %s; the plugins are: %s" % (arg, ", ".join(ordered(zips)))
            rest.append(arg)
        i += 1
    if "--list" in flags:
        return None, ordered(zips), False, False, True, []
    if not target:
        return "--target <project folder> is required"
    named = [n for n in chosen if n in PLUGIN_ONLY]
    if named:
        return ("%s: no folder installer; use it as a Claude Code plugin (/plugin install %s@ai-skills)"
                % (", ".join(ordered(set(named))), named[0]))
    chosen = ordered(set(chosen or [n for n in zips if n not in PLUGIN_ONLY]))
    if rest and len(chosen) != 1:
        return "options for an installer (%s) need exactly one plugin name" % " ".join(rest)
    if rest and chosen[0] in COPY_SKILLS:
        return "%s has no installer; it takes no other options (%s)" % (chosen[0], " ".join(rest))
    return target, chosen, "--apply" in flags, "--uninstall" in flags, False, rest


def check_zip(name, zip_name, want):
    """Problems of one plugin zip (empty list = good)."""
    path = os.path.join(HERE, zip_name)
    if not os.path.isfile(path):
        return ["%s: %s is missing" % (name, zip_name)]
    if sha256_file(path) != want:
        return ["%s: SHA-256 of %s differs from SHA256SUMS.txt" % (name, zip_name)]
    prefix = zip_name[:-4] + "/"
    try:
        with zipfile.ZipFile(path) as archive:
            for entry in archive.namelist():
                parts = entry.split("/")
                if (not entry.startswith(prefix) or "\\" in entry or ".." in parts or ":" in entry
                        or entry.startswith("/")):
                    return ["%s: unsafe name in %s" % (name, zip_name)]
    except zipfile.BadZipFile:
        return ["%s: %s is not a readable zip" % (name, zip_name)]
    return []


def unpack(zip_name):
    """plugins/<plugin>-v<version>/ of this folder; unpacked only when it is not there yet."""
    folder = os.path.join(HERE, "plugins", zip_name[:-4])
    if not os.path.isdir(folder):
        tmp = folder + ".tmp"
        shutil.rmtree(tmp, ignore_errors=True)
        with zipfile.ZipFile(os.path.join(HERE, zip_name)) as archive:
            archive.extractall(tmp)
        os.replace(os.path.join(tmp, zip_name[:-4]), folder)
        shutil.rmtree(tmp, ignore_errors=True)
        print("  unpacked %s -> plugins/%s/" % (zip_name, zip_name[:-4]))
    return folder


def skill_files(plugin_folder, skill):
    """{relative path: sha256} of skills/<skill>/ as MANIFEST.json lists it."""
    with open(os.path.join(plugin_folder, "MANIFEST.json"), encoding="utf-8") as handle:
        files = json.load(handle)["files"]
    pre = "skills/%s/" % skill
    return dict((k[len(pre):], v["sha256"]) for k, v in files.items() if k.startswith(pre))


def folder_files(folder):
    found = {}
    for cur, _dirs, files in os.walk(folder):
        for f in files:
            p = os.path.join(cur, f)
            found[os.path.relpath(p, folder).replace(os.sep, "/")] = sha256_file(p)
    return found


def renamed_skill_md(path, folder):
    """Bytes of SKILL.md with the front matter name set to folder."""
    with open(path, "rb") as handle:
        text = handle.read().decode("utf-8")
    return NAME_LINE.sub(lambda m: m.group(1) + folder + m.group(3), text, count=1).encode("utf-8")


def copy_tree(src, dest, folder):
    shutil.copytree(src, dest)
    md = os.path.join(dest, "SKILL.md")
    with open(md, "wb") as handle:
        handle.write(renamed_skill_md(os.path.join(src, "SKILL.md"), folder))


def copy_skills(name, plugin_folder, target, apply, uninstall):
    """writing-style: copy / remove skill folders. Returns an exit code."""
    code = 0
    for skill, folder in COPY_SKILLS[name]:
        want = skill_files(plugin_folder, skill)
        src = os.path.join(plugin_folder, "skills", skill)
        if folder_files(src) != want:
            print("  STOP %s: the unpacked skills/%s/ differs from MANIFEST.json" % (name, skill))
            print("  Delete the folder plugins/%s/ of this bundle, then run again." % os.path.basename(plugin_folder))
            return 2
        if folder != skill:   # the installed SKILL.md carries the folder name
            want = dict(want, **{"SKILL.md": hashlib.sha256(
                renamed_skill_md(os.path.join(src, "SKILL.md"), folder)).hexdigest()})
        dest = os.path.join(target, ".claude", "skills", folder)
        rel = ".claude/skills/%s/" % folder
        exists = os.path.lexists(dest)
        same = exists and os.path.isdir(dest) and not os.path.islink(dest) and folder_files(dest) == want
        if uninstall:
            if not exists:
                print("  %s: not installed" % rel)
            elif not same:
                print("  KEPT %s: its files differ from the plugin files (changed or added by you)" % rel)
            elif apply:
                shutil.rmtree(dest)
                print("  removed %s (%d files)" % (rel, len(want)))
            else:
                print("  would remove %s (%d files)" % (rel, len(want)))
        elif same:
            print("  %s: already installed, same files" % rel)
        elif exists:
            print("  STOP %s: already there with other files; rename or remove it, then run again" % rel)
            code = 2
        elif apply:
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            copy_tree(src, dest, folder)
            print("  copied %s (%d files)" % (rel, len(want)))
        else:
            print("  would copy %s (%d files)" % (rel, len(want)))
    return code


def run_installer(name, plugin_folder, target, apply, uninstall, rest):
    cmd = [sys.executable, "-I", "-B", os.path.join(plugin_folder, "setup", "install.py"), "--target", target]
    if not uninstall:
        cmd += FOLDER_FLAG.get(name, [])
    cmd += (["--uninstall"] if uninstall else []) + (["--apply"] if apply else []) + rest
    sys.stdout.flush()
    return subprocess.call(cmd, cwd=plugin_folder)


def main(argv=None):
    try:
        parsed = parse(sys.argv[1:] if argv is None else argv)
    except OSError as exc:
        print("install-all: cannot read SHA256SUMS.txt next to this script (%s)" % type(exc).__name__)
        return 2
    if isinstance(parsed, str):
        print("install-all: " + parsed)
        print(usage_block())
        return 2
    target, chosen, apply, uninstall, listing, rest = parsed
    zips = bundle_zips()
    if listing:
        for name in chosen:
            print("%-14s %s" % (name, zips[name][0]))
        return 0
    target = os.path.abspath(target)
    if not os.path.isdir(target):
        print("install-all: the project folder does not exist: %s" % target)
        return 2
    problems = []
    for name in chosen:
        problems += check_zip(name, *zips[name])
    if problems:
        for p in problems:
            print("STOP: " + p)
        print("install-all: stopped before anything was unpacked or written")
        return 2
    os.environ.setdefault("AI_SKILLS_PYTHON", sys.executable)
    steps = list(reversed(chosen)) if uninstall else chosen
    what = ("remove" if uninstall else "install") + ("" if apply else " (dry run, nothing written)")
    print("install-all: %s %s -> %s" % (what, ", ".join(steps), target))
    left = ordered(n for n in zips if n in PLUGIN_ONLY and n not in chosen)
    if left:
        print("  Not here: %s (no folder installer; use them as Claude Code plugins)" % ", ".join(left))
    done = []
    for name in steps:
        print("== %s" % name)
        folder = unpack(zips[name][0])
        if name in COPY_SKILLS:
            code = copy_skills(name, folder, target, apply, uninstall)
        else:
            code = run_installer(name, folder, target, apply, uninstall, rest)
        if code != 0:
            print("install-all: %s ended with exit code %d; stopped here. Done before it: %s"
                  % (name, code, ", ".join(done) or "none"))
            print("  If it reported a file that differs from MANIFEST.json: delete the folder plugins/%s/ of this "
                  "bundle, then run again." % os.path.basename(folder))
            return 1 if code == 1 else 2
        done.append(name)
    if not apply:
        print("install-all: dry run only. Read the plans above, then run the same command with --apply.")
    elif not uninstall:
        print("install-all: done. Keep this folder where it is (the project starts its Python from here).")
        print('  Hooks and new terminals: setx AI_SKILLS_PYTHON "%s"' % sys.executable)
        print("  The hooks also need bash (Git for Windows). Open Claude Code again in the project.")
    else:
        print("install-all: removed. What each plugin keeps is listed above (\"Kept\" lines).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
