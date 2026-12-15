#!/usr/bin/env python3
"""ui_lint.py - small static linter for CSS / HTML / JSX / TSX (Web Design 2.0.0).

Finds the visual-effect and responsive mistakes that Web Design forbids
(every number is a PROPOSED limit, see references/performance.md).
Standard library only. No network. Reads only the files you name.

Usage
    python <skill folder>/scripts/ui_lint.py PATH [PATH ...]
    python <skill folder>/scripts/ui_lint.py --warn-only src/ styles/app.css
    python <skill folder>/scripts/ui_lint.py --ignore QL06,QL07 index.html
    python <skill folder>/scripts/ui_lint.py --list-rules

PATH is a .css / .html / .htm / .jsx / .tsx / .js / .mjs / .ts file, or a folder (searched recursively;
node_modules, .git, dist, build, .next, coverage, *.min.* and *.d.ts files are skipped). JS / TS files are
read like JSX (text rules only).
Output: one line per finding, `file:line QLnn rule-name: message`.
Exit code: 0 = nothing found (or --warn-only), 1 = findings, 2 = bad usage / no readable input.

Suppress one finding with a comment on the same line or the line above:
    /* ui-lint-ignore QL03 */      <!-- ui-lint-ignore QL13 -->      // ui-lint-ignore QL09,QL10
(`ui-lint-ignore all` suppresses every rule.) In a minified file everything is on one line,
so the comment then covers that whole line.

Rules
    QL01 transition-all                      transition: all (or a transition with no property name)
    QL02 animate-layout-prop                 transition / @keyframes on width, height, margin, padding, top, left, font-size ...
    QL03 outline-none-no-focus-visible       outline removed with no :focus-visible replacement
    QL04 backdrop-no-supports-or-webkit      backdrop-filter outside @supports, or without -webkit-backdrop-filter
    QL05 blur-over-30px                      blur() larger than 30px in filter / backdrop-filter
    QL06 backdrop-count-over-3               more than 3 backdrop-filter declarations in one file
    QL07 animation-without-reduced-motion    animation but no prefers-reduced-motion handling in the same file
    QL08 will-change-static                  will-change set in static CSS (not on hover / focus / an animating state)
    QL09 font-under-12px                     font size below 12px
    QL10 100vh-without-dvh                   100vh with no dvh / svh / lvh twin on the same property
    QL11 input-font-under-16px               input / textarea / select font size below 16px (iOS Safari zooms on focus)
    QL12 hover-transform-outside-hover-media :hover rule that moves / scales outside @media (hover: hover)
    QL13 user-scalable-no                    viewport meta or Next.js viewport that blocks pinch zoom
    QL14 infinite-animation-no-stop          `infinite` animation with no pause / state / visibility condition
  Landing-page rules (addendum):
    QL15 lazy-img-above-fold                 <img loading="lazy"> that is the first image, or sits in <header> / a hero element
    QL16 img-without-dimensions              <img> without width and height (layout shift); aspect-ratio / fill count as set
    QL17 video-autoplay-without-muted-playsinline   <video autoplay> missing muted or playsinline
    QL18 opacity-0-unguarded                 top-level `opacity: 0` (not in @supports / @media, no .q-js-* / .is-* / [data-*] / state guard)
    QL19 scroll-listener                     addEventListener('scroll') / onscroll in JS (use IntersectionObserver or scroll-driven CSS)
    QL20 hero-100vh                          100vh in a rule whose selector contains `hero` (no svh / dvh twin)
    QL21 marquee-infinite-without-pause      infinite animation on a marquee / ticker selector with no :hover / .is-paused / play-state rule
  Token / overflow / focus rules (2.4.0):
    QL23 hard-coded-color-outside-tokens     hex / rgb() / hsl() / oklch() literal in a colour property when the run already defines colour tokens (--x)
    QL24 100vw-overflow                      100vw (also dvw / svw / lvw) or Tailwind w-screen: the width includes the scrollbar and causes horizontal scroll
    QL25 hover-without-focus-visible         the file styles :hover on interactive elements but has no :focus-visible (or :focus) rule at all
  Run-level rule (needs the CSS and the HTML / JSX of one run):
    QL22 input-inherits-small-font           input / select / textarea with `font: inherit` that sits inside a class whose
                                             font-size is below 16px, with no rule giving the control itself 16px or more (R-TY3)

Known limits (false positives / false negatives) - this is regex plus a light CSS reader,
not a browser. It cannot run the cascade.
    * Selectors, inheritance and specificity are not evaluated. QL11 sees only rules that name
      input / textarea / select; a size inherited from a parent (`.field{font-size:13px}` plus
      `select{font:inherit}`) is NOT seen. QL03 matches the "base" selector by text only.
    * var(--x) is resolved only when every definition of --x in the files of one run is the same
      value; em / % / calc() / min() / max() sizes are skipped; clamp(a,b,c) is judged by `a`.
    * QL02 does not flag grid-template-columns / -rows (allowed on one structural
      element); it does not flag box-shadow / filter (paint, not layout).
    * QL05 judges filter: blur() as well as backdrop-filter; a decorative orb with a large static
      blur is a deliberate case - suppress it with ui-lint-ignore.
    * QL06 counts declarations, not elements on screen: a design-system file that defines
      3 glass classes plus 1 variant reports 4. QL07 / QL14 look inside one file only; a
      reduced-motion block or a pause rule in another file is not seen.
    * QL08 accepts selectors with :hover / :focus / :active and animating-state class names.
    * QL12 reads :hover rules in CSS only (not Tailwind `hover:` variants).
    * JSX / TSX / HTML class strings: only a small Tailwind subset is read (transition-all,
      transition-[prop], outline-none, backdrop-blur-*, animate-*, will-change-*, h-screen,
      text-[Npx], text-xs / text-sm on form fields). CSS-in-JS template literals are not parsed;
      JS style objects are read by regex (fontSize, willChange, backdropFilter, filter, transition).
    * QL15 / QL16 / QL17 read tags with a small tag-stack, not a real HTML parser: `hero` is matched in
      class / id text; <script> and <style> bodies are skipped; JSX components (<Image>) are not read.
    * QL18 accepts guards by selector text only; a legitimate hidden-until-state element
      (`.tooltip{opacity:0}` shown by a class) is reported - suppress it with ui-lint-ignore.
      Guards read by text: .q-js-*, .is-* (outside :not()), [data-*], [hidden], [aria-*], :hover / :focus ...
    * QL20 owns hero selectors: QL10 skips them. QL21 owns marquee / ticker selectors: QL14 skips them.
    * QL22 reads all files of ONE run together (pass the CSS and the HTML / JSX in the same call). It matches by
      class name and element tree only: any rule in any @media counts as present; a class on a nearer element that
      resets the size to 16px is not seen; ids, attribute selectors and :is() / :where() are ignored; a size that is
      not px / rem / em (for example 100%) on the control counts as "set". With no HTML / JSX in the run it falls
      back to descendant rules (`.cls select`) in the CSS.
    * QL23 judges only a run that defines colour tokens (a `--name` whose value is a colour literal); `--name`
      declarations, named colours, `transparent` / `currentColor` and colour functions that contain var() are not
      flagged. Tokens defined in a file that is not part of the run are not seen: pass the token file too.
    * QL24 skips `min(100%, 100vw)` style values (they contain 100%); `calc(50% - 50vw)` full-bleed tricks are not read.
    * QL25 reads one file at a time: a focus style kept in another file is not seen (suppress with ui-lint-ignore).
      Interactive means a selector with a, button, input, select, textarea, summary, [role=button] or a class that
      contains btn / button / link / tab / chip / menu-item.
    * Comments are removed before parsing (/* */ and <!-- -->); a `//` line comment in JSX is not.
"""
from __future__ import annotations

import argparse
import os
import re
import sys
from collections import namedtuple

