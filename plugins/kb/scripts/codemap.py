#!/usr/bin/env python3
"""codemap.py - offline code map for a knowledge base. Python 3.8+, standard library only.

Reads source trees (read-only) and writes, per project / sub:
  <out>/<project>/<sub>/code-map/INDEX.md      trees, modules, languages, unsupported files
  <out>/<project>/<sub>/code-map/<module>.md   module -> file -> class / function (signature, path:line)
  <out>/<project>/<sub>/code-map/SYMBOLS.md    every symbol A-Z (Ctrl+F)
  <out>/<project>/<sub>/symbols.json           flat symbol list (format codemap-symbols/1) for link rewriting
  <out>/_index/<project>.<sub>.symbols.json   machine index for `lookup` / `resolve`

Commands
  build    --out DIR  and either  --targets FILE  (a targets file, or a kb.config.json with a "codemap" key;
           default kb.config.json in the current folder)  or one tree on the command line:
           --project P --sub S --src DIR [--label L] [--kb-path PATH] [--alias PREFIX] [--module-depth N]
           [--exclude GLOB ...] [--title T]            [--root DIR] [--only project/sub]
  lookup   --index X.symbols.json --ref "path:line[-line]" [--alias KEY=VALUE ...] [--hint DIR ...]
  resolve  --index-dir DIR --in refs.jsonl --out result.jsonl
  export   --index X.symbols.json --out symbols.json   (flat list again from an index)
  check    --index X.symbols.json [--root DIR]   (self-check: symbol name present on its line)

Parsers (static scan, no compiler; results are candidates):
  C / C++ / Qt (.c .cc .cpp .cxx .h .hh .hpp .hxx .inl), C# (.cs), Python (.py, via ast),
  TypeScript / JavaScript (.ts .tsx .js .jsx .mjs .cjs .qs), PowerShell (.ps1 .psm1).
Other code files (.pyc, .bat, .sh, ...) are listed as unsupported, never guessed.
String literal contents never reach the output (signatures show "..." instead).
"""
from __future__ import annotations

import argparse
import ast
import fnmatch
import hashlib
import json
import os
import re
import sys
import warnings

VERSION = "1.1"
FORMAT = "codemap/1"
MAX_BYTES = 3 * 1024 * 1024
SIG_MAX = 200

LANG_BY_EXT = {
    ".c": "cpp", ".cc": "cpp", ".cpp": "cpp", ".cxx": "cpp", ".h": "cpp", ".hh": "cpp", ".hpp": "cpp",
    ".hxx": "cpp", ".inl": "cpp", ".ipp": "cpp",
    ".cs": "cs",
    ".py": "py", ".pyw": "py",
    ".ts": "js", ".tsx": "js", ".js": "js", ".jsx": "js", ".mjs": "js", ".cjs": "js", ".mts": "js",
    ".cts": "js", ".qs": "js",
    ".ps1": "ps1", ".psm1": "ps1",
}
LANG_NAME = {"cpp": "C/C++", "cs": "C#", "py": "Python", "js": "TS/JS", "ps1": "PowerShell"}
UNSUPPORTED_CODE = {
    ".pyc": "Python bytecode", ".pyo": "Python bytecode", ".bat": "Batch", ".cmd": "Batch", ".sh": "Shell",
    ".bash": "Shell", ".qml": "QML", ".vbs": "VBScript", ".vb": "VB.NET", ".sql": "SQL", ".java": "Java",
    ".kt": "Kotlin", ".go": "Go", ".rs": "Rust", ".fs": "F#", ".m": "Objective-C / MATLAB",
    ".mm": "Objective-C++", ".lua": "Lua", ".rb": "Ruby", ".php": "PHP", ".pl": "Perl", ".swift": "Swift",
    ".r": "R", ".scala": "Scala", ".groovy": "Groovy", ".asm": "Assembly", ".s": "Assembly", ".cu": "CUDA",
    ".cl": "OpenCL", ".glsl": "GLSL", ".frag": "GLSL", ".vert": "GLSL", ".hlsl": "HLSL",
    ".ipynb": "Jupyter notebook", ".awk": "awk", ".psd1": "PowerShell data",
}


# --------------------------------------------------------------------------------------------- blanking
def _keep_quotes(m):
    s = m.group(0)
    if s.startswith(("//", "/*")):
        return re.sub(r"[^\n]", " ", s)
    return "".join(ch if ch in "\n\"'`" else " " for ch in s)


CPP_TOKENS = re.compile(
    r'//[^\n]*|/\*.*?(?:\*/|\Z)'
    r'|(?<![\w])(?:u8|u|U|L)?R"([^()\\\s"]{0,16})\(.*?\)\1"'
    r'|"(?:\\.|[^"\\\n])*"?'
    r"|(?<![0-9])'(?:\\.|[^'\\\n])*'?", re.S)
CS_TOKENS = re.compile(
    r'//[^\n]*|/\*.*?(?:\*/|\Z)|"""(?:.|\n)*?"""'
    r'|(?:\$@|@\$|@)"(?:""|[^"])*"'
    r'|\$?"(?:\\.|[^"\\\n])*"?'
    r"|'(?:\\.|[^'\\\n])*'?", re.S)


def blank_cpp(text):
    return CPP_TOKENS.sub(_keep_quotes, text)


def blank_cs(text):
    return CS_TOKENS.sub(_keep_quotes, text)


REGEX_PREV = set("(,=:[!&|?{};+-*%~^")
REGEX_WORDS = {"return", "typeof", "case", "do", "else", "in", "of", "yield", "await", "void", "delete", "instanceof"}


def blank_js(text):
    """Comments, strings, template literals (with ${...}) and regex literals -> spaces; newlines kept."""
    out = list(text)
    n = len(text)

    def wipe(a, b):
        for k in range(a, min(b, n)):
            if out[k] != "\n":
                out[k] = " "

    def prev_sig(i):
        j = i - 1
        while j >= 0 and text[j] in " \t\r\n":
            j -= 1
        if j < 0:
            return "", ""
        if text[j].isalnum() or text[j] in "_$":
            k = j
            while k >= 0 and (text[k].isalnum() or text[k] in "_$"):
                k -= 1
            return text[j], text[k + 1:j + 1]
        return text[j], ""

    def skip_string(i, q):  # returns index after closing quote (or at newline)
        j = i + 1
        while j < n:
            ch = text[j]
            if ch == "\\":
                j += 2
                continue
            if ch == q:
                return j + 1
            if ch == "\n":
                return j
            j += 1
        return n

    def skip_template(i):  # i at backtick
        j = i + 1
        while j < n:
            ch = text[j]
            if ch == "\\":
                j += 2
                continue
            if ch == "`":
                return j + 1
            if ch == "$" and j + 1 < n and text[j + 1] == "{":
                j = skip_code(j + 2)
                continue
            j += 1
        return n

    def regex_end(i):  # text[i] == '/': index after a regex literal, or None
        p, word = prev_sig(i)
        if not (p == "" or p in REGEX_PREV or word in REGEX_WORDS):
            return None
        j = i + 1
        in_cls = False
        while j < n and text[j] != "\n":
            c2 = text[j]
            if c2 == "\\":
                j += 2
                continue
            if c2 == "[":
                in_cls = True
            elif c2 == "]":
                in_cls = False
            elif c2 == "/" and not in_cls:
                return j + 1
            j += 1
        return None

    def skip_code(i):  # inside ${ ... } until the matching }
        depth = 0
        j = i
        while j < n:
            ch = text[j]
            if ch == "/" and j + 1 < n and text[j + 1] not in "/*":
                e = regex_end(j)
                if e is not None:
                    j = e
                    continue
            if ch in "'\"":
                j = skip_string(j, ch)
                continue
            if ch == "`":
                j = skip_template(j)
                continue
            if ch == "/" and j + 1 < n and text[j + 1] == "/":
                e = text.find("\n", j)
                j = n if e < 0 else e
                continue
            if ch == "/" and j + 1 < n and text[j + 1] == "*":
                e = text.find("*/", j + 2)
                j = n if e < 0 else e + 2
                continue
            if ch == "{":
                depth += 1
            elif ch == "}":
                if depth == 0:
                    return j + 1
                depth -= 1
            j += 1
        return n

    i = 0
    while i < n:
        ch = text[i]
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            e = text.find("\n", i)
            e = n if e < 0 else e
            wipe(i, e)
            i = e
            continue
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            e = text.find("*/", i + 2)
            e = n if e < 0 else e + 2
            wipe(i, e)
            i = e
            continue
        if ch in "'\"":
            if ch == "'" and i > 0 and (text[i - 1].isalnum()):
                i += 1  # JSX text apostrophe (don't) - not a string start
                continue
            e = skip_string(i, ch)
            wipe(i + 1, e - 1 if e > i + 1 and text[e - 1] == ch else e)
            i = e
            continue
        if ch == "`":
            e = skip_template(i)
            wipe(i + 1, e - 1)
            i = e
            continue
        if ch == "/":
            e = regex_end(i)
            if e is not None:
                wipe(i + 1, e - 1)
                i = e
                continue
        i += 1
    return "".join(out)


# --------------------------------------------------------------------------------------------- preprocessor
DEFINE = re.compile(r"^\s*#\s*define\s+([A-Za-z_]\w*)(\([^)]*\))?")
DIRECTIVE = re.compile(r"^\s*#\s*(\w+)")
IF_ZERO = re.compile(r"^\s*#\s*if\s+(?:0|false)\b")


def preprocess(lines, lang, syms):
    """Blank preprocessor lines; keep only the first live branch of #if/#elif/#else; record #define (C/C++)."""
    stack = []  # [live, taken]
    out = list(lines)
    i = 0
    total = len(lines)
    while i < total:
        s = lines[i]
        if s.lstrip().startswith("#"):
            j = i
            while j + 1 < total and lines[j].rstrip().endswith("\\"):
                j += 1
            m = DIRECTIVE.match(s)
            d = m.group(1) if m else ""
            if d in ("if", "ifdef", "ifndef"):
                zero = bool(IF_ZERO.match(s))
                stack.append([not zero, not zero])
            elif d in ("elif", "else") and stack:
                if stack[-1][1]:
                    stack[-1][0] = False
                else:
                    stack[-1][0] = True
                    stack[-1][1] = True
            elif d == "endif" and stack:
                stack.pop()
            elif d == "define" and lang == "cpp" and all(x[0] for x in stack):
                md = DEFINE.match(s)
                if md:
                    name, args = md.group(1), md.group(2) or ""
                    syms.append(sym(name, "macro", i + 1, i + 1, j + 1, "#define " + name + _clean_sig(args)))
            for k in range(i, j + 1):
                out[k] = ""
            i = j + 1
            continue
        if stack and not all(x[0] for x in stack):
            out[i] = ""
        i += 1
    return out


# --------------------------------------------------------------------------------------------- helpers
def sym(qual, kind, line, begin, end, sig):
    return {"name": qual, "kind": kind, "line": line, "begin": begin, "end": end, "sig": sig}


def _clean_sig(s):
    s = re.sub(r'"\s*"', '"…"', s)
    s = re.sub(r"'\s*'", "'…'", s)
    s = re.sub(r"`\s*`", "`…`", s)
    s = re.sub(r"\s+", " ", s).strip()
    s = s.replace(" ,", ",").replace("( ", "(").replace(" )", ")")
    if len(s) > SIG_MAX:
        s = s[:SIG_MAX - 1].rstrip() + "…"
    return s


def match_close(s, i, op, cl):
    """Index of the bracket closing the one at s[i]; None if unbalanced."""
    depth = 0
    for j in range(i, len(s)):
        ch = s[j]
        if ch == op:
            depth += 1
        elif ch == cl:
            depth -= 1
            if depth == 0:
                return j
    return None


def skip_angles_back(s, end):
    """s[end-1] == '>' : index of the matching '<' scanning backwards; None if not found."""
    depth = 0
    for j in range(end - 1, -1, -1):
        ch = s[j]
        if ch == ">":
            depth += 1
        elif ch == "<":
            depth -= 1
            if depth == 0:
                return j
        elif ch in ";{}":
            return None
    return None


def depth0_find(s, start, chars):
    """First index >= start of a char in chars at paren / bracket / angle(<...>) depth 0."""
    d = 0
    for j in range(start, len(s)):
        ch = s[j]
        if ch in "([":
            d += 1
        elif ch in ")]":
            d -= 1
        elif d == 0 and ch in chars:
            return j
    return -1


NONFUNC = {"if", "for", "while", "switch", "catch", "return", "sizeof", "alignof", "using", "lock", "foreach",
           "fixed", "new", "throw", "typeof", "delete", "case", "else", "do", "goto", "co_return", "co_await",
           "await", "emit", "Q_EMIT", "foreach", "Q_FOREACH", "forever", "static_assert", "defined", "nameof",
           "default", "checked", "unchecked", "yield", "in", "of", "function", "constexpr"}
