#!/usr/bin/env python3
"""readme_check.py - READMEs agree with marketplace.json and stay within the README limits of tools/budget.json.

Usage: python tools/readme_check.py [--root <repo>] [--budget <budget.json>] [--strict] [-q]

Files (globs of budget.json "readme"): max_bytes_files = README.md, README.en.md at the root and of every plugin;
skill_max_bytes_files = README*.md of every skill and docs/guide/*.md. A pair is <name>.md (Vietnamese) and
<name>.en.md (English).

Root README against .claude-plugin/marketplace.json (as before):
  names    every plugin of marketplace.json is named in each README as `name` (in backticks)
  count    a count of plugins written as a number before "gói" / "plugins" ("5 gói", "five plugins", "bốn gói")
           equals the number of plugins. Counts of something else take another noun ("4 zip gói", "4 plugin
           zips", "hai gói cả bộ" are not counts of plugins); "one / một" is never read as a count
  version  every bundle or plugin file name with a version (ai-skills-v<x.y.z>, <plugin>-v<x.y.z>) and every
           release tag (v<x.y.z>, <plugin>--v<x.y.z>) names the bundle version (metadata.version)
  Without --strict a difference is a warning; with --strict an error.

README limits (level of each from budget.json "readme.level": "warn" or "error"):
  size        a root or plugin README is at most max_bytes (12288)
  skill_size  a skill README or a docs/guide page is at most skill_max_bytes (16384)
  pair        <name>.md and <name>.en.md exist together and have the same number of headings, figures (embedded
              images and mermaid blocks) and tables
  images      every embedded image (![...](file), <img src>) outside code exists; an .svg / .png has its spec
              next to it: the same name with .json or .csv (h1-plugins.vi.svg -> h1-plugins.vi.json, or without
              the language part .vi / .en / .ja -> h1-plugins.json)
  sections    a plugin README has a heading with each icon of plugin_sections (plugin card, check that it works,
              how it works inside), as in tools/templates/readme/
  icons       an icon in a heading is one of "icons" (docs/maintainers/STANDARDS.md, icon set); at most one icon
              per heading
  version     "Phiên bản x.y.z" / "Version x.y.z" above the first "##" heading names the version: the root README
              metadata.version of marketplace.json, a plugin README the version of its plugin.json; file names
              <plugin>-v<x.y.z> / ai-skills-v<x.y.z> in a plugin README name that version too
  Always warnings: the summary section of the root README (heading with summary_icon) has more than
  summary_max_words words; an SVG (docs/img/, plugins/*/docs/img/ or embedded) is larger than svg_max_bytes.
--strict (tools/check.py --release): every check above is an error, except skill_size, which keeps its level.
Exit code 0 = no error, 1 = at least one error. Each line gives file[:line] and what to change.
"""
import argparse
import glob
import os
import re
import sys

try:
    from urllib.parse import unquote
except ImportError:  # pragma: no cover
    from urllib import unquote

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402

READMES = ("README.md", "README.en.md")
NUMBERS = {"hai": 2, "ba": 3, "bốn": 4, "năm": 5, "sáu": 6, "bảy": 7, "tám": 8, "chín": 9, "mười": 10,
           "two": 2, "three": 3, "four": 4, "five": 5, "six": 6, "seven": 7, "eight": 8, "nine": 9, "ten": 10}
COUNT = re.compile(r"(?i)(?<![\w.-])(\d+|%s)\s+(gói|plugins)\b(?!\s+(cả bộ|zip))" % "|".join(NUMBERS))
SEMVER = r"\d+\.\d+\.\d+(?![\d.]*\d)"   # x.y.z; a following "-portable.zip" is not part of it
LEVEL_KEYS = ("size", "skill_size", "pair", "images", "sections", "icons", "version")
STRICT_KEEPS = ("skill_size",)          # --strict does not raise these (skill READMEs are shortened later)
LANGS = (".vi", ".en", ".ja")
SPEC_EXT = (".json", ".csv")
HEAD_VERSION = re.compile(r"(?i)(?<![\w.])(phiên bản|version)\s+v?(%s)" % SEMVER)
IMAGE_MD = re.compile(r"!\[[^\]]*\]\(\s*<?([^)\s>]+)>?(?:\s+\"[^\"]*\")?\s*\)")
IMAGE_HTML = re.compile(r"(?i)<img\s[^>]*\bsrc=[\"']([^\"']+)[\"']")
INLINE_CODE = re.compile(r"`+[^`]*`+")
EMOJI = re.compile("[⌀-⏿☀-➿⬀-⯿\U0001f000-\U0001faff]")