RULES = {
    "QL01": "transition-all",
    "QL02": "animate-layout-prop",
    "QL03": "outline-none-no-focus-visible",
    "QL04": "backdrop-no-supports-or-webkit",
    "QL05": "blur-over-30px",
    "QL06": "backdrop-count-over-3",
    "QL07": "animation-without-reduced-motion",
    "QL08": "will-change-static",
    "QL09": "font-under-12px",
    "QL10": "100vh-without-dvh",
    "QL11": "input-font-under-16px",
    "QL12": "hover-transform-outside-hover-media",
    "QL13": "user-scalable-no",
    "QL14": "infinite-animation-no-stop",
    "QL15": "lazy-img-above-fold",
    "QL16": "img-without-dimensions",
    "QL17": "video-autoplay-without-muted-playsinline",
    "QL18": "opacity-0-unguarded",
    "QL19": "scroll-listener",
    "QL20": "hero-100vh",
    "QL21": "marquee-infinite-without-pause",
    "QL22": "input-inherits-small-font",
    "QL23": "hard-coded-color-outside-tokens",
    "QL24": "100vw-overflow",
    "QL25": "hover-without-focus-visible",
}
MIN_FONT_PX = 12
MIN_INPUT_PX = 16
MAX_BLUR_PX = 30
MAX_BACKDROPS = 3
EXTS = {".css": "css", ".html": "html", ".htm": "html", ".jsx": "jsx", ".tsx": "jsx", ".js": "jsx", ".mjs": "jsx", ".ts": "jsx"}
SKIP_DIRS = {"node_modules", ".git", "dist", "build", ".next", "coverage", "__pycache__", ".venv", "venv"}

Finding = namedtuple("Finding", "path line rule message")
Decl = namedtuple("Decl", "prop value line")


class Rule:
    __slots__ = ("selector", "decls", "at_stack", "line", "kind", "parent")

    def __init__(self, selector, decls, at_stack, line, kind, parent=""):
        self.selector = selector
        self.decls = decls
        self.at_stack = at_stack
        self.line = line
        self.kind = kind          # rule | frame | atdecl
        self.parent = parent      # keyframes name for frames

    def get(self, prop):
        return [d for d in self.decls if d.prop == prop]


# --------------------------------------------------------------------- text helpers
def blank_comments(text, html=False):
    """Replace comments by spaces, keeping newlines so offsets and line numbers stay valid."""
    def blank(m):
        return re.sub(r"[^\n]", " ", m.group(0))
    text = re.sub(r"/\*.*?\*/", blank, text, flags=re.S)
    if html:
        text = re.sub(r"<!--.*?-->", blank, text, flags=re.S)
    return text


def line_of(text, offset):
    return text.count("\n", 0, offset) + 1


def split_top(s, sep):
    """Split on `sep` outside parentheses / quotes."""
    out, buf, depth, quote = [], [], 0, None
    for ch in s:
        if quote:
            buf.append(ch)
            if ch == quote:
                quote = None
            continue
        if ch in "\"'":
            quote = ch
            buf.append(ch)
        elif ch == "(":
            depth += 1
            buf.append(ch)
        elif ch == ")":
            depth = max(0, depth - 1)
            buf.append(ch)
        elif ch == sep and depth == 0:
            out.append("".join(buf))
            buf = []
        else:
            buf.append(ch)
    out.append("".join(buf))
    return out


def split_ws(s):
    out, buf, depth = [], [], 0
    for ch in s.strip():
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth = max(0, depth - 1)
        if ch.isspace() and depth == 0:
            if buf:
                out.append("".join(buf))
                buf = []
        else:
            buf.append(ch)
    if buf:
        out.append("".join(buf))
    return out


# --------------------------------------------------------------------- CSS reader
GROUP_AT = {"media", "supports", "layer", "container", "document", "-moz-document", "scope", "starting-style"}


def parse_css(text, line0=1):
    """Light CSS reader. Returns a list of Rule (style rules, keyframe frames, @font-face etc.)."""
    t = blank_comments(text)
    rules, stack = [], []
    buf, buf_line = [], line0
    line, depth, quote = line0, 0, None

    def at_stack():
        return tuple(e["prelude"] for e in stack if e["kind"] == "group")

    def add_decl(entry, raw):
        raw = raw.strip()
        if not raw or raw.startswith("@") or ":" not in raw:
            return
        prop, _, value = raw.partition(":")
        prop = prop.strip()
        if not prop.startswith("--"):
            prop = prop.lower()
        value = re.sub(r"\s*!\s*important\s*$", "", value.strip(), flags=re.I)
        if not prop:
            return
        entry["decls"].append(Decl(prop, value, entry_line[0]))

    entry_line = [line0]

    for ch in t:
        if quote:
            buf.append(ch)
            if ch == quote:
                quote = None
            elif ch == "\n":
                line += 1
            continue
        if ch == "\n":
            line += 1
            buf.append(ch)
            continue
        if ch in "\"'":
            quote = ch
            if not buf or not "".join(buf).strip():
                buf_line = line
            buf.append(ch)
            continue
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth = max(0, depth - 1)
        if depth == 0 and ch == "{":
            prelude = "".join(buf).strip()
            kind = "rule"
            if prelude.startswith("@"):
                m = re.match(r"@(-?[\w-]+)", prelude)
                name = m.group(1).lower() if m else ""
                if name.endswith("keyframes"):
                    kind = "keyframes"
                elif name in GROUP_AT:
                    kind = "group"
                else:
                    kind = "atdecl"
            elif stack and stack[-1]["kind"] == "keyframes":
                kind = "frame"
            stack.append({"kind": kind, "prelude": prelude, "line": buf_line, "decls": [], "ats": at_stack()})
            buf, buf_line = [], line
            continue
        if depth == 0 and ch in ";}":
            raw = "".join(buf)
            top = stack[-1] if stack else None
            if raw.strip() and top is not None and top["kind"] in ("rule", "frame", "atdecl", "group"):
                entry_line[0] = buf_line
                add_decl(top, raw)
            buf, buf_line = [], line
            if ch == "}" and stack:
                e = stack.pop()
                if e["kind"] in ("rule", "frame", "atdecl") or (e["kind"] == "group" and e["decls"]):
                    sel = e["prelude"]
                    if e["kind"] == "group":      # declarations written straight inside a nested @media
                        parent = next((x for x in reversed(stack) if x["kind"] == "rule"), None)
                        sel = parent["prelude"] if parent else ""
                    parent_name = ""
                    if e["kind"] == "frame" and stack and stack[-1]["kind"] == "keyframes":
                        parent_name = stack[-1]["prelude"]
                    ats = e["ats"] + ((e["prelude"],) if e["kind"] == "group" else ())
                    rules.append(Rule(sel, e["decls"], ats, e["line"], e["kind"], parent_name))
            continue
        if not "".join(buf).strip() and not ch.isspace():
            buf_line = line
        buf.append(ch)
    return rules


def split_selectors(sel):
    return [s.strip() for s in split_top(sel, ",") if s.strip()]


# --------------------------------------------------------------------- values
TIME_RE = re.compile(r"^[+-]?(\d*\.?\d+)(ms|s)$")
TIMING_KW = {"ease", "ease-in", "ease-out", "ease-in-out", "linear", "step-start", "step-end",
             "normal", "allow-discrete"}
LAYOUT_RE = re.compile(
    r"^(width|height|min-width|min-height|max-width|max-height|top|right|bottom|left|inset(-[a-z-]+)?|"
    r"margin(-[a-z-]+)?|padding(-[a-z-]+)?|border(-(top|right|bottom|left|inline|block)(-(start|end))?)?-width|"
    r"font-size|line-height|gap|row-gap|column-gap|flex-basis|(min-|max-)?(inline|block)-size)$")
VAR_RE = re.compile(r"var\(\s*(--[\w-]+)\s*(?:,\s*([^()]*))?\)")