SKIPCALL = {"decltype", "alignas", "__declspec", "__attribute__", "noexcept", "throw", "Q_DECL_DEPRECATED_X",
            "Q_DECL_DEPRECATED", "Q_REQUIRED_RESULT", "Q_INVOKABLE"}
OPERATOR_TAIL = re.compile(
    r"((?:[A-Za-z_]\w*\s*(?:<[^<>;{}]*>)?\s*::\s*)*operator\s*(?:\(\s*\)|\[\s*\]|new\s*\[\s*\]|delete\s*\[\s*\]"
    r"|new\b|delete\b|\"\s*\"\s*\w+|[^\w\s(]+|[A-Za-z_][\w:<>\s*&]*?))\s*$")
NAME_TAIL = re.compile(r"((?:[A-Za-z_$][\w$]*\s*(?:<[^()<>;{}]*(?:<[^()<>;{}]*>[^()<>;{}]*)*>)?\s*::\s*)*~?\s*[A-Za-z_$][\w$]*)\s*$")
CPP_REM = re.compile(
    r"^(?:(?:const|volatile|noexcept(?:\s*\([^)]*\))?|override|final|mutable|throw\s*\([^)]*\)|&&|&|"
    r"->\s*[^:{=]+?|=\s*(?:0|default|delete)|Q_DECL_\w+|[A-Z][A-Z0-9_]+)\s*)*(?::(?!:).*)?$", re.S)
CS_REM = re.compile(r"^(?::\s*(?:base|this)\s*\(.*\))?\s*(?:where\s+.+)?$", re.S)
JS_REM = re.compile(r"^(?::\s*.+)?$", re.S)
LITERAL_ARG = re.compile(r"^(?:[-+]?\d[\w.']*|\"…\"|'…'|\"\s*\"|'\s*'|true|false|nullptr|NULL|this|&\w.*|[\w:]*::[\w:]+|\w+\.\w.*|\w+->\w.*)$")


def find_func(s, start, lang):
    """(name, name_pos, open_paren, close_paren) of a function head inside s[start:]; None if not a function."""
    i = start
    n = len(s)
    while i < n:
        ch = s[i]
        if ch == "(":
            pre = s[start:i]
            if re.search(r"\boperator\s*$", pre) and re.match(r"\(\s*\)", s[i:]):
                cl = match_close(s, i, "(", ")")
                if cl is None:
                    return None
                i = cl + 1
                continue
            mo = OPERATOR_TAIL.search(pre) if "operator" in pre else None
            if mo:
                name, npos = mo.group(1), start + mo.start(1)
            else:
                core = pre.rstrip()
                if core.endswith(">"):
                    lt = skip_angles_back(core, len(core))
                    if lt is None:
                        return None
                    core = core[:lt].rstrip()
                m = NAME_TAIL.search(core)
                if not m:
                    return None
                name, npos = m.group(1), start + m.start(1)
                last = re.sub(r".*::", "", name).replace("~", "").strip()
                if last in SKIPCALL:
                    cl = match_close(s, i, "(", ")")
                    if cl is None:
                        return None
                    i = cl + 1
                    continue
                if last in NONFUNC:
                    return None
            cl = match_close(s, i, "(", ")")
            if cl is None:
                return None
            return re.sub(r"\s+", "", name) if "operator" not in name else re.sub(r"\s+", " ", name).strip(), npos, i, cl
        if ch == "=" and lang != "js":
            nxt = s[i + 1:i + 2]
            prv = s[i - 1:i]
            if nxt not in "=>" and prv not in "=!<>+-*/%&|^" and not re.search(r"operator\s*$", s[start:i]):
                return None
        if ch in "{;":
            return None
        i += 1
    return None


MODS = r"(?:(?:public|private|protected|internal|static|sealed|abstract|partial|readonly|unsafe|new|file|ref|export|default|declare|typedef|final|inline|extern)\s+)*"
TYPE_HEAD = re.compile(r"^" + MODS + r"(class|struct|union|interface|enum|record|namespace|module)\b(.*)$", re.S)
ACCESS = re.compile(r"^(?:public|private|protected|internal|signals|slots|Q_SIGNALS|Q_SLOTS)(?:\s+(?:slots|Q_SLOTS))?$")
QT_MACRO = re.compile(r"\s*(?:Q_[A-Z_0-9]+|QT_[A-Z_0-9]+|Q_DECL_[A-Z_0-9]+)\b\s*")
ALLCAPS_CALL = re.compile(r"\s*[A-Z][A-Z0-9_]{2,}\s*\(")


def strip_prefix(s, lang):
    """Return (code_start, begin_pos): code_start skips macros, attributes, template<...>; begin_pos skips macros only."""
    i = 0
    begin = None
    n = len(s)
    while True:
        while i < n and s[i] in " \t\r\n":
            i += 1
        if i >= n:
            return n, n if begin is None else begin
        rest = s[i:]
        m = QT_MACRO.match(rest)
        if m and lang == "cpp":
            j = i + m.end()
            if j < n and s[j] == "(":
                cl = match_close(s, j, "(", ")")
                if cl is None:
                    return i, i if begin is None else begin
                j = cl + 1
            if s[j:].strip():
                i = j
                continue
        m = ALLCAPS_CALL.match(rest)
        if m and lang == "cpp":
            j = i + m.end() - 1
            cl = match_close(s, j, "(", ")")
            if cl is not None and re.match(r"\s*[A-Za-z_~]", s[cl + 1:]):
                i = cl + 1
                continue
        if begin is None:
            begin = i
        if lang == "cpp" and rest.startswith("[["):
            cl = s.find("]]", i)
            if cl < 0:
                return i, begin
            i = cl + 2
            continue
        if lang == "cpp" and re.match(r"template\s*<", rest):
            lt = s.index("<", i)
            d = 0
            j = lt
            while j < n:
                if s[j] == "<":
                    d += 1
                elif s[j] == ">":
                    d -= 1
                    if d == 0:
                        break
                j += 1
            i = j + 1
            continue
        if lang == "cpp" and re.match(r"extern\s+\"\s*\"", rest):
            return i, begin
        if lang == "cpp" and re.match(r"(?:__declspec|__attribute__)\s*\(", rest):
            j = s.index("(", i)
            cl = match_close(s, j, "(", ")")
            i = n if cl is None else cl + 1
            continue
        if lang == "cs" and rest.startswith("["):
            cl = match_close(s, i, "[", "]")
            if cl is None:
                return i, begin
            i = cl + 1
            continue
        if lang == "js" and rest.startswith("@"):
            m = re.match(r"@[\w$.]+", rest)
            j = i + (m.end() if m else 1)
            if j < n and s[j] == "(":
                cl = match_close(s, j, "(", ")")
                j = n if cl is None else cl + 1
            i = j
            continue
        return i, begin


def type_name(kw, tail, lang):
    t = tail
    if kw == "enum":
        t = re.sub(r"^\s*(?:class|struct)\b", "", t)
    if kw == "record":
        t = re.sub(r"^\s*(?:class|struct)\b", "", t)
    cut = len(t)
    for pat in (r"(?<!:):(?!:)", r"\bextends\b", r"\bimplements\b", r"\bwhere\b", r"\(", r"<", r"="):
        m = re.search(pat, t)
        if m and m.start() < cut:
            cut = m.start()
    toks = re.findall(r"[A-Za-z_$][\w$.:]*", t[:cut])
    toks = [x for x in toks if x not in ("final", "sealed", "abstract", "alignas")]
    if len(toks) > 1:
        toks = [x for x in toks if not re.fullmatch(r"[A-Z][A-Z0-9_]+", x)] or toks
    return toks[-1] if toks else None


def line_at(hl, pos):
    if not hl:
        return 0
    return hl[min(max(pos, 0), len(hl) - 1)]


# --------------------------------------------------------------------------------------------- C-family scanner
JS_NEW_STMT = re.compile(r"^\s*(?:export|import|const|let|var|function|class|interface|type|enum|async|abstract|declare|namespace|module|@|if|for|while|switch|try|return|throw|do)\b|^\s*@")
JS_COL0 = re.compile(r"^(?:export\s|import\s|function\s|class\s|interface\s|type\s|enum\s|const\s|let\s|var\s|declare\s|abstract\s|async\s+function)")
JS_MEMBER_START = re.compile(r"^\s*(?:(?:public|private|protected|static|readonly|abstract|override|async|declare|get|set|accessor)\s+)*\*?\s*[#\w$]+\s*[?!]?\s*[(<:=]")
JS_FUNC = re.compile(r"^(?:async\s+)?function\s*\*?\s*([\w$]+)?\s*")
JS_MEMBER = re.compile(r"^((?:(?:public|private|protected|static|readonly|abstract|override|async|declare|accessor)\s+)*)(?:(get|set)\s+)?\*?\s*([#\w$]+)\s*[?!]?\s*(?:<[^()]*>)?\s*\(")
JS_ARROW_RHS = re.compile(r"^\s*(?:async\s+)?(?:function\b|(?:<[^()]*>)?\s*\([^()]*(?:\([^()]*\)[^()]*)*\)\s*(?::[^=]+)?=>|[\w$]+\s*=>)", re.S)
JS_VAR = re.compile(r"^(?:export\s+)?(?:declare\s+)?(?:const|let|var)\s+([\w$]+)\s*(?::[^=]+)?=?", re.S)
JS_ASSIGN_FN = re.compile(r"^([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)\s*=(?!=)\s*")
JS_TYPE = re.compile(r"^(?:export\s+)?(?:declare\s+)?type\s+([\w$]+)")
JS_DECL_FN = re.compile(r"^(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:async\s+)?function\s*\*?\s*([\w$]+)")
JS_PROP_ARROW = re.compile(r"^((?:(?:public|private|protected|static|readonly|override|declare)\s+)*)([#\w$]+)\s*[?!]?\s*(?::[^=]+)?=\s*(?=(?:async\s+)?(?:\(|[\w$]+\s*=>|function\b))", re.S)
JS_ABSTRACT = re.compile(r"^((?:(?:public|private|protected|static|abstract|override|declare)\s+)*)([#\w$]+)\s*[?!]?\s*(?:<[^()]*>)?\s*\(")