def marketplace(root):
    data = repo_lib.read_json(os.path.join(root, ".claude-plugin", "marketplace.json"))
    entries = [e for e in data.get("plugins") or [] if isinstance(e, dict) and e.get("name")]
    return data, [e["name"] for e in entries], (data.get("metadata") or {}).get("version")


def check_file(rep, path, label, names, version, strict):
    say = rep.error if strict else rep.warn
    text = repo_lib.read_text(path)
    lines = text.splitlines()
    for name in names:
        if "`%s`" % name not in text:
            say("%s: plugin `%s` of marketplace.json is not named; add it (with backticks)" % (label, name))
    versioned = re.compile(r"(?<![\w.-])(ai-skills|%s)(--?)v(%s)" % ("|".join(map(re.escape, names)), SEMVER))
    bare_tag = re.compile(r"(?<![\w./-])v(%s)\b" % SEMVER)
    for no, line in enumerate(lines, 1):
        for m in COUNT.finditer(line):
            word = m.group(1).lower()
            n = int(word) if word.isdigit() else NUMBERS.get(word)
            if n is not None and n >= 2 and n != len(names):
                say("%s:%d: '%s' but marketplace.json has %d plugins; write %d (or use another noun if this is not "
                    "a count of plugins)" % (label, no, m.group(0), len(names), len(names)))
        for m in versioned.finditer(line):
            if version and m.group(3) != version:
                say("%s:%d: %s names version %s; the bundle version is %s" % (label, no, m.group(0), m.group(3),
                                                                              version))
        for m in bare_tag.finditer(line):
            if version and m.group(1) != version:
                say("%s:%d: tag v%s; the bundle version is %s" % (label, no, m.group(1), version))


# ---------------------------------------------------------------- README limits

class Doc(object):
    """One Markdown file read once: headings, figures, tables, images (outside code blocks)."""

    def __init__(self, root, path):
        self.path = path
        self.label = os.path.relpath(path, root).replace(os.sep, "/")
        self.data = open(path, "rb").read()
        self.text = self.data.decode("utf-8-sig", errors="replace")
        self.headings = []     # (line no, level, title)
        self.images = []       # (line no, target)
        self.mermaid = 0
        self.tables = 0
        self.prose = []        # (line no, line) outside code blocks
        fence = None
        for no, line in enumerate(self.text.splitlines(), 1):
            m = re.match(r"^\s*(```+|~~~+)\s*(\w*)", line)
            if m:
                mark = m.group(1)[0]
                if fence is None:
                    fence = mark
                    self.mermaid += m.group(2).lower() == "mermaid"
                elif fence == mark:
                    fence = None
                continue
            if fence is not None:
                continue
            self.prose.append((no, line))
            h = re.match(r"^(#{1,6})\s+(.*?)\s*#*\s*$", line)
            if h:
                self.headings.append((no, len(h.group(1)), h.group(2)))
            s = line.strip()
            if "|" in s and re.fullmatch(r"[\s|:-]+", s) and re.search(r"-{3,}", s):
                self.tables += 1
            plain = INLINE_CODE.sub("", line)
            for m in list(IMAGE_MD.finditer(plain)) + list(IMAGE_HTML.finditer(plain)):
                self.images.append((no, m.group(1)))

    def counts(self):
        return len(self.headings), len(self.images) + self.mermaid, self.tables


class Limits(object):
    def __init__(self, rep, cfg, strict):
        self.rep, self.cfg, self.strict = rep, cfg, strict
        self.level = dict((k, "warn") for k in LEVEL_KEYS)
        for key, value in (cfg.get("level") or {}).items():
            if key not in LEVEL_KEYS or value not in ("warn", "error"):
                rep.error("budget.json readme.level: %r: %r is not a check with \"warn\" or \"error\" (checks: %s)"
                          % (key, value, ", ".join(LEVEL_KEYS)))
                continue
            self.level[key] = value
        self.icons = set(strip_vs(i) for i in cfg.get("icons") or [])

    def say(self, key, text):
        error = self.level[key] == "error" or (self.strict and key not in STRICT_KEEPS)
        (self.rep.error if error else self.rep.warn)(text)


def strip_vs(text):
    return text.replace("️", "").replace("‍", "")


def heading_icons(title):
    return EMOJI.findall(strip_vs(title))


def files_of(root, patterns):
    out = []
    for pattern in patterns:
        for path in sorted(glob.glob(os.path.join(root, *pattern.split("/")))):
            if os.path.isfile(path) and path not in out:
                out.append(path)
    return out


def pair_name(path):
    """README.md -> (README, False); README.en.md -> (README, True); other .md files likewise."""
    base = os.path.basename(path)[:-3]
    if base.endswith(".en"):
        return os.path.join(os.path.dirname(path), base[:-3]), True
    return os.path.join(os.path.dirname(path), base), False