def build_vars(rules_list):
    out = {}
    for rules in rules_list:
        for r in rules:
            for d in r.decls:
                if d.prop.startswith("--"):
                    out.setdefault(d.prop, set()).add(d.value.strip())
    return out


def resolve(value, variables, depth=0):
    if depth > 4 or "var(" not in value:
        return value

    def sub(m):
        vals = variables.get(m.group(1))
        if vals and len(vals) == 1:
            return next(iter(vals))
        return m.group(0)
    new = VAR_RE.sub(sub, value)
    return resolve(new, variables, depth + 1) if new != value else value


def to_px(value):
    """'12px' -> 12.0, '.75rem' -> 12.0, clamp(a,b,c) -> px(a); otherwise None (unknown)."""
    v = value.strip().lower()
    m = re.match(r"^clamp\((.*)\)$", v)
    if m:
        parts = split_top(m.group(1), ",")
        return to_px(parts[0]) if parts else None
    m = re.match(r"^([+-]?\d*\.?\d+)(px|rem)?$", v)
    if not m:
        return None
    n = float(m.group(1))
    if m.group(2) is None:
        return 0.0 if n == 0 else None
    return n * 16 if m.group(2) == "rem" else n


def font_size_of(decl, variables):
    """Return px or None for a font-size / font declaration."""
    v = resolve(decl.value, variables)
    if decl.prop == "font-size":
        if v.strip().lower() in ("xx-small", "x-small"):
            return 10.0
        return to_px(v)
    if decl.prop == "font":
        m = re.search(r"(?<![\w./-])(\d*\.?\d+)(px|rem)(?![\w%])", v)
        if m:
            return to_px(m.group(1) + m.group(2))
    return None


def has_ctx(rule, pattern):
    return any(re.search(pattern, p, re.I) for p in rule.at_stack)


HOVER_MEDIA = r"\(\s*(any-)?hover\s*:\s*hover\s*\)"
LABEL = re.compile(r"\s+")


def sel_label(rule):
    s = LABEL.sub(" ", rule.selector).strip()
    return (s[:60] + "...") if len(s) > 60 else s


# --------------------------------------------------------------------- context
class Ctx:
    def __init__(self, path, kind, text, variables):
        self.path = path
        self.kind = kind                      # css | html | jsx
        self.raw = text
        self.text = blank_comments(text, html=(kind == "html"))
        self.vars = variables
        self.rules = []
        self.css_text = ""                    # all CSS text of the file (style blocks / inline styles / the file)
        if kind == "css":
            self.rules = parse_css(text, 1)
            self.css_text = self.text
        elif kind == "html":
            self.rules = self._html_rules()

    def _html_rules(self):
        rules = []
        t = self.text
        for m in re.finditer(r"<style\b[^>]*>(.*?)</style\s*>", t, flags=re.S | re.I):
            rules.extend(parse_css(m.group(1), line_of(t, m.start(1))))
            self.css_text += m.group(1) + "\n"
        for m in re.finditer(r"""<(\w+)\b[^<>]*?\sstyle\s*=\s*(?:"([^"]*)"|'([^']*)')""", t, flags=re.S):
            body = m.group(2) if m.group(2) is not None else m.group(3)
            start = m.start(2) if m.group(2) is not None else m.start(3)
            rules.extend(parse_css(m.group(1).lower() + "{" + body + "}", line_of(t, start)))
            self.css_text += body + "\n"
        return rules

    def line(self, offset):
        return line_of(self.text, offset)


# --------------------------------------------------------------------- the rules
def transition_parts(value):
    for part in split_top(value, ","):
        toks = split_ws(part)
        if toks:
            yield toks


def transition_props(toks):
    """Property names named in one transition item; [] = none named, None = unknown (var())."""
    names, unknown = [], False
    for tok in toks:
        low = tok.lower()
        if TIME_RE.match(low) or low in TIMING_KW or low.startswith(("cubic-bezier(", "steps(", "linear(")):
            continue
        if low.startswith("var(") or low.startswith("calc("):
            unknown = True
            continue
        names.append(low)
    if not names and unknown:
        return None
    return names


def chk_ql01(ctx):
    out = []
    for r in ctx.rules:
        for d in r.decls:
            if d.prop in ("transition", "-webkit-transition"):
                v = resolve(d.value, ctx.vars).strip()
                if v.lower() in ("none", "inherit", "initial", "unset", "revert"):
                    continue
                for toks in transition_parts(v):
                    names = transition_props(toks)
                    if names is None:
                        continue
                    if "all" in names:
                        out.append((d.line, "`transition: all` in %s animates every property; list the properties" % sel_label(r)))
                    elif not names:
                        times = [TIME_RE.match(t.lower()) for t in toks]
                        if any(m and float(m.group(1)) != 0 for m in times if m):
                            out.append((d.line, "transition without a property name defaults to `all` in %s; list the properties" % sel_label(r)))
            elif d.prop in ("transition-property", "-webkit-transition-property"):
                if re.search(r"(^|,)\s*all\s*(,|$)", d.value, re.I):
                    out.append((d.line, "`transition-property: all` in %s; list the properties" % sel_label(r)))
    if ctx.kind != "css":
        for m in re.finditer(r"(?<![\w-])transition-all(?![\w-])", ctx.text):
            out.append((ctx.line(m.start()), "Tailwind `transition-all`; use transition-colors / transition-opacity / transition-transform"))
        if ctx.kind == "jsx":
            for m in re.finditer(r"""\btransition\s*:\s*['"`]\s*all\b""", ctx.text):
                out.append((ctx.line(m.start()), "style object `transition: 'all ...'`; list the properties"))
    return out


def chk_ql02(ctx):
    out = []
    for r in ctx.rules:
        for d in r.decls:
            if d.prop in ("transition", "-webkit-transition"):
                for toks in transition_parts(resolve(d.value, ctx.vars)):
                    for name in transition_props(toks) or []:
                        if LAYOUT_RE.match(name):
                            out.append((d.line, "transition on layout property `%s` in %s; animate transform / opacity" % (name, sel_label(r))))
            elif d.prop in ("transition-property", "-webkit-transition-property"):
                for name in split_top(d.value, ","):
                    if LAYOUT_RE.match(name.strip().lower()):
                        out.append((d.line, "transition-property `%s` in %s is a layout property" % (name.strip(), sel_label(r))))
            elif r.kind == "frame" and LAYOUT_RE.match(d.prop):
                out.append((d.line, "@keyframes %s animates layout property `%s`" % (r.parent or "?", d.prop)))
    if ctx.kind != "css":
        for m in re.finditer(r"(?<![\w-])transition-\[([a-z-]+)(?:,[a-z-]+)*\]", ctx.text):
            if LAYOUT_RE.match(m.group(1)):
                out.append((ctx.line(m.start()), "Tailwind transition on layout property `%s`" % m.group(1)))
    return out


NONE_OUTLINE = re.compile(r"^(none|0|0px|0 none|none 0|transparent)(\s|$)", re.I)


def _focus_base(sel):
    s = re.sub(r":(focus-visible|focus-within|focus|active|hover)\b", "", sel)
    s = re.sub(r":not\(\s*\)", "", s)
    return re.sub(r"\s+", " ", s).strip() or "*"