class CScanner:
    def __init__(self, text, lang):
        self.lang = lang
        self.syms = []
        self.partial = False
        if lang == "cpp":
            b = blank_cpp(text)
        elif lang == "cs":
            b = blank_cs(text)
        else:
            b = blank_js(text)
        lines = b.split("\n")
        if lang in ("cpp", "cs"):
            lines = preprocess(lines, lang, self.syms)
        self.lines = lines
        self.text = "\n".join(lines)
        self.raw_lines = text.split("\n")

    # frames: dict(k='scope'|'opaque', sym=index|None, qual=[..], cls=name|None, d=int, ns_like=bool)
    def run(self):
        text, lang = self.text, self.lang
        n = len(text)
        stack = [{"k": "scope", "sym": None, "qual": [], "cls": None, "type": "file"}]
        self.stack = stack
        hdr = []
        hl = []
        paren = 0
        hb = 0
        head_cut = None
        line = 1
        i = 0
        brace_re = re.compile(r"[{}\n]")

        def reset():
            nonlocal hdr, hl, paren, hb, head_cut
            hdr, hl, paren, hb, head_cut = [], [], 0, 0, None

        while i < n:
            top = stack[-1]
            if top["k"] == "opaque":
                m = brace_re.search(text, i)
                if not m:
                    break
                i = m.start()
                ch = text[i]
                if ch == "{":
                    top["d"] += 1
                elif ch == "}":
                    top["d"] -= 1
                    if top["d"] == 0:
                        self.close(line)
                        reset()
                else:
                    line += 1
                    if lang == "js":
                        self.js_newline(line, hdr, hl, paren, hb, head_cut, reset)
                i += 1
                continue
            ch = text[i]
            if ch == "\n":
                line += 1
                if lang == "js":
                    if self.js_newline(line, hdr, hl, paren, hb, head_cut, reset):
                        i += 1
                        continue
                hdr.append(" ")
                hl.append(line)
                i += 1
                continue
            if ch in "([":
                paren += 1
            elif ch in ")]":
                paren = max(0, paren - 1)
            elif ch == "{":
                if paren > 0 or hb > 0:
                    hb += 1
                else:
                    s = "".join(hdr)
                    act = self.on_open(s, hl, line)
                    if act == "hb":
                        head_cut = len(hdr)
                        hb = 1
                    else:
                        reset()
                        i += 1
                        continue
            elif ch == "}":
                if hb > 0:
                    hb -= 1
                else:
                    if len(stack) > 1:
                        self.close(line)
                    else:
                        self.partial = True
                    reset()
                    i += 1
                    continue
            elif ch == ";" and paren == 0 and hb == 0:
                s = "".join(hdr)
                self.on_stmt(s, hl, line, head_cut)
                reset()
                i += 1
                continue
            elif ch == ":" and lang == "cpp" and paren == 0 and hb == 0 and text[i + 1:i + 2] != ":" and text[i - 1:i] != ":":
                s = "".join(hdr)
                st, _ = strip_prefix(s, "cpp")
                if ACCESS.match(s[st:].strip()):
                    reset()
                    i += 1
                    continue
            hdr.append(ch)
            hl.append(line)
            i += 1
        last = len(self.lines)
        if hdr and "".join(hdr).strip() and lang == "js":
            self.on_stmt("".join(hdr), hl, last, head_cut)
        if len(stack) > 1:
            self.partial = True
            while len(stack) > 1:
                self.close(last)
        return self.syms

    def js_newline(self, line, hdr, hl, paren, hb, head_cut, reset):
        """JS: resync on a column-0 declaration; finalize a statement without ';' (ASI). True if handled."""
        nxt = self.lines[line - 1] if line - 1 < len(self.lines) else ""
        stack = self.stack
        if JS_COL0.match(nxt) and (len(stack) > 1 or paren > 0 or hb > 0):
            if hb > 0 and len(stack) == 1 and paren == 0 and head_cut is not None:
                pass  # multi-line statement; column-0 text inside a template is blanked, so this is a real break
            self.partial = True
            if "".join(hdr).strip() and len(stack) == 1:
                self.on_stmt("".join(hdr), hl, line - 1, head_cut)
            while len(stack) > 1:
                self.close(line - 1)
            reset()
            return True
        top = stack[-1]
        if top["k"] == "scope" and paren == 0 and hb == 0 and "".join(hdr).strip():
            in_class = top.get("type") == "class"
            col0 = top.get("type") == "file" and re.match(r"^[A-Za-z_$@]", nxt)
            if col0 or JS_NEW_STMT.match(nxt) or (in_class and JS_MEMBER_START.match(nxt)) or (nxt.startswith("}") and in_class):
                prev = "".join(hdr).rstrip()
                if prev and prev[-1] not in ",(=+-*/&|?:.<[" and not prev.endswith("=>"):
                    self.on_stmt("".join(hdr), hl, line - 1, head_cut)
                    reset()
                    return True
        return False

    def push(self, k, symidx=None, qual_add=None, cls=None, typ="other"):
        top = self.stack[-1]
        q = list(top["qual"]) + (qual_add or [])
        self.stack.append({"k": k, "sym": symidx, "qual": q, "cls": cls if cls is not None else (top["cls"] if k == "scope" and typ == "ns" else None), "type": typ, "d": 1})

    def close(self, line):
        fr = self.stack.pop()
        if fr["sym"] is not None:
            self.syms[fr["sym"]]["end"] = line

    def add(self, qual, kind, line, begin, end, sig):
        self.syms.append(sym(qual, kind, line, begin, end, sig))
        return len(self.syms) - 1

    def qualname(self, name):
        q = self.stack[-1]["qual"]
        sep = "." if self.lang in ("cs", "js") else "::"
        return sep.join(q + [name]) if q else name

    # ---- open brace at scope level
    def on_open(self, s, hl, line):
        lang = self.lang
        top = self.stack[-1]
        st, bg = strip_prefix(s, lang)
        body = s[st:]
        if not body.strip():
            self.push("opaque")
            return None
        begin = line_at(hl, bg)
        if lang == "cpp" and re.match(r"extern\s+\"\s*\"\s*$", body):
            self.push("scope", typ="ns")
            return None
        if lang == "js" and re.match(r"^declare\s+global\s*$", body.strip()):
            self.push("scope", typ="ns")
            return None
        mt = TYPE_HEAD.match(body)
        if mt and (mt.group(1) in ("namespace", "module", "record") or "(" not in mt.group(2)):
            kw = mt.group(1)
            if lang == "js" and kw == "module" and not re.match(r"\s*[\w$.\"']", mt.group(2)):
                mt = None
            if mt:
                name = type_name(kw, mt.group(2), lang)
                if kw in ("namespace", "module"):
                    if not name:
                        self.push("scope", typ="ns")
                        return None
                    npos = st + body.find(name.split("::")[0].split(".")[0], mt.start(2))
                    idx = self.add(self.qualname(name), "namespace", line_at(hl, npos), begin, line, _clean_sig(kw + " " + name))
                    self.push("scope", idx, re.split(r"::|\.", name), typ="ns")
                    return None
                if not name:
                    self.push("scope" if kw != "enum" else "opaque", typ="class")
                    return None
                npos = st + mt.start(2) + mt.group(2).find(name)
                head = _clean_sig(body[:depth0_find(body, 0, "{")] if "{" in body else body)
                idx = self.add(self.qualname(name), kw, line_at(hl, npos), begin, line, head)
                if kw == "enum":
                    self.push("opaque", idx)
                else:
                    self.push("scope", idx, [name], cls=name, typ="class")
                return None
        if lang == "js":
            return self.js_open(s, st, body, hl, line, begin)
        f = find_func(s, st, lang)
        if f:
            name, npos, op, cl = f
            rem = s[cl + 1:]
            remok = (CPP_REM if lang == "cpp" else CS_REM).match(rem.strip())
            if remok:
                prefix = s[st:npos].strip()
                if self.func_ok(name, prefix, top):
                    # C++ ctor init list with brace-init members: keep reading the header
                    if lang == "cpp" and re.match(r"\s*:(?!:)", rem) and re.search(r"[\w>]\s*$", rem):
                        return "hb"
                    kind = self.func_kind(name, top)
                    sig = _clean_sig(s[st:cl + 1] + " " + re.split(r"(?<!:):(?!:)|\bwhere\b", rem)[0])
                    idx = self.add(self.qualname(name), kind, line_at(hl, npos), begin, line, sig)
                    self.push("opaque", idx)
                    return None
            elif lang == "cpp" and re.match(r"\s*:(?!:)", rem):
                pass
        # C# property / indexer / event block
        if lang == "cs" and top.get("type") == "class" and "(" not in body and "=" not in body:
            m = re.match(r"^[\w<>\[\],.?:\s]+?\s+([A-Za-z_]\w*)\s*$", body)
            if m:
                idx = self.add(self.qualname(m.group(1)), "property", line_at(hl, st + m.start(1)), begin, line, _clean_sig(body))
                self.push("opaque", idx)
                return None
        # C++ ctor whose init list is complete only now (hb finished): handled at the final '{'
        if lang == "cpp":
            m = re.search(r"\)\s*(?:noexcept\s*)?:(?!:)", s)
            if m:
                f = find_func(s[:m.end() - 1] + " ", st, lang)
                if f:
                    name, npos, op, cl = f
                    prefix = s[st:npos].strip()
                    if self.func_ok(name, prefix, top):
                        kind = self.func_kind(name, top)
                        idx = self.add(self.qualname(name), kind, line_at(hl, npos), begin, line, _clean_sig(s[st:cl + 1]))
                        self.push("opaque", idx)
                        return None
        self.push("opaque")
        return None

    def func_ok(self, name, prefix, top):
        last = re.sub(r".*::", "", name)
        if re.search(r"\b(?:return|else|case|throw|goto|new|delete|co_return)\b", prefix) or "=" in prefix:
            return False
        if prefix == "" or prefix in ("explicit", "virtual", "inline", "constexpr", "static", "public", "private",
                                      "protected", "internal", "explicit constexpr", "Q_INVOKABLE"):
            if self.lang == "cs":
                return last == top.get("cls") or prefix != "" or "~" in name
            if "::" in name:
                parts = [p.replace("~", "") for p in name.split("::")]
                return "~" in name or parts[-1] == parts[-2] or prefix != ""
            if top.get("cls") and last.replace("~", "") == top["cls"]:
                return True
            return prefix != "" and not re.fullmatch(r"[A-Z][A-Z0-9_]+", last)
        if re.fullmatch(r"[A-Z][A-Z0-9_]+", last) and re.fullmatch(r"[A-Z][A-Z0-9_]+(?:\s+[A-Z][A-Z0-9_]+)*", prefix):
            return False
        return True

    def func_kind(self, name, top):
        parts = re.split(r"::|\.", name)
        last = parts[-1]
        cls = parts[-2] if len(parts) > 1 else top.get("cls")
        if last.startswith("~"):
            return "dtor"
        if cls and last == cls:
            return "ctor"
        if len(parts) > 1 or top.get("cls"):
            return "method"
        return "func"

    # ---- statement end at scope level
    def on_stmt(self, s, hl, line, head_cut):
        lang = self.lang
        top = self.stack[-1]
        if lang == "js":
            return self.js_stmt(s, hl, line, head_cut)
        st, bg = strip_prefix(s, lang)
        body = s[st:].strip()
        if not body:
            return
        begin = line_at(hl, bg)
        if lang == "cs":
            m = re.match(r"^(?:file\s+)?namespace\s+([\w.]+)$", body)
            if m:
                top["qual"] = top["qual"] + m.group(1).split(".")
                self.add(m.group(1), "namespace", line_at(hl, st), begin, len(self.lines), "namespace " + m.group(1))
                return
        if re.match(r"^(?:friend|using\s+namespace|class\s+\w+$|struct\s+\w+$|enum\s+(?:class\s+)?\w+$)", body):
            return
        m = re.match(r"^(?:template\s*<.*>\s*)?using\s+([A-Za-z_]\w*)\s*=", body, re.S)
        if m:
            self.add(self.qualname(m.group(1)), "type", line_at(hl, st + s[st:].find(m.group(1))), begin, line, _clean_sig(body.split("=")[0]))
            return
        if body.startswith("typedef"):
            m = re.search(r"\(\s*\*\s*([A-Za-z_]\w*)\s*\)\s*\(", body) or re.search(r"([A-Za-z_]\w*)\s*(?:\[[^\]]*\])?\s*$", body)
            if m:
                self.add(self.qualname(m.group(1)), "type", line_at(hl, st + s[st:].find(m.group(1))), begin, line, _clean_sig("typedef … " + m.group(1)))
            return
        work = s
        arrow = None
        if lang == "cs":
            a = depth0_find(s, st, "=")
            if a >= 0 and s[a:a + 2] == "=>":
                arrow = a
                work = s[:a]
        f = find_func(work + " ", st, lang)
        if f:
            name, npos, op, cl = f
            rem = work[cl + 1:]
            ok = (CPP_REM if lang == "cpp" else CS_REM).match(rem.strip())
            prefix = s[st:npos].strip()
            if ok and self.func_ok(name, prefix, top):
                params = s[op + 1:cl].strip()
                if arrow is None and prefix and "::" not in name and not top.get("cls") and self.looks_like_args(params):
                    return
                if arrow is None and prefix and top.get("cls") and self.looks_like_args(params) and params:
                    return
                kind = "decl" if arrow is None else self.func_kind(name, top)
                if lang == "cs" and re.search(r"\bdelegate\b", prefix):
                    kind = "delegate"
                self.add(self.qualname(name), kind, line_at(hl, npos), begin, line, _clean_sig(s[st:cl + 1] + " " + re.split(r"(?<!:):(?!:)|\bwhere\b", rem)[0]))
                return
        if lang == "cs" and arrow is not None and top.get("type") == "class":
            m = re.match(r"^[\w<>\[\],.?:\s]+?\s+([A-Za-z_]\w*)\s*$", s[st:arrow].strip())
            if m:
                self.add(self.qualname(m.group(1)), "property", line_at(hl, st + s[st:].find(m.group(1))), begin, line, _clean_sig(s[st:arrow]))

    @staticmethod
    def looks_like_args(params):
        if not params or params == "void":
            return False
        parts, d, cur = [], 0, ""
        for ch in params:
            if ch in "(<[{":
                d += 1
            elif ch in ")>]}":
                d -= 1
            if ch == "," and d == 0:
                parts.append(cur.strip())
                cur = ""
            else:
                cur += ch
        parts.append(cur.strip())
        for p in parts:
            p2 = re.sub(r'"\s*"', '"…"', re.sub(r"'\s*'", "'…'", p))
            if LITERAL_ARG.match(p2):
                return True
        return False

    # ---- JS / TS
    def js_open(self, s, st, body, hl, line, begin):
        top = self.stack[-1]
        b = body.strip()
        b = re.sub(r"^(?:export\s+)?(?:default\s+)?(?:declare\s+)?", "", b)
        m = JS_FUNC.match(b)
        if m:
            if not m.group(1):
                self.push("opaque")
                return None
            name = m.group(1)
            npos = st + body.find(name)
            idx = self.add(self.qualname(name), "func", line_at(hl, npos), begin, line, _clean_sig(b))
            self.push("opaque", idx)
            return None
        if depth0_find(b, 0, "=") >= 0 and not re.search(r"=>\s*$", b):
            return "hb"
        if top.get("type") == "class":
            m = JS_MEMBER.match(b)
            if m and m.group(3) not in NONFUNC:
                op = b.find("(", m.end(3))
                cl = match_close(b, op, "(", ")")
                if cl is not None and JS_REM.match(b[cl + 1:].strip()):
                    name = m.group(3)
                    kind = "ctor" if name == "constructor" else ("property" if m.group(2) else "method")
                    npos = st + body.find(name)
                    idx = self.add(self.qualname(name), kind, line_at(hl, npos), begin, line, _clean_sig(b[:cl + 1] + b[cl + 1:]))
                    self.push("opaque", idx)
                    return None
        if re.search(r"=>\s*$", b):
            return "hb"
        self.push("opaque")
        return None

    def js_stmt(self, s, hl, line, head_cut):
        top = self.stack[-1]
        head = s if head_cut is None else s[:head_cut]
        st, bg = strip_prefix(s, "js")
        b = head[st:].strip()
        if not b:
            return
        begin = line_at(hl, bg)
        last = len(s.rstrip()) - 1
        if last >= 0:
            line = min(line, line_at(hl, last))
        typ = top.get("type")
        lead = len(head[st:]) - len(head[st:].lstrip())
        if typ in ("file", "ns"):
            m = JS_TYPE.match(b)
            if m:
                self.add(self.qualname(m.group(1)), "type", line_at(hl, st + lead + m.start(1)), begin, line, _clean_sig(b.split("=")[0]))
                return
            m = JS_DECL_FN.match(b)
            if m:
                self.add(self.qualname(m.group(1)), "decl", line_at(hl, st + lead + m.start(1)), begin, line, _clean_sig(b))
                return
            m = JS_VAR.match(b)
            if m:
                rhs = b[m.end():]
                kind = "func" if JS_ARROW_RHS.match(rhs) else "const"
                if kind == "func":
                    am = JS_ARROW_RHS.match(rhs)
                    sig = b[:m.end()] + " " + am.group(0)
                else:
                    sig = b[:m.end()].rstrip("=").rstrip()
                self.add(self.qualname(m.group(1)), kind, line_at(hl, st + lead + m.start(1)), begin, line, _clean_sig(sig))
                return
            m = JS_ASSIGN_FN.match(b)
            if m:
                am = JS_ARROW_RHS.match(b[m.end():])
                if am:
                    self.add(self.qualname(m.group(1)), "func", line_at(hl, st + lead + m.start(1)), begin, line,
                             _clean_sig(b[:m.end()] + " " + am.group(0)))
                    return
            m = re.match(r"^export\s+default\s+(?!class\b|function\b|async\s+function\b)", b)
            if m:
                self.add(self.qualname("default"), "const", line_at(hl, st + lead), begin, line,
                         _clean_sig(b[:120].split("{")[0].split("\n")[0]))
                return
        elif typ == "class":
            m = JS_PROP_ARROW.match(b)
            if m:
                rhs = b[m.end():]
                am = JS_ARROW_RHS.match(rhs)
                if am:
                    self.add(self.qualname(m.group(2)), "method", line_at(hl, st + lead + m.start(2)), begin, line, _clean_sig(b[:m.end()] + " " + am.group(0)))
                    return
            m = JS_ABSTRACT.match(b)
            if m and m.group(2) not in NONFUNC:
                self.add(self.qualname(m.group(2)), "decl", line_at(hl, st + lead + m.start(2)), begin, line, _clean_sig(b))