def check_pairs(lim, docs):
    by_stem = {}
    for doc in docs:
        stem, english = pair_name(doc.path)
        by_stem.setdefault(stem, [None, None])[1 if english else 0] = doc
    for stem in sorted(by_stem):
        vi, en = by_stem[stem]
        if vi is None or en is None:
            have = vi or en
            lim.say("pair", "%s: no %s next to it; write both languages" % (
                have.label, os.path.basename(stem) + (".md" if vi is None else ".en.md")))
            continue
        cv, ce = vi.counts(), en.counts()
        if cv != ce:
            lim.say("pair", "%s / %s: headings, figures, tables %d / %d / %d vs %d / %d / %d; both languages need "
                    "the same structure" % ((vi.label, os.path.basename(en.label)) + cv + ce))


def spec_for(image):
    folder, name = os.path.split(image)
    stem = os.path.splitext(name)[0]
    stems = [stem] + [stem[:-len(lang)] for lang in LANGS if stem.endswith(lang)]
    for s in stems:
        for ext in SPEC_EXT:
            if os.path.isfile(os.path.join(folder, s + ext)):
                return os.path.join(folder, s + ext)
    return None


def check_images(lim, root, doc, svgs):
    for no, target in doc.images:
        if re.match(r"(?i)^([a-z][a-z0-9+.-]*:|//|#)", target):
            continue          # web address or anchor: not a file of the repository
        rel = unquote(re.split(r"[?#]", target)[0])
        base = root if rel.startswith("/") else os.path.dirname(doc.path)
        path = os.path.normpath(os.path.join(base, *rel.lstrip("/").split("/")))
        if not os.path.isfile(path):
            lim.say("images", "%s:%d: image %s not found" % (doc.label, no, target))
            continue
        ext = os.path.splitext(path)[1].lower()
        if ext == ".svg":
            svgs.add(path)
        if ext in (".svg", ".png") and spec_for(path) is None:
            stem = os.path.splitext(os.path.basename(path))[0]
            lim.say("images", "%s:%d: image %s has no spec next to it (%s.json or %s.csv); draw it from a spec "
                    "with the design plugin" % (doc.label, no, target, stem, stem))


def check_icons(lim, doc):
    for no, _level, title in doc.headings:
        found = heading_icons(title)
        unknown = [i for i in found if i not in lim.icons]
        if unknown:
            lim.say("icons", "%s:%d: heading icon %s is not in the icon set (docs/maintainers/STANDARDS.md); use "
                    "an icon of the set or none" % (doc.label, no, " ".join(unknown)))
        if len(found) > 1:
            lim.say("icons", "%s:%d: %d icons in one heading; at most one" % (doc.label, no, len(found)))


def check_sections(lim, doc, sections):
    have = set()
    for _no, _level, title in doc.headings:
        have.update(heading_icons(title))
    for icon, meaning in sections.items():
        if strip_vs(icon) not in have:
            lim.say("sections", "%s: no heading with %s (%s); copy the section from tools/templates/readme/"
                    % (doc.label, icon, meaning))


def check_head_version(lim, doc, expected, what):
    for no, line in doc.prose:
        if line.startswith("## "):
            break
        for m in HEAD_VERSION.finditer(INLINE_CODE.sub("", line)):
            if expected and m.group(2) != expected:
                lim.say("version", "%s:%d: '%s' but %s is %s; write %s" % (doc.label, no, m.group(0), what,
                                                                             expected, expected))


def check_file_versions(lim, doc, plugin, expected):
    versioned = re.compile(r"(?<![\w.-])(ai-skills|%s)(--?)v(%s)" % (re.escape(plugin), SEMVER))
    for no, line in doc.prose:
        for m in versioned.finditer(line):
            if expected and m.group(3) != expected:
                lim.say("version", "%s:%d: %s names version %s; the plugin version is %s" % (
                    doc.label, no, m.group(0), m.group(3), expected))


def words_of_summary(doc, icon):
    start = None
    for i, (no, level, title) in enumerate(doc.headings):
        if strip_vs(icon) in strip_vs(title):
            start = i
            break
    if start is None:
        return None, None
    first, level = doc.headings[start][0], doc.headings[start][1]
    last = None
    for no, lv, _t in doc.headings[start + 1:]:
        if lv <= level:
            last = no
            break
    words = 0
    for no, line in doc.prose:
        if no > first and (last is None or no < last):
            words += len([w for w in line.split() if re.search(r"\w", w)])
    return first, words