def chk_ql03(ctx):
    out = []
    covered, global_cover = set(), False
    for r in ctx.rules:
        for sel in split_selectors(r.selector):
            if ":focus-visible" in sel and "not(" not in sel.split(":focus-visible")[0][-5:]:
                has_ring = any(
                    d.prop in ("outline", "outline-width", "outline-color", "box-shadow", "border-color", "border", "background", "background-color")
                    and not NONE_OUTLINE.match(d.value.strip()) for d in r.decls)
                if has_ring:
                    base = _focus_base(sel)
                    covered.add(base)
                    if base in ("*", "html", "body", ":root"):
                        global_cover = True
    for r in ctx.rules:
        for d in r.decls:
            if d.prop in ("outline", "outline-style", "outline-width") and NONE_OUTLINE.match(d.value.strip()):
                sels = split_selectors(r.selector) or [r.selector]
                if all(":focus-visible" in s for s in sels):
                    continue
                if global_cover:
                    continue
                for s in sels:
                    if ":focus-visible" in s:
                        continue
                    if _focus_base(s) in covered:
                        continue
                    out.append((d.line, "outline removed on `%s` and no `:focus-visible` style for it in this file" % s[:60]))
                    break
    if ctx.kind != "css":
        for m in re.finditer(r"""class(?:Name)?\s*=\s*(?:"([^"]*)"|'([^']*)'|\{\s*[`'"]([^`'"]*)[`'"]\s*\})""", ctx.text):
            cls = next(g for g in m.groups() if g is not None)
            if re.search(r"(?<![\w:-])outline-none(?![\w-])", cls) and "focus-visible:" not in cls:
                out.append((ctx.line(m.start()), "Tailwind `outline-none` with no `focus-visible:` ring in the same class list"))
        if ctx.kind == "jsx" and "focus-visible" not in ctx.text:
            for m in re.finditer(r"""\boutline\s*:\s*(?:['"]none['"]|0\b)""", ctx.text):
                out.append((ctx.line(m.start()), "style object removes outline and the file has no `focus-visible` style"))
    return out

COLOR_PROP = re.compile(r"^(color|background|background-color|background-image|border|border-[a-z-]*|outline|outline-color|"
                        r"fill|stroke|box-shadow|text-shadow|caret-color|accent-color|text-decoration|"
                        r"text-decoration-color|column-rule|column-rule-color|scrollbar-color)$")
COLOR_LIT = re.compile(r"(?<![\w&-])#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{4}|[0-9a-fA-F]{3})(?![\w-])"
                       r"|\b(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch)\([^()]*\)", re.I)


def _color_literal(value):
    v = re.sub(r"url\([^)]*\)", "", value)
    m = COLOR_LIT.search(v)
    return m.group(0) if m else None


def chk_ql23(ctx):
    if ctx.kind == "jsx":
        return []
    if not any(p.startswith("--") and any(_color_literal(v) for v in vals) for p, vals in ctx.vars.items()):
        return []                           # no colour tokens in this run: nothing to be "outside" of
    out = []
    for r in ctx.rules:
        if r.kind not in ("rule", "frame"):
            continue
        for d in r.decls:
            if d.prop.startswith("--") or not COLOR_PROP.match(d.prop):
                continue
            lit = _color_literal(d.value)
            if lit:
                out.append((d.line, "`%s: %s` in %s uses the literal `%s` but the project has colour tokens; use a token (var(--...))"
                            % (d.prop, d.value.strip()[:40], sel_label(r), lit[:24])))
    return out


VW_RE = re.compile(r"(?<![\w.])100[dsl]?vw\b")
VW_PROP = re.compile(r"^(width|min-width|max-width|inline-size|min-inline-size|max-inline-size|flex-basis|left|right|inset(-inline)?)$")


def chk_ql24(ctx):
    out = []
    for r in ctx.rules:
        for d in r.decls:
            if d.prop.startswith("--") or not VW_PROP.match(d.prop):
                continue
            if VW_RE.search(d.value) and not ("100%" in d.value and re.search(r"\bmin\(", d.value)):
                out.append((d.line, "`%s: %s` in %s: 100vw includes the scrollbar and makes the page scroll sideways; use 100%% or 100dvw only inside min(100%%, ...)"
                            % (d.prop, d.value.strip()[:40], sel_label(r))))
    if ctx.kind != "css":
        for m in re.finditer(r"""class(?:Name)?\s*=\s*(?:"([^"]*)"|'([^']*)'|\{\s*[`'"]([^`'"]*)[`'"]\s*\})""", ctx.text):
            cls = next(g for g in m.groups() if g is not None)
            if re.search(r"(?<![\w:-])(?:min-|max-)?w-(?:screen|\[100vw\])(?![\w-])", cls):
                out.append((ctx.line(m.start()), "Tailwind `w-screen` / `w-[100vw]` is 100vw; use `w-full`"))
        if ctx.kind == "jsx":
            for m in re.finditer(r"""\b(?:width|minWidth|maxWidth)\s*:\s*['"`]100vw['"`]""", ctx.text):
                out.append((ctx.line(m.start()), "style object width 100vw; use 100%"))
    return out


INTERACTIVE_SEL = re.compile(r"(?:^|[\s>+~,(])(?:a|button|input|select|textarea|summary)(?![\w-])|\[role=[\"']?button"
                             r"|\.[\w-]*(?:btn|button|link|tab|chip|menu-item)[\w-]*", re.I)


def chk_ql25(ctx):
    if ctx.kind == "jsx":
        return []
    if any(re.search(r":focus(?:-visible)?\b", r.selector) for r in ctx.rules):
        return []
    for r in ctx.rules:
        if r.kind != "rule":
            continue
        for sel in split_selectors(r.selector):
            if ":hover" in sel and INTERACTIVE_SEL.search(sel.split(":hover")[0] + " "):
                return [(r.line, "`%s` is styled on :hover but the file has no :focus-visible (or :focus) rule: keyboard users get no state; add `%s:focus-visible{outline:2px solid ...}`"
                         % (sel[:50], _focus_base(sel)))]
    return []


def chk_ql04(ctx):
    out = []
    for r in ctx.rules:
        std = [d for d in r.get("backdrop-filter") if d.value.strip().lower() != "none"]
        if not std:
            continue
        in_supports = has_ctx(r, r"@supports[^{]*backdrop-filter")
        has_webkit = bool(r.get("-webkit-backdrop-filter"))
        problems = []
        if not in_supports:
            problems.append("not inside `@supports ((backdrop-filter: blur(1px)) or (-webkit-backdrop-filter: blur(1px)))`")
        if not has_webkit:
            problems.append("no `-webkit-backdrop-filter` next to it (Safari before 18)")
        if problems:
            out.append((std[0].line, "backdrop-filter in %s: %s" % (sel_label(r), "; ".join(problems))))
    if ctx.kind == "jsx":
        if re.search(r"\bbackdropFilter\s*:", ctx.text) and not re.search(r"WebkitBackdropFilter|-webkit-backdrop-filter", ctx.text):
            m = re.search(r"\bbackdropFilter\s*:", ctx.text)
            out.append((ctx.line(m.start()), "style object sets backdropFilter without WebkitBackdropFilter (Safari before 18)"))
    return out


TW_BLUR_PX = {"2xl": 40, "3xl": 64}
BLUR_RE = re.compile(r"blur\(\s*([\d.]+)(px|rem|em)\s*\)", re.I)


def _blur_px(m):
    n = float(m.group(1))
    return n * 16 if m.group(2).lower() in ("rem", "em") else n


def chk_ql05(ctx):
    out = []
    for r in ctx.rules:
        for d in r.decls:
            if d.prop in ("backdrop-filter", "-webkit-backdrop-filter", "filter", "-webkit-filter"):
                for m in BLUR_RE.finditer(resolve(d.value, ctx.vars)):
                    if _blur_px(m) > MAX_BLUR_PX:
                        out.append((d.line, "blur(%s%s) in %s is above %dpx" % (m.group(1), m.group(2), sel_label(r), MAX_BLUR_PX)))
                        break
    if ctx.kind != "css":
        for m in re.finditer(r"(?<![\w-])backdrop-blur-(2xl|3xl)(?![\w-])", ctx.text):
            out.append((ctx.line(m.start()), "Tailwind backdrop-blur-%s is %dpx, above %dpx" % (m.group(1), TW_BLUR_PX[m.group(1)], MAX_BLUR_PX)))
        for m in re.finditer(r"(?<![\w-])backdrop-blur-\[([\d.]+)(px|rem)\]", ctx.text):
            px = float(m.group(1)) * (16 if m.group(2) == "rem" else 1)
            if px > MAX_BLUR_PX:
                out.append((ctx.line(m.start()), "Tailwind backdrop-blur-[%s%s] is above %dpx" % (m.group(1), m.group(2), MAX_BLUR_PX)))
        if ctx.kind == "jsx":
            for m in re.finditer(r"""\b(?:backdropFilter|WebkitBackdropFilter|filter)\s*:\s*['"`]([^'"`]*)['"`]""", ctx.text):
                for b in BLUR_RE.finditer(m.group(1)):
                    if _blur_px(b) > MAX_BLUR_PX:
                        out.append((ctx.line(m.start()), "style object blur(%s%s) is above %dpx" % (b.group(1), b.group(2), MAX_BLUR_PX)))
    return out