# --------------------------------------------------------------------------------------------- Python / PowerShell
def _py_annot(node):
    try:
        return ast.unparse(node) if node is not None and hasattr(ast, "unparse") else ""
    except Exception:  # noqa: BLE001 - unparse of odd nodes
        return ""


def _py_sig(node):
    a = node.args
    parts = []
    posonly = getattr(a, "posonlyargs", [])
    for arg in list(posonly) + list(a.args):
        parts.append(arg.arg + (": " + _py_annot(arg.annotation) if arg.annotation is not None else ""))
    if posonly:
        parts.insert(len(posonly), "/")
    if a.vararg:
        parts.append("*" + a.vararg.arg)
    elif a.kwonlyargs:
        parts.append("*")
    for arg in a.kwonlyargs:
        parts.append(arg.arg + (": " + _py_annot(arg.annotation) if arg.annotation is not None else ""))
    if a.kwarg:
        parts.append("**" + a.kwarg.arg)
    pre = "async def " if isinstance(node, ast.AsyncFunctionDef) else "def "
    ret = " -> " + _py_annot(node.returns) if node.returns is not None else ""
    return _clean_sig(pre + node.name + "(" + ", ".join(parts) + ")" + ret)


def parse_python(text):
    syms = []
    try:
        tree = ast.parse(text)
    except (SyntaxError, ValueError):
        return parse_python_regex(text), True

    def walk(body, qual, in_class):
        for node in body:
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                begin = min([d.lineno for d in node.decorator_list] + [node.lineno])
                name = ".".join(qual + [node.name])
                end = getattr(node, "end_lineno", node.lineno) or node.lineno
                if isinstance(node, ast.ClassDef):
                    bases = ", ".join(_py_annot(b) for b in node.bases)
                    syms.append(sym(name, "class", node.lineno, begin, end, _clean_sig("class " + node.name + ("(" + bases + ")" if bases else ""))))
                    walk(node.body, qual + [node.name], True)
                else:
                    kind = "method" if in_class else "func"
                    if in_class and node.name == "__init__":
                        kind = "ctor"
                    syms.append(sym(name, kind, node.lineno, begin, end, _py_sig(node)))
                    walk(node.body, qual + [node.name], False)
            elif not qual and isinstance(node, (ast.Assign, ast.AnnAssign)):
                targets = node.targets if isinstance(node, ast.Assign) else [node.target]
                for t in targets:
                    if isinstance(t, ast.Name) and re.fullmatch(r"[A-Z][A-Z0-9_]*", t.id):
                        end = getattr(node, "end_lineno", node.lineno) or node.lineno
                        syms.append(sym(t.id, "const", node.lineno, node.lineno, end, t.id))
    walk(tree.body, [], False)
    return syms, False


def parse_python_regex(text):
    syms = []
    lines = text.split("\n")
    stack = []  # (indent, qual)
    for no, ln in enumerate(lines, 1):
        m = re.match(r"^(\s*)(?:async\s+)?(def|class)\s+([A-Za-z_]\w*)", ln)
        if not m:
            continue
        ind = len(m.group(1).expandtabs())
        while stack and stack[-1][0] >= ind:
            stack.pop()
        qual = [q for _, q, _ in stack]
        name = ".".join(qual + [m.group(3)])
        end = no
        for k in range(no, len(lines)):
            t = lines[k]
            if t.strip() and len(t) - len(t.lstrip()) <= ind and not t.lstrip().startswith(("#", ")", "]")):
                break
            if t.strip():
                end = k + 1
        kind = "class" if m.group(2) == "class" else ("method" if stack and stack[-1][2] else "func")
        syms.append(sym(name, kind, no, no, end, _clean_sig(ln.strip().rstrip(":"))))
        stack.append((ind, m.group(3), m.group(2) == "class"))
    return syms


PS_TOKENS = re.compile(r"@\"\r?\n.*?\r?\n\"@|@'\r?\n.*?\r?\n'@|<#.*?(?:#>|\Z)|#[^\n]*|\"(?:`.|[^\"`])*\"?|'(?:''|[^'])*'?", re.S)


def parse_ps1(text):
    b = PS_TOKENS.sub(_keep_quotes, text)
    lines = b.split("\n")
    syms = []
    partial = False
    for no, ln in enumerate(lines, 1):
        m = re.match(r"^\s*(function|filter|workflow|class)\s+([\w\-:.]+)\s*(\([^)]*\))?", ln, re.I)
        if not m:
            continue
        start = sum(len(x) + 1 for x in lines[:no - 1]) + m.end()
        ob = b.find("{", start)
        end = no
        if ob >= 0:
            d = 0
            for j in range(ob, len(b)):
                if b[j] == "{":
                    d += 1
                elif b[j] == "}":
                    d -= 1
                    if d == 0:
                        end = b.count("\n", 0, j) + 1
                        break
            else:
                partial = True
                end = len(lines)
        kind = "class" if m.group(1).lower() == "class" else "func"
        sig = m.group(1).lower() + " " + m.group(2) + (m.group(3) or "")
        syms.append(sym(m.group(2), kind, no, no, end, _clean_sig(sig)))
    return syms, partial


def parse_file(text, lang):
    """-> (symbols sorted by begin/line, partial_flag)."""
    if lang == "py":
        syms, partial = parse_python(text)
    elif lang == "ps1":
        syms, partial = parse_ps1(text)
    else:
        sc = CScanner(text, lang)
        syms = sc.run()
        partial = sc.partial
    syms.sort(key=lambda x: (x["line"], x["begin"], -x["end"], x["name"]))
    return syms, partial


# --------------------------------------------------------------------------------------------- file walking
def read_text_sha(path):
    """-> (text or None, encoding or "binary", sha256 of the raw bytes)."""
    with open(path, "rb") as fh:
        data = fh.read()
    sha = hashlib.sha256(data).hexdigest()
    if b"\x00" in data[:8192]:
        return None, "binary", sha
    for enc in ("utf-8-sig", "cp932", "latin-1"):
        try:
            t = data.decode(enc)
            return t.replace("\r\n", "\n"), enc, sha
        except UnicodeDecodeError:
            continue
    return None, "binary", sha


def read_text(path):
    text, enc, _sha = read_text_sha(path)
    return text, enc


def classify(rel, full):
    ext = os.path.splitext(rel)[1].lower()
    if ext in LANG_BY_EXT:
        lang = LANG_BY_EXT[ext]
        if ext == ".ts":
            try:
                with open(full, "rb") as fh:
                    head = fh.read(512).lstrip(b"\xef\xbb\xbf").lstrip()
                if head.startswith(b"<?xml") or head.startswith(b"<!DOCTYPE TS") or b"<TS " in head:
                    return "other", "Qt Linguist .ts (XML)"
            except OSError:
                pass
        return "code", lang
    if ext in UNSUPPORTED_CODE:
        return "unsupported", UNSUPPORTED_CODE[ext]
    return "other", ext or "(no ext)"


def attach_docs(syms, lines, lang):
    """s['doc'] = first line of the comment block directly above the symbol (no blank line between)."""
    hash_lang = lang in ("py", "ps1")
    for s in syms:
        j = s["begin"] - 1
        while j >= 1:
            t = lines[j - 1].strip()
            if not t:
                break
            if hash_lang:
                ok = t.startswith("#")
            else:
                ok = t.startswith(("//", "/*", "*")) or t.endswith("*/")
            if not ok:
                break
            j -= 1
        if j + 1 < s["begin"]:
            s["doc"] = j + 1


def excluded(rel, patterns):
    for p in patterns:
        if fnmatch.fnmatchcase(rel, p) or (p.endswith("/**") and (rel + "/").startswith(p[:-2])):
            return True
    return False


def module_of(rel, depth):
    parts = rel.split("/")[:-1]
    if not parts:
        return "(root)"
    return "/".join(parts[:depth])


def page_name(alias, module):
    base = (alias.rstrip("/") + "--" if alias else "") + ("root" if module == "(root)" else module.replace("/", "--"))
    base = re.sub(r"[^A-Za-z0-9._()-]+", "_", base.replace(" ", "_"))
    return base + ".md"


# Anchors follow the heading anchors of the KB engine (qkb), which reads only `#` headings:
# engine/scripts/core.py slug() and markdown_sections(). Same algorithm, copied character for character
# (the tests call core.py itself to prove they agree).
def qkb_slug(text):
    return re.sub(r"[^\w\- ]", "", text.casefold()).replace(" ", "-")


def qkb_anchors(headings):
    """Anchor of each heading text, in page order: slug(heading); a repeated slug gets -1, -2 ... (as qkb)."""
    seen, out = {}, []
    for h in headings:
        h = re.sub(r"\s+#+\s*$", "", h).strip()
        base = qkb_slug(h)
        n = seen.get(base, 0)
        seen[base] = n + 1
        out.append(base if n == 0 else base + "-" + str(n))
    return out


def file_heading(f):
    return "`%s`" % esc(disp(f))


def page_title(index_title, f0):
    mod_title = (f0["tree"] + f0["module"]) if f0["module"] != "(root)" else (f0["tree"] or "") + "(root)"
    return "Code map — %s · %s" % (index_title, mod_title)