def plugin_versions(root, data, version):
    out = {}
    for name, folder in repo_lib.plugin_dirs(root):
        try:
            pv = repo_lib.read_json(os.path.join(folder, ".claude-plugin", "plugin.json")).get("version")
        except (OSError, ValueError, AttributeError):
            pv = None
        entry = [e for e in data.get("plugins") or [] if isinstance(e, dict) and e.get("name") == name]
        out[os.path.basename(folder)] = (name, pv or (entry[0].get("version") if entry else None) or version)
    return out


def check_limits(rep, root, cfg, strict, data, version):
    lim = Limits(rep, cfg, strict)
    main_files = files_of(root, cfg.get("max_bytes_files") or [])
    skill_files = [p for p in files_of(root, cfg.get("skill_max_bytes_files") or []) if p not in main_files]
    docs = sorted((Doc(root, p) for p in main_files + skill_files), key=lambda d: d.label)
    versions = plugin_versions(root, data, version)
    svgs = set()
    for doc in docs:
        main = doc.path in main_files
        key, cap = ("size", cfg.get("max_bytes")) if main else ("skill_size", cfg.get("skill_max_bytes"))
        if cap and len(doc.data) > cap:
            lim.say(key, "%s: %d bytes > %d (budget.json readme.%s); move detail to a linked page" % (
                doc.label, len(doc.data), cap, "max_bytes" if main else "skill_max_bytes"))
        check_images(lim, root, doc, svgs)
        check_icons(lim, doc)
        parts = doc.label.split("/")
        if main and len(parts) == 1:
            check_head_version(lim, doc, version, "metadata.version of marketplace.json")
            first, words = words_of_summary(doc, cfg.get("summary_icon") or "⏱")
            cap = cfg.get("summary_max_words")
            if words is not None and cap and words > cap:
                rep.warn("%s:%d: summary section has %d words > %d (budget.json readme.summary_max_words)" % (
                    doc.label, first, words, cap))
        elif main and len(parts) == 3 and parts[0] == "plugins":
            name, pv = versions.get(parts[1], (parts[1], version))
            check_sections(lim, doc, cfg.get("plugin_sections") or {})
            check_head_version(lim, doc, pv, "the version of plugins/%s/.claude-plugin/plugin.json" % parts[1])
            check_file_versions(lim, doc, name, pv)
    check_pairs(lim, docs)
    for pattern in ("docs/img/*.svg", "plugins/*/docs/img/*.svg"):
        svgs.update(files_of(root, [pattern]))
    cap = cfg.get("svg_max_bytes")
    for path in sorted(svgs):
        size = os.path.getsize(path)
        if cap and size > cap:
            rep.warn("%s: SVG %d bytes > %d (budget.json readme.svg_max_bytes); simplify the figure or split it" % (
                os.path.relpath(path, root).replace(os.sep, "/"), size, cap))
    return lim, len(docs)


def load_budget(root, path):
    if not path:
        path = os.path.join(root, "tools", "budget.json")
        if not os.path.isfile(path):
            path = os.path.join(repo_lib.TOOLS, "budget.json")
    return repo_lib.read_json(path).get("readme")


def run(root, strict=False, quiet=False, budget=None):
    rep = repo_lib.Report("readme")
    try:
        data, names, version = marketplace(root)
    except (OSError, ValueError) as exc:
        rep.error("marketplace.json not readable: %s" % exc)
        return rep.finish(quiet)
    if not repo_lib.semver_tuple(version):
        rep.error("marketplace.json: metadata.version %r is not SemVer (tools/version_check.py)" % (version,))
    for name in READMES:
        path = os.path.join(root, name)
        if not os.path.isfile(path):
            rep.error("%s missing" % name)
            continue
        check_file(rep, path, name, names, version, strict)
    try:
        cfg = load_budget(root, budget)
    except (OSError, ValueError) as exc:
        cfg = None
        rep.error("budget.json not readable: %s" % exc)
    count, mode = 0, ""
    if isinstance(cfg, dict):
        lim, count = check_limits(rep, root, cfg, strict, data, version)
        errors = [k for k in LEVEL_KEYS if lim.level[k] == "error"]
        mode = " (errors: %s)" % ", ".join(errors) if errors else ""
    elif cfg is not None or not rep.errors:
        rep.error("budget.json has no \"readme\" object (README limits)")
    if not strict:
        mode += "; --strict at release" if mode else " (warnings only; --strict at release)"
    return rep.finish(quiet, "%d plugin(s), version %s, %d README file(s)%s" % (len(names), version, count, mode))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=None)
    parser.add_argument("--budget", default=None, help="budget.json (default: <root>/tools/budget.json)")
    parser.add_argument("--strict", action="store_true", help="every difference is an error (release)")
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.strict, args.quiet, args.budget)


if __name__ == "__main__":
    sys.exit(main())