def chk_ql06(ctx):
    hits = []
    for r in ctx.rules:
        std = [d for d in r.get("backdrop-filter") if d.value.strip().lower() != "none"]
        if std:
            hits.append(std[0].line)
    if ctx.kind != "css":
        for m in re.finditer(r"(?<![\w-])backdrop-blur(?:-(?!none)[\w\[\].]+)?(?![\w-])", ctx.text):
            hits.append(ctx.line(m.start()))
        if ctx.kind == "jsx":
            for m in re.finditer(r"\bbackdropFilter\s*:", ctx.text):
                hits.append(ctx.line(m.start()))
    hits.sort()
    if len(hits) > MAX_BACKDROPS:
        return [(hits[MAX_BACKDROPS], "%d backdrop-filter declarations in this file (limit %d on one page); lower the glass level on some" % (len(hits), MAX_BACKDROPS))]
    return []


def chk_ql07(ctx):
    first = None
    for r in ctx.rules:
        for d in r.decls:
            if d.prop in ("animation", "-webkit-animation", "animation-name"):
                v = d.value.strip().lower()
                if v and not v.startswith("none") and v not in ("inherit", "initial", "unset", "revert"):
                    first = d.line if first is None else min(first, d.line)
    if ctx.kind != "css":
        for m in re.finditer(r"(?<![\w:-])animate-(?:spin|ping|pulse|bounce|\[)", ctx.text):
            ln = ctx.line(m.start())
            first = ln if first is None else min(first, ln)
        if ctx.kind == "jsx":
            for m in re.finditer(r"""\banimation\s*:\s*['"`](?!none)""", ctx.text):
                ln = ctx.line(m.start())
                first = ln if first is None else min(first, ln)
    if first is None:
        return []
    if re.search(r"prefers-reduced-motion|useReducedMotion|motion-reduce:|motion-safe:", ctx.text):
        return []
    return [(first, "animation in this file but no `prefers-reduced-motion` handling (WCAG 2.3.3)")]


STATE_SEL = re.compile(r":(hover|focus|focus-visible|focus-within|active|checked|target)\b|\[aria-busy|\[data-(loading|playing|active|state|animat|open)|"
                       r"\.(is-)?(loading|playing|animating|active|open|busy|running)\b|\[open\]", re.I)


def chk_ql08(ctx):
    out = []
    for r in ctx.rules:
        for d in r.decls:
            if d.prop == "will-change" and d.value.strip().lower() not in ("auto", "initial", "unset", "inherit"):
                if STATE_SEL.search(r.selector):
                    continue
                out.append((d.line, "static `will-change: %s` in %s; set it just before the animation and remove it after" % (d.value.strip()[:30], sel_label(r))))
    if ctx.kind != "css":
        for m in re.finditer(r"(?<![\w:-])will-change-(?!auto)(\w+)", ctx.text):
            out.append((ctx.line(m.start()), "Tailwind `will-change-%s` is static" % m.group(1)))
        if ctx.kind == "jsx":
            for m in re.finditer(r"""\bwillChange\s*:\s*['"`](?!auto)""", ctx.text):
                out.append((ctx.line(m.start()), "style object `willChange` is static; set it only around the animation"))
    return out


def chk_ql09(ctx):
    out = []
    for r in ctx.rules:
        for d in r.decls:
            if d.prop in ("font-size", "font"):
                px = font_size_of(d, ctx.vars)
                if px is not None and 0 < px < MIN_FONT_PX:
                    out.append((d.line, "font size %gpx in %s is below %dpx" % (round(px, 2), sel_label(r), MIN_FONT_PX)))
    if ctx.kind != "css":
        for m in re.finditer(r"(?<![\w-])text-\[(\d*\.?\d+)(px|rem)\]", ctx.text):
            px = float(m.group(1)) * (16 if m.group(2) == "rem" else 1)
            if 0 < px < MIN_FONT_PX:
                out.append((ctx.line(m.start()), "Tailwind text-[%s%s] = %gpx is below %dpx" % (m.group(1), m.group(2), round(px, 2), MIN_FONT_PX)))
        if ctx.kind == "jsx":
            for m in re.finditer(r"""\bfontSize\s*:\s*(?:['"`]?(\d*\.?\d+)(px|rem)?['"`]?)(?=\s*[,}\n])""", ctx.text):
                n, unit = float(m.group(1)), m.group(2)
                px = n * 16 if unit == "rem" else n
                if 0 < px < MIN_FONT_PX:
                    out.append((ctx.line(m.start()), "style object fontSize %gpx is below %dpx" % (round(px, 2), MIN_FONT_PX)))
    return out


HERO_SEL = re.compile(r"hero", re.I)
VH_SKIP = re.compile(r"^(animation-range|view-timeline|scroll-timeline|timeline-scope)", re.I)   # not a length on the box
MARQUEE_SEL = re.compile(r"marquee|ticker", re.I)


def chk_ql10(ctx):
    out = []
    for r in ctx.rules:
        if HERO_SEL.search(r.selector):
            continue                      # QL20 reports hero rules
        for d in r.decls:
            if re.search(r"(?<![\w.])100vh\b", d.value) and not VH_SKIP.match(d.prop):
                twin = any(o.prop == d.prop and re.search(r"\b\d*\.?\d+[dsl]vh\b", o.value) for o in r.decls)
                if twin or has_ctx(r, r"[dsl]vh"):
                    continue
                out.append((d.line, "`%s: %s` in %s has no dvh / svh twin (mobile browser bars); add `%s` with dvh after it" % (d.prop, d.value.strip()[:40], sel_label(r), d.prop)))
    if ctx.kind != "css":
        for m in re.finditer(r"""class(?:Name)?\s*=\s*(?:"([^"]*)"|'([^']*)'|\{\s*[`'"]([^`'"]*)[`'"]\s*\})""", ctx.text):
            cls = next(g for g in m.groups() if g is not None)
            if re.search(r"(?<![\w:-])(?:min-|max-)?h-screen(?![\w-])", cls) and not re.search(r"h-(?:dvh|svh|lvh)", cls):
                out.append((ctx.line(m.start()), "Tailwind `h-screen` is 100vh; add `h-dvh` / `min-h-dvh`"))
        if ctx.kind == "jsx":
            for m in re.finditer(r"""\b(?:height|minHeight|maxHeight)\s*:\s*['"`]100vh['"`]""", ctx.text):
                ln_start = ctx.text.rfind("\n", 0, m.start()) + 1
                ln_end = ctx.text.find("\n", m.end())
                if "dvh" not in ctx.text[ln_start: ln_end if ln_end != -1 else len(ctx.text)]:
                    out.append((ctx.line(m.start()), "style object 100vh with no dvh twin"))
    return out


FIELD_SEL = re.compile(r"(?:^|[\s>+~,(])(?:input|textarea|select)(?![\w-])")
NON_TEXT_TYPE = re.compile(r"\[type=[\"']?(checkbox|radio|range|color|file|image|button|submit|reset)", re.I)