def assign_anchors(files, index_title):
    """Set f["anchor"] for every file that gets a heading on a module page (else ""). The page title (# …) counts
    first, as in qkb, then the file headings (## …) in the order render() writes them."""
    pages = {}
    for key, f in files.items():
        f["anchor"] = ""
        if f["status"] not in ("unsupported", "other"):
            pages.setdefault(f["page"], []).append(key)
    for page, keys in pages.items():
        keys.sort(key=lambda k: (k.casefold(), k))
        heads = [page_title(index_title, files[keys[0]])] + [file_heading(files[k]) for k in keys]
        for k, a in zip(keys, qkb_anchors(heads)[1:]):
            files[k]["anchor"] = a


# --------------------------------------------------------------------------------------------- build
def build_sub(cfg, workspace, prev=None, force=False, facts=False, track=None):
    """Scan the trees of one project/sub -> index dict.
    prev: files of the previous index ({key: file dict}); a file whose sha256 is unchanged keeps its stored parse
    result (no re-parse) unless force (--full). facts: also keep imports / routes in file["facts"] (worksheet only).
    track: dict that gets the lists changed / added / removed and the number unchanged."""
    files = {}
    track = track if track is not None else {}
    track.update({"changed": [], "added": [], "removed": [], "unchanged": 0})
    stats = {"trees": [], "lang": {}, "unsupported": {}, "other": {}, "excluded": 0, "partial": [], "binary_or_large": []}
    for t in cfg["trees"]:
        root = os.path.normpath(os.path.join(workspace, t["src"]))
        if not os.path.isdir(root):
            raise CodemapError("source tree not found: %s; check the src path and --root (the folder it is relative to)" % t["src"])
        alias = t.get("alias", "")
        depth = int(t.get("module_depth", 1))
        ex = t.get("exclude", [])
        tstat = {"alias": alias, "label": t["label"], "src": t["src"].replace("\\", "/"), "kb_path": t.get("kb_path", ""),
                 "code_files": 0, "symbols": 0, "unsupported_files": 0, "other_files": 0, "excluded_files": 0}
        walked = []
        for dp, dns, fns in os.walk(root):
            dns.sort()
            for fn in fns:
                full = os.path.join(dp, fn)
                rel = os.path.relpath(full, root).replace("\\", "/")
                walked.append((rel, full))
        walked.sort(key=lambda x: (x[0].casefold(), x[0]))
        for rel, full in walked:
            if excluded(rel, ex):
                stats["excluded"] += 1
                tstat["excluded_files"] += 1
                continue
            cat, what = classify(rel, full)
            key = alias + rel
            mod = module_of(rel, depth)
            if cat == "other":
                stats["other"][what] = stats["other"].get(what, 0) + 1
                tstat["other_files"] += 1
                files[key] = {"tree": alias, "rel": rel, "lang": "other:" + what, "lines": 0, "module": mod,
                              "status": "other", "symbols": []}
                continue
            if cat == "unsupported":
                u = stats["unsupported"].setdefault(what, {"files": 0, "ext": set(), "dirs": {}})
                u["files"] += 1
                u["ext"].add(os.path.splitext(rel)[1].lower())
                u["dirs"][alias + mod] = u["dirs"].get(alias + mod, 0) + 1
                tstat["unsupported_files"] += 1
                files[key] = {"tree": alias, "rel": rel, "lang": "unsupported:" + what, "lines": 0, "module": mod,
                              "status": "unsupported", "symbols": []}
                continue
            lang = what
            if os.path.getsize(full) > MAX_BYTES:
                stats["binary_or_large"].append(key)
                files[key] = {"tree": alias, "rel": rel, "lang": lang, "lines": 0, "module": mod, "status": "large", "symbols": []}
                continue
            text, enc, sha = read_text_sha(full)
            old = (prev or {}).get(key)
            if not old or not old.get("sha"):
                track["added"].append(key)
                old = None
            elif old["sha"] != sha:
                track["changed"].append(key)
                old = None
            else:
                track["unchanged"] += 1
            if text is None:
                stats["binary_or_large"].append(key)
                files[key] = {"tree": alias, "rel": rel, "lang": lang, "lines": 0, "module": mod, "status": "binary",
                              "symbols": [], "sha": sha}
                continue
            if (old is not None and not force and old.get("status") in ("ok", "partial") and old.get("lang") == lang
                    and isinstance(old.get("symbols"), list) and "lines" in old):
                syms, partial, nlines = old["symbols"], old["status"] == "partial", old["lines"]
            else:
                try:
                    syms, partial = parse_file(text, lang)
                except RecursionError:
                    syms, partial = [], True
                attach_docs(syms, text.split("\n"), lang)
                nlines = text.count("\n") + (0 if text.endswith("\n") or not text else 1)
            if partial:
                stats["partial"].append(key)
            files[key] = {"tree": alias, "rel": rel, "lang": lang, "lines": nlines, "module": mod,
                          "status": "partial" if partial else "ok", "symbols": syms, "encoding": enc, "sha": sha}
            if facts:
                files[key]["facts"] = extract_facts(text, lang)
            ls = stats["lang"].setdefault(lang, {"files": 0, "symbols": 0})
            ls["files"] += 1
            ls["symbols"] += len(syms)
            tstat["code_files"] += 1
            tstat["symbols"] += len(syms)
        stats["trees"].append(tstat)
    track["removed"] = sorted(k for k, f in (prev or {}).items() if f.get("sha") and not files.get(k, {}).get("sha"))
    # pages + anchors (heading anchors as qkb computes them; see assign_anchors)
    for key in files:
        files[key]["page"] = page_name(files[key]["tree"], files[key]["module"])
    title = cfg.get("title", cfg["project"] + "/" + cfg["sub"])
    assign_anchors(files, title)
    for u in stats["unsupported"].values():
        u["ext"] = sorted(u["ext"])
    return {"format": FORMAT, "generator": "codemap.py " + VERSION, "project": cfg["project"], "sub": cfg["sub"],
            "title": title, "trees": stats["trees"],
            "aliases": cfg.get("aliases", {}), "strip_prefixes": cfg.get("strip_prefixes", []), "stats": {k: v for k, v in stats.items() if k != "trees"}, "files": files}


def esc(s):
    return s.replace("|", "\\|").replace("`", "'")


FILE_DESC_MAX = 400
SYMBOL_DESC_MAX = 200


def clean_desc(text, cap):
    """A description is data: one line, at most cap characters (cut with an ellipsis)."""
    t = " ".join(text.split())
    return t if len(t) <= cap else t[:cap - 1].rstrip() + "…"


def esc_text(s):
    """Free text for a page: esc() plus every character that could start markdown or HTML (link, image, emphasis,
    tag, entity, autolink). The text stays readable; it can no longer act."""
    s = esc(s.replace("\\", "\\\\"))
    s = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
    s = re.sub(r"([\[\]()*_~#!{}])", r"\\\1", s)
    return s.replace("://", ":&#47;&#47;")


def disp(f, line=None):
    p = f["tree"] + f["rel"]
    return p + (":" + str(line) if line is not None else "")


def write_text(path, text):
    """Write the file unless it already holds exactly this text (a file that did not change keeps its time stamp).
    Returns True when it was written."""
    data = text.encode("utf-8")
    try:
        with open(path, "rb") as fh:
            if fh.read() == data:
                return False
    except OSError:
        pass
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    with open(path, "wb") as fh:
        fh.write(data)
    return True


def tree_line(t):
    if not t["alias"]:
        return "no prefix = `%s` (%s)" % (t["kb_path"] or t["src"], t["label"])
    return "`%s` = `%s` (%s)" % (t["alias"], t["kb_path"] or t["src"], t["label"])


def render(index, outdir, descs=None, stat=None):
    """Write code-map/ of one project/sub; a page whose text is already on disk is left alone.
    descs: {file key: {"file": text, "symbols": {(name, kind, line): text}}} (from a worksheet; data, never read as code).
    stat: dict that gets "written" (page names written), "total" (pages) and "orphans" (old pages no longer in the map)."""
    cm = os.path.join(outdir, index["project"], index["sub"], "code-map")
    stat = stat if stat is not None else {}
    stat["written"] = []
    descs = descs or {}
    files = index["files"]
    pages = {}
    for key, f in files.items():
        if f["status"] in ("unsupported", "other"):
            continue
        pages.setdefault(f["page"], []).append(key)
    head_note = ("Generated by codemap.py %s from the source trees below (static scan, no compiler: "
                 "names and lines are candidates; read the source for behaviour). Do not edit by hand." % VERSION)
    tree_lines = "\n".join("- " + tree_line(t) for t in index["trees"])
    written = []
    for page in sorted(pages):
        keys = sorted(pages[page], key=lambda k: (k.casefold(), k))
        f0 = files[keys[0]]
        nsym = sum(len(files[k]["symbols"]) for k in keys)
        out = ["# " + page_title(index["title"], f0), "",
               head_note, "", "Source trees (paths below start from these):", tree_lines, "",
               "Files: %d · symbols: %d · back to [INDEX](INDEX.md) · all names A–Z: [SYMBOLS](SYMBOLS.md)" % (len(keys), nsym), "",
               "| File | Language | Lines | Symbols |", "|---|---|---:|---:|"]
        for k in keys:
            f = files[k]
            out.append("| [`%s`](#%s) | %s | %d | %d |" % (esc(disp(f)), f["anchor"], LANG_NAME.get(f["lang"], f["lang"]),
                                                          f["lines"], len(f["symbols"])))
        for k in keys:
            f = files[k]
            out += ["", "## " + file_heading(f), ""]
            note = {"partial": " · ⚠ partial parse (unbalanced braces / preprocessor branches): list may be incomplete",
                    "large": " · not parsed (file > %d MB)" % (MAX_BYTES // 1048576), "binary": " · not parsed (binary)"}.get(f["status"], "")
            out.append("%s · %d lines · %d symbols%s" % (LANG_NAME.get(f["lang"], f["lang"]), f["lines"], len(f["symbols"]), note))
            d = descs.get(k) or {}
            if d.get("file"):
                out += ["", "Description: " + esc_text(d["file"])]
            if f["symbols"]:
                sd = d.get("symbols") or {}
                with_desc = any((s["name"], s["kind"], s["line"]) in sd for s in f["symbols"])
                out += ["", "| Symbol | Kind | Signature | Where |" + (" Description |" if with_desc else ""),
                        "|---|---|---|---|" + ("---|" if with_desc else "")]
                for s in f["symbols"]:
                    row = "| `%s` | %s | `%s` | `%s` |" % (esc(s["name"]), s["kind"], esc(s["sig"]) or "-", esc(disp(f, s["line"])))
                    if with_desc:
                        row += " %s |" % esc_text(sd.get((s["name"], s["kind"], s["line"]), ""))
                    out.append(row)
        if write_text(os.path.join(cm, page), "\n".join(out) + "\n"):
            stat["written"].append(page)
        written.append(page)
    # SYMBOLS.md
    groups = {}
    for key, f in files.items():
        for s in f["symbols"]:
            groups.setdefault(s["name"], []).append((s, f))
    def short(q):
        return re.split(r"::|\.", q)[-1].lstrip("~#") or q
    names = sorted(groups, key=lambda q: (short(q).casefold(), q.casefold(), q))
    out = ["# Code map — %s · all symbols A–Z" % index["title"], "", head_note, "",
           "Use Ctrl+F with the name. One line per qualified name: definitions first, then declarations; "
           "the link opens the module page at the file. Source trees:", tree_lines, "", "Back to [INDEX](INDEX.md).", ""]
    letter = None
    order = {"class": 0, "struct": 0, "interface": 0, "record": 0, "enum": 0, "union": 0, "namespace": 1, "func": 0,
             "method": 0, "ctor": 0, "dtor": 0, "property": 0, "type": 1, "const": 1, "macro": 1, "delegate": 1, "decl": 2}
    for q in names:
        sh = short(q)
        L = sh[0].upper() if sh and sh[0].isalpha() else "#"
        if L != letter:
            letter = L
            out += ["", "## " + L, ""]
        locs = sorted(groups[q], key=lambda sf: (order.get(sf[0]["kind"], 1), sf[1]["tree"] + sf[1]["rel"], sf[0]["line"]))
        s0, f0 = locs[0]
        parts = ["%s `%s`" % (s["kind"], esc(disp(f, s["line"]))) for s, f in locs[:4]]
        more = " · +%d more" % (len(locs) - 4) if len(locs) > 4 else ""
        out.append("- `%s` — %s%s · [%s](%s#%s)" % (esc(q), " · ".join(parts), more, f0["page"][:-3], f0["page"], f0["anchor"]))
    if write_text(os.path.join(cm, "SYMBOLS.md"), "\n".join(out) + "\n"):
        stat["written"].append("SYMBOLS.md")
    # INDEX.md
    st = index["stats"]
    out = ["# Code map — %s" % index["title"], "", head_note, "",
           "## Source trees", "", "| Alias | Path in the KB | Version | Code files | Symbols | Unsupported code | Other files | Excluded |",
           "|---|---|---|---:|---:|---:|---:|---:|"]
    for t in index["trees"]:
        out.append("| `%s` | `%s` | %s | %d | %d | %d | %d | %d |" % (t["alias"] or "-", t["kb_path"] or t["src"], t["label"], t["code_files"],
                                                                 t["symbols"], t["unsupported_files"], t["other_files"], t["excluded_files"]))
    if index.get("aliases"):
        out += ["", "Path aliases also accepted by `codemap.py lookup`: " + " · ".join("`%s` = `%s`" % kv for kv in sorted(index["aliases"].items()))]
    out += ["", "## How to use", "",
            "- Find a name: open [SYMBOLS](SYMBOLS.md) and press Ctrl+F.",
            "- Browse: pick a module below → file → symbol table (kind, signature, `path:line`).",
            "- Tools: `python -I codemap.py lookup --index <project>.<sub>.symbols.json --ref \"file.cpp:123\"` gives the symbol that contains a line.",
            "", "## Modules", "", "| Page | Files | Symbols |", "|---|---:|---:|"]
    for page in sorted(pages):
        keys = pages[page]
        out.append("| [%s](%s) | %d | %d |" % (page[:-3], page, len(keys), sum(len(files[k]["symbols"]) for k in keys)))
    out += ["", "## Languages read", "", "| Language | Files | Symbols |", "|---|---:|---:|"]
    for lang in sorted(st["lang"]):
        out.append("| %s | %d | %d |" % (LANG_NAME.get(lang, lang), st["lang"][lang]["files"], st["lang"][lang]["symbols"]))
    out += ["", "## Code not read (unsupported language — listed, not guessed)", ""]
    if st["unsupported"]:
        out += ["| Language | Extensions | Files | Where (module: files) |", "|---|---|---:|---|"]
        for what in sorted(st["unsupported"]):
            u = st["unsupported"][what]
            where = ", ".join("`%s`: %d" % (d, c) for d, c in sorted(u["dirs"].items())[:12])
            if len(u["dirs"]) > 12:
                where += ", … (%d modules)" % len(u["dirs"])
            out.append("| %s | %s | %d | %s |" % (what, " ".join(u["ext"]), u["files"], where.replace("|", "\\|")))
    else:
        out.append("None.")
    if st["partial"] or st["binary_or_large"]:
        out += ["", "## Files parsed only in part", ""]
        out += ["- `%s` — partial parse" % esc(k) for k in st["partial"]]
        out += ["- `%s` — not parsed (binary or > %d MB)" % (esc(k), MAX_BYTES // 1048576) for k in st["binary_or_large"]]
    other = ", ".join("%s %d" % (k, v) for k, v in sorted(st["other"].items(), key=lambda kv: (-kv[1], kv[0])))
    out += ["", "## Other files (not code; counted only)", "", other or "None."]
    if st["excluded"]:
        out += ["", "Excluded by configuration (third-party / generated): %d files." % st["excluded"]]
    if write_text(os.path.join(cm, "INDEX.md"), "\n".join(out) + "\n"):
        stat["written"].append("INDEX.md")
    stat["total"] = len(written) + 2
    keep = set(written) | {"INDEX.md", "SYMBOLS.md"}
    stat["orphans"] = sorted(n for n in os.listdir(cm) if n.endswith(".md") and n not in keep)
    return cm, written


FLAT_FORMAT = "codemap-symbols/1"


def flat_symbols(index):
    """Flat list for link rewriting (format codemap-symbols/1; fields only added, never renamed / removed)."""
    rows = []
    trees = {t["alias"]: t for t in index["trees"]}
    for key in sorted(index["files"], key=lambda k: (k.casefold(), k)):
        f = index["files"][key]
        for s in f["symbols"]:
            rows.append({"file": key, "tree": f["tree"], "tree_label": trees[f["tree"]]["label"],
                         "symbol": s["name"], "kind": s["kind"],
                         "line_start": s["begin"], "line_end": s["end"], "name_line": s["line"],
                         "doc_start": s.get("doc", s["begin"]),
                         "page": "code-map/" + f["page"], "anchor": f["anchor"]})
    return rows


def write_flat(index, path):
    rows = flat_symbols(index)
    head = {"format": FLAT_FORMAT, "generator": index["generator"], "project": index["project"], "sub": index["sub"],
            "trees": [{"alias": t["alias"], "label": t["label"], "kb_path": t["kb_path"]} for t in index["trees"]],
            "count": len(rows)}
    body = json.dumps(head, ensure_ascii=False, sort_keys=True)[:-1]
    lines = [json.dumps(r, ensure_ascii=False, sort_keys=True) for r in rows]
    text = body + ',"symbols":[\n' + ",\n".join(lines) + "\n]}\n"
    write_text(path, text)
    return len(rows)


def cmd_export(a):
    index = load_index(a.index)
    n = write_flat(index, a.out)
    print("%s/%s: %d symbols -> %s" % (index["project"], index["sub"], n, a.out))
    return 0


def targets_from_args(a):
    """The targets of a build: one tree given on the command line, or the file of --targets
    (a targets file {"subs": [...]}, or a kb.config.json with the same object under the key "codemap")."""
    if a.src:
        if not (a.project and a.sub):
            raise SystemExit("codemap: --src needs --project and --sub")
        tree = {"alias": a.alias or "", "label": a.label or os.path.basename(a.src.rstrip("/\\")) or "src",
                "src": a.src, "kb_path": a.kb_path or "", "module_depth": a.module_depth, "exclude": a.exclude or []}
        return {"subs": [{"project": a.project, "sub": a.sub, "title": a.title or a.project + "/" + a.sub,
                          "trees": [tree], "aliases": {}}]}
    path = a.targets or "kb.config.json"
    if not os.path.isfile(path):
        raise SystemExit("codemap: no targets: give --targets FILE, or --project P --sub S --src DIR (not found: %s)" % path)
    try:
        with open(path, encoding="utf-8-sig") as fh:
            data = json.load(fh)
    except ValueError as exc:
        raise CodemapError("%s is not valid JSON (%s); fix the targets file" % (path, exc))
    if not isinstance(data, dict):
        raise CodemapError("%s must hold a JSON object with a \"subs\" list; fix the targets file" % path)
    if "subs" not in data and isinstance(data.get("codemap"), dict):
        data = data["codemap"]
    if not isinstance(data.get("subs"), list) or not data["subs"]:
        raise SystemExit('codemap: %s has no "subs" list (a targets file, or a "codemap" object in kb.config.json)' % path)
    return data


class CodemapError(Exception):
    """Wrong input: the message says what to fix. main() prints "ERROR: ..." and returns 2."""


MAX_SCREEN_LINES = 40
MAX_SCREEN_CHARS = 30000
CHANGED_PATHS_MAX = 50
WORKSHEET_FORMAT = "codemap-worksheet/1"
WORKSHEET_KINDS = ("class", "struct", "interface", "func", "method")
ENGINE_CMD = "python -E -s -B .qkb/engine/scripts/codemap.py"


# --------------------------------------------------------------------------------------------- facts (worksheet only)
INC_CPP = re.compile(r'(?m)^[ \t]*#[ \t]*(?:include|import)[ \t]*[<"]([^>"\n]+)[>"]')
JS_IMPORT = re.compile(r"""(?m)^\s*(?:import|export)\b[^'";]*?\bfrom\s*['"]([^'"\n]+)['"]|^\s*import\s*['"]([^'"\n]+)['"]""")
JS_REQUIRE = re.compile(r"""\brequire\(\s*['"]([^'"\n]+)['"]\s*\)""")
JS_ROUTE = re.compile(r"""\b(?:app|router|server|api|routes?)\.(get|post|put|delete|patch|all)\(\s*['"`]([^'"`\n]+)['"`]""")
CS_USING = re.compile(r"(?m)^[ \t]*(?:global[ \t]+)?using[ \t]+(?:static[ \t]+)?(?:\w+[ \t]*=[ \t]*)?([\w.]+)[ \t]*;")
PS_IMPORT = re.compile(r"""(?im)^[ \t]*(?:Import-Module|using[ \t]+module)[ \t]+['"]?([\w.\\/:-]+)""")
PY_ROUTE_NAME = re.compile(r"(?:\w*_)?(route|get|post|put|delete|patch)")


def python_facts(text):
    imports, routes = set(), set()
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            tree = ast.parse(text)
        except (SyntaxError, ValueError):
            return [], []
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            imports.update(al.name for al in node.names)
        elif isinstance(node, ast.ImportFrom):
            imports.add("." * (node.level or 0) + (node.module or ""))
        elif isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            for dec in node.decorator_list:
                if not (isinstance(dec, ast.Call) and dec.args):
                    continue
                fn = dec.func
                name = fn.attr if isinstance(fn, ast.Attribute) else fn.id if isinstance(fn, ast.Name) else ""
                first = dec.args[0]
                if (PY_ROUTE_NAME.fullmatch(name.lower()) and isinstance(first, ast.Constant)
                        and isinstance(first.value, str)):
                    routes.add("%s %s" % (name.split("_")[-1].upper(), first.value))
    return sorted(imports), sorted(routes)


def extract_facts(text, lang):
    """-> {"imports": [...], "routes": [...]}, sorted, no duplicates. Static candidates, like the symbols."""
    imports, routes = set(), set()
    if lang == "py":
        i, r = python_facts(text)
        imports.update(i)
        routes.update(r)
    elif lang == "cpp":
        imports.update(INC_CPP.findall(re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), text, flags=re.S)))
    elif lang == "js":
        imports.update(a or b for a, b in JS_IMPORT.findall(text))
        imports.update(JS_REQUIRE.findall(text))
        routes.update("%s %s" % (m.upper(), p) for m, p in JS_ROUTE.findall(text))
    elif lang == "cs":
        imports.update(CS_USING.findall(text))
    elif lang == "ps1":
        imports.update(PS_IMPORT.findall(text))
    return {"imports": sorted(imports), "routes": sorted(routes)}


# --------------------------------------------------------------------------------------------- worksheet
def worksheet_symbols(f):
    """The symbols of a file that a worksheet asks a description for (facts only)."""
    return [{"name": s["name"], "kind": s["kind"], "line": s["line"], "sig": s["sig"], "description": ""}
            for s in f["symbols"] if s["kind"] in WORKSHEET_KINDS]


def load_worksheet(path):
    if not path or not os.path.isfile(path):
        raise CodemapError("worksheet not found: %s; give the file that `codemap.py worksheet --out FILE` wrote" % path)
    try:
        with open(path, encoding="utf-8-sig") as fh:
            ws = json.load(fh)
    except (OSError, ValueError) as exc:
        raise CodemapError("worksheet %s is not readable JSON (%s); rerun codemap.py worksheet --out FILE" % (path, exc))
    if not isinstance(ws, dict) or ws.get("format") != WORKSHEET_FORMAT or not isinstance(ws.get("files"), list):
        raise CodemapError("%s is not a worksheet (format %s expected); rerun codemap.py worksheet --out FILE"
                           % (path, WORKSHEET_FORMAT))
    return ws


def ws_text(value, where):
    if value is None:
        return ""
    if not isinstance(value, str):
        raise CodemapError("worksheet: %s must be text; descriptions only; fix the file or rerun worksheet" % where)
    return value


def apply_worksheet(ws, index):
    """Descriptions of a worksheet for one index -> (descs for render, warning lines). A file whose sha is not the
    current one is not used (warning); a changed fact is an error (CodemapError)."""
    descs, warns = {}, []
    for e in ws["files"]:
        if not isinstance(e, dict) or not isinstance(e.get("path"), str):
            raise CodemapError("worksheet: a file entry has no path; rerun worksheet")
        path = e["path"]
        f = index["files"].get(path)
        if f is None or f["status"] not in ("ok", "partial"):
            warns.append("warning: worksheet names %s, which is not a parsed file of this map; rerun worksheet --merge" % path)
            continue
        if e.get("sha") != f.get("sha"):
            warns.append("warning: stale description for %s; rerun worksheet --merge" % path)
            continue
        have = {(s["name"], s["kind"], s["line"], s["sig"]) for s in worksheet_symbols(f)}
        entry = {"file": clean_desc(ws_text(e.get("description"), path + " description"), FILE_DESC_MAX), "symbols": {}}
        for s in e.get("symbols") or []:
            ident = (s.get("name"), s.get("kind"), s.get("line"), s.get("sig")) if isinstance(s, dict) else None
            if ident not in have:
                raise CodemapError("worksheet facts changed by hand for %s; descriptions only — rerun worksheet "
                                   "(then --merge OLD.json to keep the descriptions)" % path)
            text = clean_desc(ws_text(s.get("description"), path + " symbol description"), SYMBOL_DESC_MAX)
            if text:
                entry["symbols"][(s["name"], s["kind"], s["line"])] = text
        if entry["file"] or entry["symbols"]:
            descs[path] = entry
    return descs, warns


def shq(s):
    return s if re.fullmatch(r"[\w@%+=:,./\\-]+", s) else '"' + s.replace('"', '\\"') + '"'


def target_args(a, only=None):
    """The target arguments of this run as one command-line text (no --out)."""
    parts = []
    if a.src:
        parts += ["--project", a.project, "--sub", a.sub, "--src", a.src]
        if a.label:
            parts += ["--label", a.label]
        if a.kb_path:
            parts += ["--kb-path", a.kb_path]
        if a.alias:
            parts += ["--alias", a.alias]
        if a.module_depth != 1:
            parts += ["--module-depth", str(a.module_depth)]
        for g in a.exclude or []:
            parts += ["--exclude", g]
        if a.title:
            parts += ["--title", a.title]
    else:
        parts += ["--targets", a.targets or "kb.config.json"]
    if a.root:
        parts += ["--root", a.root]
    for o in ([only] if only else (a.only or [])):
        parts += ["--only", o]
    return " ".join(shq(p) for p in parts)


def selected_subs(a, targets):
    subs = [c for c in targets["subs"] if not a.only or c["project"] + "/" + c["sub"] in a.only]
    if not subs:
        raise CodemapError("no project/sub matches --only %s; use one of: %s"
                           % (", ".join(a.only or []), ", ".join(c["project"] + "/" + c["sub"] for c in targets["subs"])))
    return subs


def emit(lines, data, as_json):
    """Print the result: the screen text (at most 40 lines / 30,000 characters, with the way to get the rest) or JSON."""
    if as_json:
        text = json.dumps(data, ensure_ascii=False, indent=1, sort_keys=True)
        if len(text) > MAX_SCREEN_CHARS:
            for sub in data.get("subs", []):
                sub["files"]["changed_paths"] = []
                sub["warnings"] = sub["warnings"][:5]
            data["truncated"] = True
            text = json.dumps(data, ensure_ascii=False, indent=1, sort_keys=True)[:MAX_SCREEN_CHARS]
        print(text)
        return
    if len(lines) > MAX_SCREEN_LINES:
        more = len(lines) - (MAX_SCREEN_LINES - 1)
        lines = lines[:MAX_SCREEN_LINES - 1] + ["... %d more line(s); the full result: add --json (or --summary FILE)" % more]
    text = "\n".join(lines)
    if len(text) > MAX_SCREEN_CHARS:
        text = text[:MAX_SCREEN_CHARS - 80].rsplit("\n", 1)[0] + "\n... cut at %d characters; add --json" % MAX_SCREEN_CHARS
    print(text)


def load_prev(out, cfg, full):
    """-> (files of the previous index or None, note or None)."""
    ix = os.path.join(out, "_index", "%s.%s.symbols.json" % (cfg["project"], cfg["sub"]))
    if not os.path.isfile(ix):
        return None, None
    try:
        with open(ix, encoding="utf-8") as fh:
            old = json.load(fh)
        files = old["files"]
        ok = isinstance(files, dict)
    except (OSError, ValueError, KeyError, TypeError):
        return None, "note: the previous index could not be read; full build"
    if not ok or old.get("format") != FORMAT or old.get("generator") != "codemap.py " + VERSION:
        return None, "note: the previous index is from another codemap format or version; full build"
    if not any(isinstance(f, dict) and f.get("sha") for f in files.values()):
        return None, "note: the previous index has no file fingerprints; full build"
    return {k: f for k, f in files.items() if isinstance(f, dict)}, None


def default_worksheet(out, cfg):
    return os.path.join(out, "_index", "%s.%s.worksheet.json" % (cfg["project"], cfg["sub"]))


def cmd_build(a):
    ws = load_worksheet(a.descriptions) if a.descriptions else None
    targets = targets_from_args(a)
    workspace = a.root or os.getcwd()
    subs = selected_subs(a, targets)
    if ws is not None and not any(c["project"] == ws.get("project") and c["sub"] == ws.get("sub") for c in subs):
        raise CodemapError("worksheet %s is for %s/%s, which is not among the subs being built (%s); give the worksheet "
                           "written for this project/sub" % (a.descriptions, ws.get("project"), ws.get("sub"),
                                                              ", ".join(c["project"] + "/" + c["sub"] for c in subs)))
    summary, lines, subdata, strict_hit = [], [], [], False
    for cfg in subs:
        tag = cfg["project"] + "/" + cfg["sub"]
        prev, note = load_prev(a.out, cfg, a.full)
        track = {}
        index = build_sub(cfg, workspace, prev, a.full, track=track)
        mine = ws if ws is not None and (ws.get("project"), ws.get("sub")) == (cfg["project"], cfg["sub"]) else None
        descs, warns = apply_worksheet(mine, index) if mine is not None else ({}, [])
        stat = {}
        cm, pages = render(index, a.out, descs, stat)
        ix = os.path.join(a.out, "_index", "%s.%s.symbols.json" % (cfg["project"], cfg["sub"]))
        write_text(ix, json.dumps(index, ensure_ascii=False, sort_keys=True, separators=(",", ":")))
        write_flat(index, os.path.join(a.out, cfg["project"], cfg["sub"], "symbols.json"))
        chk = check_index(index, workspace, targets_cfg=cfg)
        st = index["stats"]
        row = {"sub": tag, "code_files": sum(t["code_files"] for t in index["trees"]),
               "symbols": sum(t["symbols"] for t in index["trees"]), "pages": len(pages) + 2,
               "unsupported": {k: v["files"] for k, v in st["unsupported"].items()},
               "partial": len(st["partial"]), "excluded": st["excluded"], "name_on_line": chk,
               "lang": {k: v for k, v in st["lang"].items()}, "out": cm.replace("\\", "/"), "index": ix.replace("\\", "/")}
        summary.append(row)
        # the worksheet of this sub, to say whether changed / added files still need a description
        wpath = a.descriptions if mine is not None else default_worksheet(a.out, cfg)
        wdata = mine
        if wdata is None and os.path.isfile(wpath):
            try:
                wdata = load_worksheet(wpath)
            except CodemapError:
                wdata = None
        fresh = {e.get("path") for e in (wdata or {}).get("files", []) if isinstance(e, dict) and e.get("description")
                 and e.get("sha") == index["files"].get(e.get("path"), {}).get("sha")}
        todo = [k for k in track["changed"] + track["added"]
                if index["files"][k]["status"] in ("ok", "partial") and k not in fresh]
        nxt = ["%s check --index %s" % (ENGINE_CMD, row["index"])]
        if stat["written"]:
            nxt.append("review the staged pages in %s, then publish code-map/ and symbols.json with the normal publish "
                       "steps (references/publish.md); keep _index/ outside the KB" % row["out"])
        if wdata is not None and todo:
            nxt.append("%s worksheet %s --merge %s --out %s" % (ENGINE_CMD, target_args(a, tag if len(subs) > 1 else None),
                                                               wpath, wpath))
        sub_lines = ["%s: %d code files, %d symbols, %d pages, unsupported %s, partial %d, name-on-line %d/%d"
                     % (tag, row["code_files"], row["symbols"], row["pages"], row["unsupported"] or "-", row["partial"],
                        chk["ok"], chk["total"]),
                     "files: changed %d, added %d, removed %d, unchanged %d; pages written %d of %d"
                     % (len(track["changed"]), len(track["added"]), len(track["removed"]), track["unchanged"],
                        len(stat["written"]), stat["total"])]
        if note:
            sub_lines.append(note)
        if stat["orphans"]:
            sub_lines.append("orphan pages (no longer in the map; delete them before publishing): " + ", ".join(stat["orphans"][:8])
                             + (" ..." if len(stat["orphans"]) > 8 else ""))
        sub_lines += warns[:5] + (["... %d more warning(s); add --json" % (len(warns) - 5)] if len(warns) > 5 else [])
        sub_lines += ["next: " + n for n in nxt]
        lines += sub_lines
        changed_paths = (track["changed"] + track["added"])[:CHANGED_PATHS_MAX]
        subdata.append({"tag": tag, "files": {"changed": len(track["changed"]), "added": len(track["added"]),
                                              "removed": len(track["removed"]), "unchanged": track["unchanged"],
                                              "changed_paths": changed_paths},
                        "pages": {"written": len(stat["written"]), "total": stat["total"]},
                        "orphans": stat["orphans"], "warnings": warns, "note": note or "", "next": nxt})
        strict_hit = strict_hit or bool(warns)
    if a.summary:
        write_text(a.summary, json.dumps(summary, ensure_ascii=False, indent=1, sort_keys=True))
    code = 1 if (strict_hit and a.strict_descriptions) else 0
    emit(lines, {"result": "ok" if code == 0 else "finding", "subs": subdata}, a.json)
    return code


def merge_worksheet(entries, old):
    """Carry descriptions of files with an unchanged sha over from the old worksheet; mark changed files stale."""
    old_files = {e.get("path"): e for e in old["files"] if isinstance(e, dict)}
    for e in entries:
        o = old_files.get(e["path"])
        if o is None:
            continue
        if o.get("sha") == e["sha"]:
            e["description"] = o.get("description") if isinstance(o.get("description"), str) else ""
            if not e["description"] and o.get("stale") is True:      # still waiting for a new text: stays stale
                e["stale"] = True
                if isinstance(o.get("previous_description"), str) and o["previous_description"]:
                    e["previous_description"] = o["previous_description"]
            pool = {}
            for s in o.get("symbols") or []:
                if isinstance(s, dict) and isinstance(s.get("description"), str):
                    pool.setdefault((s.get("name"), s.get("kind")), []).append(s["description"])
            for s in e["symbols"]:
                q = pool.get((s["name"], s["kind"]))
                if q:
                    s["description"] = q.pop(0)
        else:
            prev = o.get("description") if isinstance(o.get("description"), str) and o.get("description") \
                else o.get("previous_description")
            e["stale"] = True
            if isinstance(prev, str) and prev:
                e["previous_description"] = prev
    return entries


def cmd_worksheet(a):
    targets = targets_from_args(a)
    subs = selected_subs(a, targets)
    if len(subs) != 1:
        raise CodemapError("worksheet handles one project/sub, found %d; add --only project/sub (one of: %s)"
                           % (len(subs), ", ".join(c["project"] + "/" + c["sub"] for c in subs)))
    cfg = subs[0]
    tag = cfg["project"] + "/" + cfg["sub"]
    old = load_worksheet(a.merge) if a.merge else None
    if old is not None and (old.get("project"), old.get("sub")) != (cfg["project"], cfg["sub"]):
        raise CodemapError("--merge worksheet %s is for %s/%s, not %s; give the worksheet of this project/sub"
                           % (a.merge, old.get("project"), old.get("sub"), tag))
    index = build_sub(cfg, a.root or os.getcwd(), facts=True)
    entries = []
    for key in sorted(index["files"], key=lambda k: (k.casefold(), k)):
        f = index["files"][key]
        if f["status"] not in ("ok", "partial"):
            continue
        entries.append({"path": key, "lang": f["lang"], "sha": f["sha"], "lines": f["lines"],
                        "imports": f["facts"]["imports"], "routes": f["facts"]["routes"],
                        "symbols": worksheet_symbols(f), "description": ""})
    if old is not None:
        merge_worksheet(entries, old)
    data = {"format": WORKSHEET_FORMAT, "project": cfg["project"], "sub": cfg["sub"], "files": entries}
    write_text(a.out, json.dumps(data, ensure_ascii=False, indent=1) + "\n")
    nsym = sum(len(e["symbols"]) for e in entries)
    fill = sum(1 for e in entries if not e["description"]) + sum(1 for e in entries for s in e["symbols"] if not s["description"])
    stale = sum(1 for e in entries if e.get("stale"))
    nxt = ('fill the "description" fields in %s using only this file (do not open source files), then: %s build %s '
           '--out <the same output folder as before> --descriptions %s' % (a.out, ENGINE_CMD, target_args(a), a.out))
    lines = ["%s: worksheet %s: %d files, %d symbols, descriptions to fill %d, stale %d"
             % (tag, a.out.replace("\\", "/"), len(entries), nsym, fill, stale), "next: " + nxt]
    emit(lines, {"result": "ok", "sub": tag, "worksheet": a.out.replace("\\", "/"), "files": len(entries), "symbols": nsym,
                 "to_fill": fill, "stale": stale, "next": nxt}, a.json)
    return 0


# --------------------------------------------------------------------------------------------- self-check
def short_name(q):
    last = re.split(r"::|\.", q)[-1]
    if "operator" in q:
        return "operator"
    return last.lstrip("~#")


def check_index(index, workspace, targets_cfg=None):
    roots = {}
    for t in (targets_cfg or {}).get("trees", []):
        roots[t.get("alias", "")] = os.path.normpath(os.path.join(workspace, t["src"]))
    if not roots:
        for t in index["trees"]:
            roots[t["alias"]] = os.path.normpath(os.path.join(workspace, t["src"]))
    total = ok = 0
    bad = []
    for key, f in index["files"].items():
        if not f["symbols"]:
            continue
        text, _ = read_text(os.path.join(roots[f["tree"]], f["rel"]))
        if text is None:
            continue
        lines = text.split("\n")
        for s in f["symbols"]:
            total += 1
            nm = short_name(s["name"])
            ln = lines[s["line"] - 1] if 0 < s["line"] <= len(lines) else ""
            if re.search(r"(?<![\w$])" + re.escape(nm) + r"(?![\w$])", ln) and s["begin"] <= s["line"] <= s["end"]:
                ok += 1
            elif len(bad) < 20:
                bad.append("%s:%d %s" % (key, s["line"], s["name"]))
    return {"total": total, "ok": ok, "bad_sample": bad}


def cmd_check(a):
    index = load_index(a.index)
    r = check_index(index, a.root or os.getcwd())
    print(json.dumps(r, ensure_ascii=False, indent=1))
    return 0 if r["ok"] == r["total"] else 1


# --------------------------------------------------------------------------------------------- lookup / resolve
_INDEX_CACHE = {}


def load_index(path):
    if path not in _INDEX_CACHE:
        with open(path, encoding="utf-8") as fh:
            ix = json.load(fh)
        if ix.get("format") != FORMAT:
            raise SystemExit("codemap: unknown index format in " + path)
        by_base = {}
        for key, f in ix["files"].items():
            by_base.setdefault(f["rel"].rsplit("/", 1)[-1], []).append(key)
        ix["_by_base"] = by_base
        _INDEX_CACHE[path] = ix
    return _INDEX_CACHE[path]


REF = re.compile(r"^\s*`?(?P<path>[^`:]+?(?:\.[\w]+)?)(?::(?P<l1>\d+)(?:\s*[-–]\s*(?P<l2>\d+))?)?`?\s*$")


def expand_aliases(p, aliases):
    for _ in range(4):
        changed = False
        for k in sorted(aliases, key=len, reverse=True):
            v = aliases[k]
            if k.endswith("/") and p.startswith(k):
                p = v + p[len(k):]
                changed = True
                break
            if not k.endswith("/") and p == k:
                p = v
                changed = True
                break
        if not changed:
            break
    return p


def containing(f, line):
    """Innermost symbol whose [doc or begin, end] holds the line (doc = comment block right above it)."""
    best = None
    for s in f["symbols"]:
        if s.get("doc", s["begin"]) <= line <= s["end"]:
            if best is None or (s["begin"], -s["end"]) > (best["begin"], -best["end"]):
                best = s
    return best


def resolve(ix, path, line, line2=None, aliases=None, hints=None, base=None):
    """Symbol that contains path:line. status: found | no-symbol | unsupported | not-code | not-parsed |
    line-out-of-range | no-file | ambiguous | other-tree | bad-ref | no-line.
    aliases: extra {"X/": "path/"}; hints: dir parts that narrow an ambiguous match; base: prefixes the page
    declares for its bare refs (e.g. ["E/"]), tried first."""
    res = {"status": "bad-ref", "ref_path": path, "line": line, "line2": line2}
    if not path:
        return res
    p = re.sub(r"^(?:\./)+", "", path.replace("\\", "/").strip())
    for pref in ix.get("strip_prefixes", []):   # e.g. the folder that holds the raw sources, written in front of a path
        if pref and p.startswith(pref):
            p = p[len(pref):]
            break
    al = dict(ix.get("aliases", {}))
    al.update(aliases or {})
    p = expand_aliases(p, al)
    cands = []
    trees = ix["trees"]
    # A path that starts like the KB copy of a source tree (the first folder of any kb_path, e.g. "src/") is a KB path.
    kb_roots = {t["kb_path"].split("/", 1)[0] + "/" for t in trees if t["kb_path"]}
    if any(p.startswith(r) for r in kb_roots):
        hit = None
        for t in trees:
            kp = t["kb_path"]
            if kp and p.startswith(kp):
                hit = t["alias"] + p[len(kp):]
                break
        if hit is None:
            res["status"] = "other-tree"
            return res
        if hit in ix["files"]:
            cands = [hit]
    else:
        for b in base or []:  # page-level prefix ("refs are relative to E/") tried first
            k = expand_aliases(b.replace("\\", "/") + p, al)
            if k.startswith("src/"):
                for t in trees:
                    if t["kb_path"] and k.startswith(t["kb_path"]):
                        k = t["alias"] + k[len(t["kb_path"]):]
                        break
            if k in ix["files"]:
                cands = [k]
                break
        if not cands:
            for t in trees:
                k = t["alias"] + p if not (t["alias"] and p.startswith(t["alias"])) else p
                if k in ix["files"] and k not in cands:
                    cands.append(k)
            single_exact = len(trees) == 1 and len(cands) == 1
            if not single_exact:
                bn = p.rsplit("/", 1)[-1]
                for k in ix["_by_base"].get(bn, []):
                    f = ix["files"][k]
                    full = f["tree"] + f["rel"]
                    if (full.endswith("/" + p) or f["rel"] == p or full == p) and k not in cands:
                        cands.append(k)
    if hints and len(cands) > 1:
        narrowed = [k for k in cands if any(h.replace("\\", "/").strip("/") in k for h in hints)]
        if narrowed:
            cands = narrowed
    if not cands:
        res["status"] = "no-file"
        return res
    if len(cands) > 1:
        res["status"] = "ambiguous"
        res["candidates"] = sorted(cands)
        return res
    key = cands[0]
    f = ix["files"][key]
    tree = next(t for t in trees if t["alias"] == f["tree"])
    res.update({"file": key, "tree": f["tree"], "tree_label": tree["label"], "page": f["page"], "anchor": f["anchor"],
                "link": "code-map/%s#%s" % (f["page"], f["anchor"])})
    if f["status"] == "unsupported":
        res["status"] = "unsupported"
        return res
    if f["status"] == "other":
        res["status"] = "not-code"
        for k in ("page", "anchor", "link"):
            res.pop(k, None)
        return res
    if f["status"] in ("large", "binary"):
        res["status"] = "not-parsed"
        return res
    if line is None:
        res["status"] = "no-line"
        return res
    if line < 1 or line > max(f["lines"], 1):
        res["status"] = "line-out-of-range"
        return res
    s = containing(f, line)
    via = "contains"
    if s is not None and line < s["begin"]:
        via = "doc-comment"
    if s is None and line2 is not None and line2 > line:
        later = [x for x in f["symbols"] if line < x.get("doc", x["begin"]) <= line2]
        if later:
            s = min(later, key=lambda x: (x.get("doc", x["begin"]), -x["end"]))
            via = "range-start"
    if not s:
        res["status"] = "no-symbol"
        return res
    res.update({"status": "found", "via": via, "symbol": s["name"], "kind": s["kind"], "sym_line": s["line"],
                "sym_begin": s["begin"], "sym_end": s["end"]})
    if line2 is not None:
        s2 = containing(f, line2)
        res["same_symbol_for_range"] = bool(s2 is s)
        if s2 is not None and s2 is not s:
            res["symbol2"] = s2["name"]
    fname = f["rel"].rsplit("/", 1)[-1]
    res["suggested"] = "`%s` → `%s` (line %d, src %s)" % (fname, s["name"], line, tree["label"])
    return res


def parse_ref(ref):
    m = REF.match(ref or "")
    if not m:
        return None, None, None
    l1 = int(m.group("l1")) if m.group("l1") else None
    l2 = int(m.group("l2")) if m.group("l2") else None
    return m.group("path").strip(), l1, l2


def cmd_lookup(a):
    ix = load_index(a.index)
    aliases = dict(x.split("=", 1) for x in (a.alias or []))
    path, l1, l2 = parse_ref(a.ref)
    r = resolve(ix, path, l1, l2, aliases, a.hint, a.base)
    r["ref"] = a.ref
    print(json.dumps(r, ensure_ascii=False, indent=1))
    return 0 if r["status"] == "found" else 3


def cmd_resolve(a):
    counts = {}
    out = []
    with open(a.inp, encoding="utf-8-sig") as fh:
        for no, raw in enumerate(fh, 1):
            raw = raw.strip()
            if not raw:
                continue
            item = json.loads(raw)
            ixp = item.get("index") or os.path.join(a.index_dir, "%s.%s.symbols.json" % (item["project"], item["sub"]))
            if not os.path.isfile(ixp):
                r = {"status": "no-index"}
            else:
                ix = load_index(ixp)
                if "ref" in item:
                    path, l1, l2 = parse_ref(item["ref"])
                else:
                    path, l1, l2 = item.get("path"), item.get("line"), item.get("line2")
                r = resolve(ix, path, l1, l2, item.get("aliases"), item.get("hint"), item.get("base"))
            item.update({"result": r})
            counts[r["status"]] = counts.get(r["status"], 0) + 1
            out.append(json.dumps(item, ensure_ascii=False, sort_keys=True))
    with open(a.out, "w", encoding="utf-8", newline="\n") as fh:
        fh.write("\n".join(out) + ("\n" if out else ""))
    print(json.dumps({"items": len(out), "status": counts}, ensure_ascii=False, sort_keys=True))
    return 0


def main(argv=None):
    ap = argparse.ArgumentParser(prog="codemap.py", description="Offline code map for a knowledge base")
    sp = ap.add_subparsers(dest="cmd", required=True)
    def target_options(p):
        p.add_argument("--targets")
        p.add_argument("--project")
        p.add_argument("--sub")
        p.add_argument("--src", help="source tree, relative to --root")
        p.add_argument("--label")
        p.add_argument("--kb-path", help="where the KB keeps a copy of this tree, e.g. src/<name>/")
        p.add_argument("--alias", help="prefix that tells this tree apart from the others in refs")
        p.add_argument("--module-depth", type=int, default=1)
        p.add_argument("--exclude", action="append", help="glob of files to leave out (third-party, generated); repeatable")
        p.add_argument("--title")
        p.add_argument("--root", help="folder the --src paths are relative to (default: the current folder)")
        p.add_argument("--only", action="append")
        p.add_argument("--json", action="store_true", help="the result as JSON instead of the short summary")

    b = sp.add_parser("build")
    target_options(b)
    b.add_argument("--out", required=True)
    b.add_argument("--summary")
    b.add_argument("--full", action="store_true", help="parse every file again (ignore the stored fingerprints)")
    b.add_argument("--descriptions", metavar="WORKSHEET", help="worksheet with descriptions to show on the pages")
    b.add_argument("--strict-descriptions", action="store_true", help="exit 1 when a description is stale or unknown")
    wk = sp.add_parser("worksheet", help="facts per file as JSON, for a model to add descriptions")
    target_options(wk)
    wk.add_argument("--out", required=True, metavar="FILE", help="the worksheet to write")
    wk.add_argument("--merge", metavar="OLD.json", help="carry descriptions of unchanged files over from this worksheet")
    lk = sp.add_parser("lookup")
    lk.add_argument("--index", required=True)
    lk.add_argument("--ref", required=True)
    lk.add_argument("--alias", action="append")
    lk.add_argument("--hint", action="append")
    lk.add_argument("--base", action="append")
    rs = sp.add_parser("resolve")
    rs.add_argument("--index-dir", default="")
    rs.add_argument("--in", dest="inp", required=True)
    rs.add_argument("--out", required=True)
    ex = sp.add_parser("export")
    ex.add_argument("--index", required=True)
    ex.add_argument("--out", required=True)
    ck = sp.add_parser("check")
    ck.add_argument("--index", required=True)
    ck.add_argument("--root")
    a = ap.parse_args(argv)
    try:
        return {"build": cmd_build, "worksheet": cmd_worksheet, "lookup": cmd_lookup, "resolve": cmd_resolve,
                "check": cmd_check, "export": cmd_export}[a.cmd](a)
    except CodemapError as exc:
        print("ERROR: %s" % exc, file=sys.stderr)
        return 2


def cli():
    """Command line: any other "codemap: ..." message (SystemExit with text) also becomes ERROR + exit 2."""
    try:
        return main()
    except SystemExit as exc:
        if isinstance(exc.code, str):
            print("ERROR: " + re.sub(r"^codemap:\s*", "", exc.code), file=sys.stderr)
            return 2
        raise


if __name__ == "__main__":
    sys.exit(cli())