def chk_ql11(ctx):
    out = []
    for r in ctx.rules:
        sels = [s for s in split_selectors(r.selector) if FIELD_SEL.search(" " + s) and not NON_TEXT_TYPE.search(s)]
        if not sels:
            continue
        for d in r.decls:
            if d.prop in ("font-size", "font"):
                px = font_size_of(d, ctx.vars)
                if px is not None and 0 < px < MIN_INPUT_PX:
                    out.append((d.line, "form field font size %gpx in %s is below %dpx (iOS Safari zooms the page on focus)" % (round(px, 2), sels[0][:50], MIN_INPUT_PX)))
    if ctx.kind != "css":
        for m in re.finditer(r"<(input|textarea|select)\b([^>]*)>", ctx.text, flags=re.S | re.I):
            attrs = m.group(2)
            if NON_TEXT_TYPE.search(attrs.replace("type=", "[type=")):
                continue
            cm = re.search(r"""class(?:Name)?\s*=\s*(?:"([^"]*)"|'([^']*)'|\{\s*[`'"]([^`'"]*)[`'"]\s*\})""", attrs)
            if not cm:
                continue
            cls = next(g for g in cm.groups() if g is not None)
            small = re.search(r"(?<![\w:-])text-(?:xs|sm)(?![\w-])", cls)
            arb = re.search(r"(?<![\w-])text-\[(\d*\.?\d+)(px|rem)\]", cls)
            if arb:
                px = float(arb.group(1)) * (16 if arb.group(2) == "rem" else 1)
                small = small or px < MIN_INPUT_PX
            if small:
                out.append((ctx.line(m.start()), "<%s> class sets a font size below %dpx (iOS Safari zooms on focus)" % (m.group(1).lower(), MIN_INPUT_PX)))
    return out


MOVE_PROPS = {"transform", "translate", "scale", "rotate", "zoom"}


def chk_ql12(ctx):
    out = []
    for r in ctx.rules:
        if r.kind == "frame" or ":hover" not in r.selector:
            continue
        if has_ctx(r, HOVER_MEDIA):
            continue
        for d in r.decls:
            if d.prop in MOVE_PROPS and d.value.strip().lower() not in ("none", "inherit", "initial", "unset"):
                out.append((d.line, "`%s` on :hover in %s is outside `@media (hover: hover)` (sticks after a touch)" % (d.prop, sel_label(r))))
                break
    return out


def chk_ql13(ctx):
    out = []
    if ctx.kind == "css":
        return out
    for m in re.finditer(r"user-scalable\s*=\s*(?:no|0)\b", ctx.text, flags=re.I):
        out.append((ctx.line(m.start()), "viewport `user-scalable=no` blocks pinch zoom (WCAG 1.4.4)"))
    for m in re.finditer(r"maximum-scale\s*=\s*1(?:\.0+)?(?![\d.])", ctx.text, flags=re.I):
        out.append((ctx.line(m.start()), "viewport `maximum-scale=1` blocks pinch zoom (WCAG 1.4.4)"))
    if ctx.kind == "jsx":
        for m in re.finditer(r"""\buserScalable\s*:\s*(?:false|['"]no['"])""", ctx.text):
            out.append((ctx.line(m.start()), "viewport `userScalable: false` blocks pinch zoom"))
        for m in re.finditer(r"\bmaximumScale\s*:\s*1(?![\d.])", ctx.text):
            out.append((ctx.line(m.start()), "viewport `maximumScale: 1` blocks pinch zoom"))
    return out


def chk_ql14(ctx):
    out = []
    pause = any(d.prop == "animation-play-state" and "paused" in d.value.lower() for r in ctx.rules for d in r.decls)
    visibility = bool(re.search(r"IntersectionObserver|visibilitychange|document\.hidden|animationPlayState", ctx.text))
    for r in ctx.rules:
        if r.kind == "frame" or MARQUEE_SEL.search(r.selector):
            continue                      # QL21 reports marquee / ticker rules
        for d in r.decls:
            if d.prop in ("animation", "-webkit-animation", "animation-iteration-count"):
                if re.search(r"\binfinite\b", d.value, re.I) and not d.value.strip().lower().startswith("none"):
                    if pause or visibility or STATE_SEL.search(r.selector):
                        continue
                    if has_ctx(r, r"prefers-reduced-motion\s*:\s*no-preference"):
                        pass  # a motion guard is not a stop condition
                    out.append((d.line, "`infinite` animation in %s has no stop condition (animation-play-state: paused rule, state selector, or IntersectionObserver / visibilitychange)" % sel_label(r)))
    return out


# ---- landing-page rules (QL15-QL21) ----------------------------------------
VOID_TAGS = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"}
TAG_RE = re.compile(r"""<(/?)([A-Za-z][\w:-]*)((?:"[^"]*"|'[^']*'|\{(?:[^{}]|\{[^{}]*\})*\}|[^>"'{])*)>""", re.S)
HERO_ATTR = re.compile(r"""(?:class(?:Name)?|id)\s*=\s*["'{`][^"'}`]*\bhero""", re.I)


def _blank_blocks(text):
    def blank(m):
        return m.group(1) + re.sub(r"[^\n]", " ", m.group(2)) + m.group(3)
    return re.sub(r"(<(?:script|style)\b[^>]*>)(.*?)(</(?:script|style)\s*>)", blank, text, flags=re.S | re.I)


def tags_with_stack(ctx, wanted):
    """Yield (offset, name, attrs, stack) for each opening tag named in `wanted`; stack = ancestors [(name, attrs)]."""
    text = _blank_blocks(ctx.text)
    stack = []
    for m in TAG_RE.finditer(text):
        closing, name, attrs = m.group(1), m.group(2).lower(), m.group(3)
        if closing:
            for i in range(len(stack) - 1, -1, -1):
                if stack[i][0] == name:
                    del stack[i:]
                    break
            continue
        if name in wanted:
            yield m.start(), name, attrs, list(stack)
        if name not in VOID_TAGS and not attrs.rstrip().endswith("/"):
            stack.append((name, attrs))


def _attr(attrs, name):
    return re.search(r"(?<![\w-])%s(?![\w-])" % name, attrs, re.I) is not None


def chk_ql15(ctx):
    if ctx.kind == "css":
        return []
    out, first = [], True
    for off, _name, attrs, stack in tags_with_stack(ctx, {"img"}):
        lazy = re.search(r"""(?<![\w-])loading\s*=\s*\{?\s*["'`]?lazy""", attrs, re.I)
        top = first or any(n == "header" or HERO_ATTR.search(a) for n, a in stack)
        first = False
        if lazy and top:
            out.append((ctx.line(off), 'loading="lazy" on an image at the top of the page (first image, or inside <header> / a hero); the LCP image must load eagerly'))
    return out


def chk_ql16(ctx):
    if ctx.kind == "css":
        return []
    out = []
    for off, _name, attrs, _stack in tags_with_stack(ctx, {"img"}):
        if re.search(r"aspect-ratio|(?<![\w-])aspect-|(?<![\w-])fill(?![\w-])", attrs, re.I):
            continue
        missing = [a for a in ("width", "height") if not re.search(r"(?<![\w-])%s\s*=" % a, attrs, re.I)]
        if missing:
            out.append((ctx.line(off), "<img> without %s (layout shift); set width and height or aspect-ratio" % " and ".join(missing)))
    return out


def chk_ql17(ctx):
    if ctx.kind == "css":
        return []
    out = []
    for off, _name, attrs, _stack in tags_with_stack(ctx, {"video"}):
        if not _attr(attrs, "autoplay") or re.search(r"autoplay\s*=\s*\{?\s*['\"]?false", attrs, re.I):
            continue
        missing = [a for a in ("muted", "playsinline") if not _attr(attrs, a)]
        if missing:
            out.append((ctx.line(off), "<video autoplay> without %s (browsers block it, iOS plays it fullscreen)" % " and ".join(missing)))
    return out


GUARD_SEL = re.compile(r"\.q-js|\.is-[\w-]+|\[data-|\[hidden|\[aria-|:hover|:focus|:active|:checked|:target|::|:disabled", re.I)
NOT_RE = re.compile(r":not\([^)]*\)", re.I)


def chk_ql18(ctx):
    out = []
    for r in ctx.rules:
        if r.kind != "rule" or r.at_stack:
            continue
        for d in r.decls:
            if d.prop == "opacity" and re.fullmatch(r"0(?:\.0+)?", d.value.strip()):
                sels = split_selectors(r.selector) or [r.selector]
                if all(GUARD_SEL.search(NOT_RE.sub("", s)) or ".q-js" in s for s in sels):
                    continue
                out.append((d.line, "`opacity: 0` in %s with no guard: content stays invisible if JS or the animation fails; scope it with `.q-js-*` / `[data-*]` or `@supports`" % sel_label(r)))
    return out


def chk_ql19(ctx):
    if ctx.kind == "css":
        return []
    out = []
    for m in re.finditer(r"""addEventListener\s*\(\s*['"`]scroll['"`]|\.on\(\s*['"]scroll['"]|(?<![\w-])onscroll\s*=""", ctx.text):
        out.append((ctx.line(m.start()), "scroll listener runs on the main thread for every scroll tick; use IntersectionObserver or scroll-driven CSS (inside @supports)"))
    return out


def chk_ql20(ctx):
    out = []
    for r in ctx.rules:
        if not HERO_SEL.search(r.selector):
            continue
        for d in r.decls:
            if re.search(r"(?<![\w.])100vh\b", d.value) and not VH_SKIP.match(d.prop):
                twin = any(o.prop == d.prop and re.search(r"\b\d*\.?\d+[dsl]vh\b", o.value) for o in r.decls)
                if not twin and not has_ctx(r, r"[dsl]vh"):
                    out.append((d.line, "hero rule %s uses `%s: %s`; use `100svh` (with a `100vh` line before it) and min-height" % (sel_label(r), d.prop, d.value.strip()[:30])))
    return out


def chk_ql21(ctx):
    out = []
    paused = False
    for r in ctx.rules:
        if re.search(r"marquee|ticker|is-paused|\[data-paused", r.selector, re.I):
            if re.search(r":hover|:focus-within|\.is-paused|\[data-paused", r.selector, re.I) or r.get("animation-play-state"):
                paused = True
    if paused:
        return out
    for r in ctx.rules:
        if r.kind == "frame" or not MARQUEE_SEL.search(r.selector):
            continue
        for d in r.decls:
            if d.prop in ("animation", "-webkit-animation", "animation-iteration-count") and re.search(r"\binfinite\b", d.value, re.I):
                out.append((d.line, "`infinite` animation on %s with no pause control (a :hover / .is-paused / animation-play-state rule and a pause button; WCAG 2.2.2)" % sel_label(r)))
    return out


# ---- run-level rule QL22 (R-TY3): form control inherits a small font from a class ---------------
FIELD_TAGS = ("input", "select", "textarea")
CLASS_ATTR = re.compile(r"""class(?:Name)?\s*=\s*(?:"([^"]*)"|'([^']*)'|\{\s*[`'"]([^`'"]*)[`'"]\s*\})""", re.I)


def _compounds(sel):
    """Split a selector into compound selectors (combinators dropped); brackets / parentheses stay whole."""
    out, buf, depth = [], [], 0
    for ch in sel.strip():
        if ch in "([":
            depth += 1
        elif ch in ")]":
            depth = max(0, depth - 1)
        if depth == 0 and (ch.isspace() or ch in ">+~"):
            if buf:
                out.append("".join(buf))
                buf = []
            continue
        buf.append(ch)
    if buf:
        out.append("".join(buf))
    return out


def _compound_tag(comp):
    m = re.match(r"[a-zA-Z][\w-]*", comp)
    return m.group(0).lower() if m else ""


def _compound_classes(comp):
    comp = re.sub(r"\[[^\]]*\]|:not\([^)]*\)|::?[\w-]+(?:\([^)]*\))?", "", comp)
    return re.findall(r"\.(-?[_a-zA-Z][\w-]*)", comp)


def _attr_classes(attrs):
    m = CLASS_ATTR.search(attrs)
    if not m:
        return []
    return next(g for g in m.groups() if g is not None).split()


def _to16(n, unit):
    n = float(n)
    return n if unit == "px" else n * 16          # 1rem = 1em = 16px for this rule


def _size16(decl, variables):
    """Font size of a font / font-size declaration in px; None = not a px / rem / em size (unknown or inherit)."""
    v = resolve(decl.value, variables).strip().lower()
    if decl.prop == "font":
        m = re.search(r"(?<![\w./-])(\d*\.?\d+)(px|rem|em)(?![\w%])", v)
        px = _to16(m.group(1), m.group(2)) if m else None
    elif v in ("xx-small", "x-small", "small"):
        px = 10.0
    else:
        m = re.match(r"^(?:clamp\(\s*)?(\d*\.?\d+)(px|rem|em)\b", v)
        px = _to16(m.group(1), m.group(2)) if m else None
    return px if px else None                       # 0 is not a size


def _inherit_tags(rules):
    tags = set()
    for r in rules:
        if r.kind != "rule" or not any(d.prop in ("font", "font-size") and d.value.strip().lower() == "inherit" for d in r.decls):
            continue
        for s in split_selectors(r.selector):
            comps = _compounds(s)
            if comps and _compound_tag(comps[-1]) in FIELD_TAGS:
                tags.add(_compound_tag(comps[-1]))
    return tags


def _control_has_size(rules, variables, tag, context):
    """Some rule gives this control (tag, with these classes around it) a size of 16px or more."""
    for r in rules:
        if r.kind != "rule":
            continue
        for s in split_selectors(r.selector):
            comps = _compounds(s)
            if not comps or _compound_tag(comps[-1]) != tag:
                continue
            if not {c for comp in comps for c in _compound_classes(comp)} <= context:
                continue
            for d in r.decls:
                if d.prop in ("font", "font-size") and d.value.strip().lower() != "inherit":
                    px = _size16(d, variables)
                    if px is None or px >= 16:
                        return True
    return False


def run_checks(ctxs, ignore=()):
    """Rules that need several files at once. Returns [(ctx, line, rule id, message)]."""
    if "QL22" in ignore or not ctxs:
        return []
    rules = [r for c in ctxs for r in c.rules]
    variables = ctxs[0].vars
    inherit = _inherit_tags(rules)
    if not inherit:
        return []
    smalls = []                                     # (ctx, decl, classes, size text)
    for c in ctxs:
        for r in c.rules:
            if r.kind != "rule":
                continue
            for s in split_selectors(r.selector):
                comps = _compounds(s)
                if not comps or _compound_tag(comps[-1]) in FIELD_TAGS:
                    continue
                classes = _compound_classes(comps[-1])
                if not classes:
                    continue
                for d in r.decls:
                    if d.prop in ("font", "font-size"):
                        px = _size16(d, variables)
                        if px is not None and px < 16:
                            smalls.append((c, d, classes, d.value.strip()[:24]))
    if not smalls:
        return []
    markup = [c for c in ctxs if c.kind in ("html", "jsx")]
    controls = []
    for c in markup:
        for off, name, attrs, stack in tags_with_stack(c, set(FIELD_TAGS)):
            if NON_TEXT_TYPE.search(attrs.replace("type=", "[type=")):
                continue
            controls.append((os.path.basename(c.path), c.line(off), name, set(_attr_classes(attrs)), {x for _n, a in stack for x in _attr_classes(a)}))
    out, seen = [], set()
    for c, d, classes, size in smalls:
        hits = []
        if markup:
            for fname, line, tag, own, ancestors in controls:
                hit = next((k for k in classes if k in ancestors), None)
                if tag in inherit and hit and not _control_has_size(rules, variables, tag, ancestors | own):
                    hits.append((hit, "the <%s> at %s:%d" % (tag, fname, line), tag))
        else:
            for r in rules:
                for s in split_selectors(r.selector):
                    comps = _compounds(s)
                    if len(comps) < 2 or r.kind != "rule":
                        continue
                    tag = _compound_tag(comps[-1])
                    above = {k for comp in comps[:-1] for k in _compound_classes(comp)}
                    hit = next((k for k in classes if k in above), None)
                    if tag in inherit and hit and not _control_has_size(rules, variables, tag, above | set(_compound_classes(comps[-1]))):
                        hits.append((hit, "the descendant rule `%s`" % " ".join(s.split()), tag))
        if not hits:
            continue
        key = (c.path, d.line, hits[0][0])
        if key in seen:
            continue
        seen.add(key)
        cls, where, tag = hits[0]
        more = " (+%d more)" % (len(hits) - 1) if len(hits) > 1 else ""
        out.append((c, d.line, "QL22", "`.%s` sets font-size %s and %s%s inherits it (font: inherit): controls under 16px make iOS Safari zoom on focus; "
                    "give the control its own size, e.g. `.%s %s{font-size:16px}` (R-TY3)" % (cls, size, where, more, cls, tag)))
    return out

CHECKS = {
    "QL01": chk_ql01, "QL02": chk_ql02, "QL03": chk_ql03, "QL04": chk_ql04, "QL05": chk_ql05,
    "QL06": chk_ql06, "QL07": chk_ql07, "QL08": chk_ql08, "QL09": chk_ql09, "QL10": chk_ql10,
    "QL11": chk_ql11, "QL12": chk_ql12, "QL13": chk_ql13, "QL14": chk_ql14,
    "QL15": chk_ql15, "QL16": chk_ql16, "QL17": chk_ql17, "QL18": chk_ql18, "QL19": chk_ql19,
    "QL20": chk_ql20, "QL21": chk_ql21,
    "QL23": chk_ql23, "QL24": chk_ql24, "QL25": chk_ql25,
}


# --------------------------------------------------------------------- driver
IGNORE_RE = re.compile(r"ui-lint-ignore\s*:?\s*((?:all|QL\d+)(?:\s*[, ]\s*(?:all|QL\d+))*)", re.I)


def ignored_lines(raw):
    """{line: set(rule ids)} from ui-lint-ignore comments (the comment covers its own line and the next)."""
    out = {}
    for m in IGNORE_RE.finditer(raw):
        ids = {x.upper() if x.lower() != "all" else "all" for x in re.findall(r"all|QL\d+", m.group(1), flags=re.I)}
        ln = line_of(raw, m.start())
        for target in (ln, ln + 1):
            out.setdefault(target, set()).update(ids)
    return out


def _lint_ctx(ctx, ignore):
    skip = ignored_lines(ctx.raw)
    findings = []
    for rid, fn in CHECKS.items():
        if rid in ignore:
            continue
        seen = set()
        for line, msg in fn(ctx):
            ids = skip.get(line, ())
            if rid in ids or "all" in ids or (rid, line, msg) in seen:
                continue
            seen.add((rid, line, msg))
            findings.append(Finding(ctx.path, line, rid, msg))
    return findings


def _lint_ctxs(ctxs, ignore):
    findings = []
    for ctx in ctxs:
        findings.extend(_lint_ctx(ctx, ignore))
    for ctx, line, rid, msg in run_checks(ctxs, ignore):
        ids = ignored_lines(ctx.raw).get(line, ())
        if rid not in ids and "all" not in ids:
            findings.append(Finding(ctx.path, line, rid, msg))
    findings.sort(key=lambda f: (f.path, f.line, f.rule, f.message))
    return findings


def lint_sources(sources, ignore=()):
    """Lint several sources as ONE run: [(path, kind, text)] -> sorted list of Finding (QL22 needs this)."""
    ctxs = [Ctx(p, k, t, {}) for p, k, t in sources]
    variables = build_vars([c.rules for c in ctxs])
    for c in ctxs:
        c.vars = variables
    return _lint_ctxs(ctxs, ignore)


def lint_source(text, kind, path="<memory>", variables=None, ignore=()):
    """Lint one source text. kind = 'css' | 'html' | 'jsx'. Returns a sorted list of Finding."""
    ctx = Ctx(path, kind, text, variables if variables is not None else {})
    if variables is None:
        ctx.vars = build_vars([ctx.rules])
    return _lint_ctxs([ctx], ignore)


def collect(paths):
    """Expand files / folders into (path, kind) pairs. Returns (pairs, problems)."""
    pairs, problems = [], []
    for p in paths:
        if os.path.isdir(p):
            for root, dirs, files in os.walk(p):
                dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
                for name in sorted(files):
                    ext = os.path.splitext(name)[1].lower()
                    if ext in EXTS and ".min." not in name.lower() and not name.lower().endswith(".d.ts"):
                        pairs.append((os.path.join(root, name), EXTS[ext]))
        elif os.path.isfile(p):
            ext = os.path.splitext(p)[1].lower()
            if ext in EXTS:
                pairs.append((p, EXTS[ext]))
            else:
                problems.append("skipped (not .css/.html/.jsx/.tsx/.js/.ts): %s" % p)
        else:
            problems.append("not found: %s" % p)
    return pairs, problems


def read_text(path):
    with open(path, "rb") as f:
        data = f.read()
    for enc in ("utf-8-sig", "utf-16", "cp1252"):
        try:
            return data.decode(enc)
        except UnicodeError:
            continue
    return data.decode("utf-8", errors="replace")


def lint_paths(paths, ignore=()):
    pairs, problems = collect(paths)
    sources = []
    for path, kind in pairs:
        try:
            sources.append((path, kind, read_text(path)))
        except OSError as e:
            problems.append("cannot read %s: %s" % (path, e))
    return lint_sources(sources, ignore), problems, len(sources)


def main(argv=None):
    ap = argparse.ArgumentParser(prog="ui_lint.py", description="Static check for Web Design visual-effect and responsive rules (QL01-QL25).")
    ap.add_argument("paths", nargs="*", help=".css / .html / .jsx / .tsx files or folders")
    ap.add_argument("--warn-only", action="store_true", help="print findings but exit 0")
    ap.add_argument("--ignore", default="", metavar="IDS", help="comma-separated rule ids to skip, e.g. QL06,QL07")
    ap.add_argument("--list-rules", action="store_true", help="print the rule ids and exit")
    args = ap.parse_args(argv)
    if args.list_rules:
        for rid, name in RULES.items():
            print("%s %s" % (rid, name))
        return 0
    if not args.paths:
        ap.print_usage(sys.stderr)
        print("ui_lint: give at least one file or folder", file=sys.stderr)
        return 2
    ignore = {x.strip().upper() for x in args.ignore.split(",") if x.strip()}
    bad = ignore - set(RULES)
    if bad:
        print("ui_lint: unknown rule id: %s" % ", ".join(sorted(bad)), file=sys.stderr)
        return 2
    findings, problems, n_files = lint_paths(args.paths, ignore)
    for msg in problems:
        print("ui_lint: " + msg, file=sys.stderr)
    if n_files == 0:
        print("ui_lint: no readable .css / .html / .jsx / .tsx / .js / .ts input", file=sys.stderr)
        return 2
    for f in sorted(findings, key=lambda x: (x.path, x.line, x.rule)):
        print("%s:%d %s %s: %s" % (f.path, f.line, f.rule, RULES[f.rule], f.message))
    print("ui_lint: %d finding(s) in %d file(s) checked" % (len(findings), n_files), file=sys.stderr)
    if findings and not args.warn_only:
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
