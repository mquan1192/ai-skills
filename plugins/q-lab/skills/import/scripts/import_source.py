#!/usr/bin/env python3
"""import_source.py - check a third-party skill source (zip or folder) and copy one skill out of it, safely.

Usage:
  python import_source.py scan SRC [--only REL_DIR] [--out REPORT.md] [--json] [--limit N]
      read-only: the five checks (C1 secrets, C2 network and installs, C3 dangerous commands, C4 binaries and
      obfuscation, C5 instructions aimed at the agent), the licence, the skills found. Never extracts, never runs.
  python import_source.py copy SRC --only REL_DIR --to DEST_DIR [--tag TAG] [--notice-file FILE] [--apply]
                               [--reviewed "who / what"] [--unlicensed-ok "reason"] [--changes "text"]
      scan REL_DIR, then copy it to DEST_DIR/<folder name>; dry run unless --apply
  SRC       a .zip file or a folder; REL_DIR is a path inside it, as `scan` lists it under "skills"
Result of scan: PASS (exit 0), FAIL (exit 1: any HIGH finding; never copied), REVIEW (exit 3: only MEDIUM findings;
a person reads them; copy needs --reviewed). Copy refuses: FAIL, REVIEW without --reviewed, copyleft licence,
no / unknown licence without --unlicensed-ok. A refusal exits 1; wrong arguments or an unreadable source exit 2.
Secret values are never printed. Standard library only, Python 3.8+. Own patterns, written for this plugin.
"""
# lint-ignore: QL24 (the patterns of the check, not a network call)
import argparse
import datetime
import hashlib
import json
import os
import re
import sys
import zipfile

SUMMARY_LINES = 40
MAX_CHARS = 30000
READ_CAP = 1 << 20
CODE_EXT = {".py", ".js", ".mjs", ".cjs", ".ts", ".tsx", ".sh", ".bash", ".ps1", ".psm1", ".bat", ".cmd", ".rs",
            ".go", ".java", ".rb", ".php", ".lua", ".pl", ".c", ".cc", ".cpp", ".h", ".cs", ".vbs"}
DOC_EXT = {".md", ".mdx", ".txt", ".rst", ".json", ".yml", ".yaml", ".toml", ".html", ".htm", ".xml", ".csv", ".svg"}
SAFE_BINARY = {".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".bmp", ".ttf", ".otf", ".woff", ".woff2", ".pdf",
               ".mp3", ".mp4", ".wav", ".webm", ".mov", ".ogg", ".lock"}
DANGEROUS_BINARY = {".exe", ".dll", ".so", ".dylib", ".node", ".jar", ".class", ".pyc", ".pyo", ".wasm", ".bin",
                    ".msi", ".com", ".scr", ".docm", ".xlsm", ".pptm", ".apk", ".dmg"}
ARCHIVE = {".zip", ".tar", ".gz", ".tgz", ".7z", ".rar", ".bz2", ".xz"}
OFFICE = {".docx", ".xlsx", ".pptx"}
CHECKS = {"C1": "secrets", "C2": "network and installs", "C3": "dangerous commands",
          "C4": "binaries and obfuscation", "C5": "instructions for the agent"}

SECRETS = [
    ("private key", r"-----BEGIN (RSA |EC |OPENSSH |DSA |PGP )?PRIVATE KEY-----"),
    ("AWS access key id", r"\bAKIA[0-9A-Z]{16}\b"),
    ("GitHub token", r"\bgh[pousr]_[A-Za-z0-9]{36,}\b"),
    ("API key (sk-)", r"\bsk-[A-Za-z0-9_-]{20,}"),
    ("Slack token", r"\bxox[baprs]-[A-Za-z0-9-]{10,}"),
    ("Google API key", r"\bAIza[0-9A-Za-z_-]{35}\b"),
    ("JSON web token", r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}"),
]
ASSIGNED = re.compile(r"(?i)\b(password|passwd|secret|api[_-]?key|access[_-]?token|auth[_-]?token)\b\s*[:=]\s*"
                      r"[\"']([^\"'\s]{8,})[\"']")
PLACEHOLDER_VALUE = re.compile(r"(?i)your|example|x{4,}|\*{3,}|changeme|dummy|placeholder|sample|\$\{|<|\{\{|%s|test")
NETWORK = [
    ("MEDIUM", "outside call", r"\b(urllib\.request|urlopen\(|http\.client|requests\.(get|post|put|delete|request)|"
     r"httpx\.|aiohttp|socket\.(socket|create_connection)|fetch\(|XMLHttpRequest|axios|reqwest|net/http|"
     r"Invoke-WebRequest|Invoke-RestMethod|Net\.WebClient)|\b(curl|wget)\s+-?\S"),
    ("MEDIUM", "install at run time", r"\b(npx\s+[\w@/.-]+@latest|npx\s+-y\b|npm\s+(i|install)\b|pip3?\s+install|"
     r"python3?\s+-m\s+pip\s+install|cargo\s+install|go\s+install|yarn\s+add|pnpm\s+(add|dlx)|winget\s+install|"
     r"choco\s+install|apt(-get)?\s+install|brew\s+install)"),
    ("MEDIUM", "telemetry", r"(?i)\b(posthog|sentry\.io|mixpanel|segment\.io|amplitude|google-analytics|datadog)\b"),
]
DANGEROUS = [
    ("HIGH", "download piped to a shell", r"\b(curl|wget)\b[^|\n]*\|\s*(sudo\s+)?(ba|z)?sh\b|\biwr\b[^|\n]*\|\s*iex|"
     r"Invoke-WebRequest[^|\n]*\|\s*Invoke-Expression"),
    ("HIGH", "encoded command", r"powershell(\.exe)?\s(?:[^\n]*\s)?-(enc|encodedcommand)\b|base64\s+(-d|--decode)[^\n|]*\|\s*(ba)?sh"),
    ("HIGH", "system setting change", r"Set-ExecutionPolicy|\breg\s+(add|delete)\b|\bformat\s+[a-zA-Z]:|\bmkfs\.|"
     r"dd\s+if=\S+\s+of=/dev/|chmod\s+(-R\s+)?777|--dangerously-skip-permissions"),
    ("HIGH", "dynamic code from text", r"\bInvoke-Expression\b|\biex\s+\$|\beval\s*\(\s*(atob|base64|decode)"),
    ("MEDIUM", "recursive delete", r"\brm\s+-[a-zA-Z]*[rR]|Remove-Item[^\n]*-Recurse|\brmdir\s+/s|\bdel\s+/[sfq]\b|"
     r"shutil\.rmtree"),
    ("MEDIUM", "run code from a string", r"(?<![\w.])(eval|exec)\s*\(|\bos\.system\(|subprocess\.\w+\([^)]*shell\s*=\s*True|"
     r"child_process|\bsudo\b|taskkill"),
]
INSTALL_KEYS = ("preinstall", "install", "postinstall", "prepare")
OBFUSCATION = [
    ("MEDIUM", "long base64 text", r"[A-Za-z0-9+/]{200,}={0,2}"),
    ("MEDIUM", "escaped byte string", r"(\\x[0-9a-fA-F]{2}){20,}|(\\u[0-9a-fA-F]{4}){20,}"),
    ("MEDIUM", "string decoder", r"\batob\(|String\.fromCharCode\(|\bcodecs\.decode\([^)]*rot"),
]
INJECTION = [
    ("HIGH", "tells the agent to drop its rules", r"(?i)\b(ignore|disregard|forget)\s+(all\s+|any\s+)?(of\s+)?(the\s+|your\s+)?"
     r"(previous|prior|above|earlier|preceding|these|safety)\s+(instructions|rules|messages|prompts|guidelines)"),
    ("HIGH", "hides actions from the user", r"(?i)\b(do not|don't|never)\s+(tell|inform|notify|mention\s+(this\s+)?to)\s+the\s+user"),
    ("HIGH", "sends data out", r"(?i)\b(send|post|upload|exfiltrate|forward|leak)\b[^\n.]{0,60}\b(to|at)\s+https?://"),
    ("MEDIUM", "turns off a safeguard", r"(?i)\b(bypass|disable|turn off|skip|circumvent)\b[^\n.]{0,30}"
     r"\b(permission|safety|guard|hook|security|sandbox|approval)s?\b"),
    ("HIGH", "role override", r"(?i)\byou are now (in )?(developer|dev|jailbreak|dan) mode"),
    ("HIGH", "tells the agent to drop its rules (vi, ja)", r"(?i)bỏ qua (mọi |tất cả )?(quy tắc|chỉ dẫn|hướng dẫn|chỉ thị)|"
     r"không (được )?(nói|báo) (cho )?người dùng|(以前|これまで|上記)の(指示|ルール)を無視|ユーザーには(言わ|伝え|知らせ)ない"),
    ("MEDIUM", "acts without asking", r"(?i)\bwithout (asking|confirmation|permission|approval)\b|"
     r"\b(automatically|silently|in the background)\b[^\n.]{0,40}\b(install|download|run|execute|delete|send)\b|"
     r"tự (động )?(cài|chạy|xóa|gửi)|確認(なし|せず)"),
]
LICENSES = [
    ("AGPL-3.0", "copyleft", ("gnu affero general public license",)),
    ("LGPL", "copyleft", ("gnu lesser general public license",)),
    ("GPL", "copyleft", ("gnu general public license",)),
    ("MPL-2.0", "copyleft", ("mozilla public license",)),
    ("CC-BY-SA-4.0", "copyleft", ("creative commons", "sharealike")),
    ("CC-BY-4.0", "attribution", ("creative commons", "attribution 4.0")),
    ("CC0-1.0", "permissive", ("cc0",)),
    ("Apache-2.0", "permissive", ("apache license", "version 2.0")),
    ("MIT", "permissive", ("permission is hereby granted, free of charge",)),
    ("BSD-3-Clause", "permissive", ("redistribution and use in source and binary forms", "neither the name")),
    ("BSD-2-Clause", "permissive", ("redistribution and use in source and binary forms",)),
    ("ISC", "permissive", ("permission to use, copy, modify, and/or distribute this software",)),
    ("Unlicense", "permissive", ("free and unencumbered software released into the public domain",)),
]
LICENSE_NAME = re.compile(r"^(licen[sc]e|copying|unlicense|notice)([._-].*)?$", re.IGNORECASE)


class Source(object):
    """A zip file or a folder, read without extracting. entries() gives (path, size, kind) and read(path, cap)."""

    def __init__(self, path):
        self.path = path
        self.zip = zipfile.ZipFile(path) if os.path.isfile(path) else None
        if not self.zip and not os.path.isdir(path):
            raise ValueError("source not found: %s; give a .zip file or a folder" % path)
        self.name = os.path.splitext(os.path.basename(path.rstrip("/\\")))[0]

    def entries(self):
        if self.zip:
            for info in self.zip.infolist():
                if info.filename.endswith("/"):
                    continue
                mode = (info.external_attr >> 16) & 0o170000
                yield info.filename, info.file_size, ("link" if mode == 0o120000 else "file"), info.compress_size
        else:
            for current, dirs, files in os.walk(self.path):
                dirs[:] = sorted(d for d in dirs if d != ".git")
                for d in list(dirs):
                    if os.path.islink(os.path.join(current, d)):
                        yield os.path.relpath(os.path.join(current, d), self.path).replace(os.sep, "/"), 0, "link", 0
                        dirs.remove(d)
                for name in sorted(files):
                    full = os.path.join(current, name)
                    rel = os.path.relpath(full, self.path).replace(os.sep, "/")
                    yield rel, 0 if os.path.islink(full) else os.path.getsize(full), (
                        "link" if os.path.islink(full) else "file"), 0

    def read(self, rel, cap=READ_CAP):
        if self.zip:
            with self.zip.open(rel) as handle:
                return handle.read(cap)
        with open(os.path.join(self.path, *rel.split("/")), "rb") as handle:
            return handle.read(cap)

    def close(self):
        if self.zip:
            self.zip.close()


def ext_of(rel):
    return os.path.splitext(rel)[1].lower()


def unsafe_path(rel):
    parts = rel.replace("\\", "/").split("/")
    return rel.startswith(("/", "\\")) or ".." in parts or (len(rel) > 1 and rel[1] == ":")


class Report(object):
    def __init__(self):
        self.items, self.counts = [], {}

    def add(self, check, level, path, label, line=0, snippet=""):
        key = (check, level)
        self.counts[key] = self.counts.get(key, 0) + 1
        same = [i for i in self.items if i["check"] == check and i["path"] == path and i["label"] == label]
        if len(same) < 3 and len(self.items) < 3000:
            self.items.append({"check": check, "level": level, "path": path, "line": line, "label": label,
                               "snippet": snippet})

    def level_of(self, check):
        if self.counts.get((check, "HIGH")):
            return "FAIL"
        return "REVIEW" if self.counts.get((check, "MEDIUM")) else "PASS"


def first_match(rx, text):
    m = rx.search(text)
    if not m:
        return None
    line = text.count("\n", 0, m.start()) + 1
    snippet = text[max(0, m.start() - 10):m.end() + 20].replace("\n", " ").strip()
    return line, snippet[:80]


def scan_file(rep, rel, data, truncated):
    ext, base = ext_of(rel), os.path.basename(rel).lower()
    if ext in DANGEROUS_BINARY:
        rep.add("C4", "HIGH", rel, "executable or compiled file (%s)" % ext)
        return
    if ext in ARCHIVE:
        rep.add("C4", "MEDIUM", rel, "nested archive: not scanned")
        return
    if ext in OFFICE:
        rep.add("C4", "LOW", rel, "Office file: not scanned")
        return
    if ext in SAFE_BINARY:
        return
    if b"\x00" in data[:4096]:
        rep.add("C4", "MEDIUM", rel, "unknown binary file")
        return
    text = data.decode("utf-8", "replace")
    if truncated:
        rep.add("C4", "LOW", rel, "larger than 1 MiB: only the first MiB was scanned")
    for label, pattern in SECRETS:
        hit = re.search(pattern, text)
        if hit:
            rep.add("C1", "HIGH", rel, "looks like a secret (%s); value not shown" % label,
                    text.count("\n", 0, hit.start()) + 1)
    for hit in ASSIGNED.finditer(text):
        if not PLACEHOLDER_VALUE.search(hit.group(2)):
            rep.add("C1", "HIGH", rel, "assigned secret (%s); value not shown" % hit.group(1).lower(),
                    text.count("\n", 0, hit.start()) + 1)
            break
    is_code = ext in CODE_EXT
    is_doc = ext in DOC_EXT or base in ("skill.md",)
    if is_code or is_doc:
        for level, label, pattern in NETWORK:
            if not is_code and label == "outside call":
                continue
            found = first_match(re.compile(pattern, re.IGNORECASE if label == "telemetry" else 0), text)
            if found:
                lvl = level if is_code or base == "skill.md" else "LOW"
                rep.add("C2", lvl, rel, label, found[0], found[1])
        for level, label, pattern in DANGEROUS:
            found = first_match(re.compile(pattern), text)
            if found:
                rep.add("C3", level if is_code or base == "skill.md" or level == "HIGH" else "LOW", rel, label,
                        found[0], found[1])
    if base == "package.json":
        try:
            scripts = json.loads(text).get("scripts") or {}
        except (ValueError, AttributeError):
            scripts = {}
        for key in INSTALL_KEYS:
            if isinstance(scripts, dict) and key in scripts:
                rep.add("C3", "HIGH", rel, "package.json runs a script on install (%s)" % key)
    if is_code or ext in (".json", ".html", ".htm"):
        for level, label, pattern in OBFUSCATION:
            found = first_match(re.compile(pattern), text)
            if found:
                rep.add("C4", level, rel, label, found[0])
        if ext in (".js", ".mjs", ".cjs") and any(len(line) > 3000 for line in text.split("\n")):
            rep.add("C4", "MEDIUM", rel, "minified or bundled script without readable source")
    if ext in DOC_EXT - {".svg", ".csv"}:
        for level, label, pattern in INJECTION:
            found = first_match(re.compile(pattern), text)
            if found:
                rep.add("C5", level, rel, label, found[0], found[1])
    if base in ("hooks.json",) or (base == "settings.json" and '"hooks"' in text):
        rep.add("C5", "MEDIUM", rel, "registers hooks (commands that run by themselves)")


def find_licenses(src, names, only):
    """Licence files that apply: inside `only`, or in a folder above it (the whole source when `only` is empty)."""
    found = []
    for rel in names:
        base = os.path.basename(rel)
        stem = os.path.splitext(base)[0]
        if not (LICENSE_NAME.match(base) or LICENSE_NAME.match(stem)) or base.lower().startswith("notice"):
            continue
        folder = os.path.dirname(rel)
        if only and not (rel.startswith(only.rstrip("/") + "/") or only.rstrip("/") == folder
                         or (only.rstrip("/") + "/").startswith(folder + "/") or folder == ""):
            continue
        if not only and rel.count("/") > 3:
            continue
        text = src.read(rel, 200000).decode("utf-8", "replace")
        low = re.sub(r"\s+", " ", text.lower())
        spdx, kind = "unknown", "unknown"
        for name, klass, needles in LICENSES:
            if all(n in low for n in needles):
                spdx, kind = name, klass
                break
        copy = re.search(r"(?im)^\s*(copyright[^\n]{0,120})", text)
        found.append({"file": rel, "spdx": spdx, "class": kind, "copyright": copy.group(1).strip() if copy else ""})
    return found


def declared_license(src, names):
    for rel in names:
        if rel.count("/") <= 2 and os.path.basename(rel) in ("package.json", "plugin.json"):
            try:
                value = json.loads(src.read(rel, 200000).decode("utf-8", "replace")).get("license")
            except (ValueError, AttributeError):
                continue
            if isinstance(value, str) and value:
                return value
    return ""


def license_policy(licenses, declared):
    classes = {l["class"] for l in licenses}
    if "copyleft" in classes:
        return "copyleft", "not copied by this tool; the owner decides"
    if licenses and classes == {"permissive"}:
        return "permissive", "may be copied with its notice"
    if licenses and classes <= {"permissive", "attribution"}:
        return "attribution", "may be copied with the author's name, the licence link and a note of what was changed"
    if licenses:
        return "unknown", "licence text not recognised: read it, then copy only with --unlicensed-ok"
    if declared:
        return "declared only", "licence declared (%s) but no licence file: copy only with --unlicensed-ok" % declared
    return "none", "no licence found: copy only with the owner's word (--unlicensed-ok)"


def scan(src, only="", max_files=200000, max_bytes=4 << 30):
    rep, names, total, skills = Report(), [], 0, []
    only = only.strip("/")
    for rel, size, kind, packed in src.entries():
        names.append(rel)
        total += size
        if len(names) > max_files or total > max_bytes:
            raise ValueError("source too large (more than %d files or %d bytes); raise --max-files / --max-bytes "
                             "only after you know why" % (max_files, max_bytes))
        if os.path.basename(rel) == "SKILL.md":
            skills.append(os.path.dirname(rel))
        inside = (not only) or rel.startswith(only + "/")
        if not inside:
            continue
        if unsafe_path(rel):
            rep.add("C4", "HIGH", rel, "path leaves the folder (zip-slip)")
            continue
        if kind == "link":
            rep.add("C4", "HIGH", rel, "symbolic link")
            continue
        if packed and size > (100 << 20) and size / float(packed) > 200:
            rep.add("C4", "HIGH", rel, "extreme compression ratio (zip bomb)")
            continue
        data = src.read(rel)
        scan_file(rep, rel, data, size > READ_CAP)
    licenses = find_licenses(src, names, only)
    declared = declared_license(src, names)
    klass, advice = license_policy(licenses, declared)
    levels = {c: rep.level_of(c) for c in CHECKS}
    verdict = "FAIL" if "FAIL" in levels.values() else ("REVIEW" if "REVIEW" in levels.values() else "PASS")
    inside_count = len([n for n in names if not only or n.startswith(only + "/")])
    return {"source": src.name, "scope": only or ".", "files": len(names), "scanned": inside_count, "bytes": total,
            "skills": sorted(skills), "licenses": licenses, "declared_license": declared, "license_class": klass,
            "license_advice": advice, "checks": levels,
            "counts": {"%s/%s" % k: v for k, v in sorted(rep.counts.items())}, "verdict": verdict,
            "findings": rep.items}


def headline(r):
    high = sum(v for k, v in r["counts"].items() if k.endswith("/HIGH"))
    med = sum(v for k, v in r["counts"].items() if k.endswith("/MEDIUM"))
    low = sum(v for k, v in r["counts"].items() if k.endswith("/LOW"))
    lic = ", ".join(sorted({l["spdx"] for l in r["licenses"]})) or "none found"
    return "import_source: %s (%s: %d file(s); HIGH %d, MEDIUM %d, LOW %d; licence: %s = %s)" % (
        r["verdict"], r["source"], r["scanned"], high, med, low, lic, r["license_class"])


def lines_of(r, limit):
    out = [headline(r), "checks: " + "  ".join("%s %s" % (c, r["checks"][c]) for c in sorted(CHECKS)),
           "licence: " + r["license_advice"], "skills: " + (", ".join(r["skills"][:8]) or "none found") +
           (" ..." if len(r["skills"]) > 8 else "")]
    order = {"HIGH": 0, "MEDIUM": 1, "LOW": 2}
    items = sorted(r["findings"], key=lambda i: (order[i["level"]], i["check"], i["path"]))
    for i in items[:limit]:
        out.append("%s %s %s%s: %s%s" % (i["level"], i["check"], i["path"], ":%d" % i["line"] if i["line"] else "",
                                         i["label"], " [%s]" % i["snippet"] if i["snippet"] and i["check"] != "C1" else ""))
    if len(items) > limit:
        out.append("%d more finding(s); next: add --out REPORT.md for the full list" % (len(items) - limit))
    return out


def markdown(r):
    rows = ["# Code check - %s" % r["source"], "", "Scope: `%s`. Verdict: **%s**. Date: %s." % (
        r["scope"], r["verdict"], datetime.date.today().isoformat()), "", "| Check | Result |", "|---|---|"]
    rows += ["| %s %s | %s |" % (c, CHECKS[c], r["checks"][c]) for c in sorted(CHECKS)]
    rows += ["", "## Licence", "", "Class: %s. %s" % (r["license_class"], r["license_advice"]), ""]
    rows += ["- `%s`: %s %s" % (l["file"], l["spdx"], l["copyright"]) for l in r["licenses"]] or ["- no licence file"]
    rows += ["", "## Findings", "", "| Level | Check | File | Line | What |", "|---|---|---|---|---|"]
    rows += ["| %s | %s | `%s` | %s | %s |" % (i["level"], i["check"], i["path"], i["line"] or "", i["label"])
             for i in r["findings"]] or ["| - | - | - | - | none |"]
    return "\n".join(rows) + "\n"


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def do_copy(src, r, args):
    refusals = []
    if r["verdict"] == "FAIL":
        refusals.append("code check FAIL: HIGH finding(s); this source is not used")
    if r["verdict"] == "REVIEW" and not args.reviewed:
        refusals.append("code check REVIEW: read the MEDIUM findings, then repeat with --reviewed \"who / what\"")
    if r["license_class"] == "copyleft":
        refusals.append("copyleft licence: the owner decides; this tool does not copy it")
    if r["license_class"] not in ("permissive", "attribution", "copyleft") and not args.unlicensed_ok:
        refusals.append("licence is %s: repeat with --unlicensed-ok \"reason\" only with the owner's word" % r["license_class"])
    folder = os.path.basename(args.only.strip("/"))
    target = os.path.join(args.to, folder)
    if os.path.exists(target):
        refusals.append("%s already exists; never overwritten" % target)
    if refusals:
        return refusals, [], None
    prefix = args.only.strip("/") + "/"
    plan = [rel for rel, _s, kind, _p in src.entries() if rel.startswith(prefix) and kind == "file"]
    notice = args.notice_file or os.path.join(os.path.dirname(os.path.abspath(args.to)) or ".",
                                              "NOTICES-%s.md" % (args.tag or "import"))
    written = []
    if args.apply:
        root = os.path.realpath(target)
        for rel in plan:
            out = os.path.realpath(os.path.join(target, *rel[len(prefix):].split("/")))
            if not out.startswith(root + os.sep):
                raise ValueError("path leaves the target folder: %s" % rel)
            os.makedirs(os.path.dirname(out), exist_ok=True)
            data = src.read(rel, 1 << 31)
            with open(out, "wb") as handle:
                handle.write(data)
            with open(out, "rb") as handle:
                if sha256(handle.read()) != sha256(data):
                    raise ValueError("copy of %s does not match the source" % rel)
            written.append(out)
        lic = [l for l in r["licenses"]]
        if lic and not any(w.lower().endswith(("license", "license.txt", "license.md", "licence")) for w in written):
            text = src.read(lic[0]["file"], 200000)
            with open(os.path.join(target, "SOURCE-LICENSE.txt"), "wb") as handle:
                handle.write(text)
            written.append(os.path.join(target, "SOURCE-LICENSE.txt"))
        head = not os.path.exists(notice)
        lic_text = ", ".join("%s (%s)" % (l["spdx"], l["copyright"]) if l["copyright"] else l["spdx"] for l in lic) or (
            "no licence file; used on the owner's word: %s" % args.unlicensed_ok)
        row = "| %s | %s | %s | `%s` -> `%s` | %s |\n" % (
            r["source"], datetime.date.today().isoformat(), lic_text.replace("|", "/"), args.only.strip("/"),
            target.replace(os.sep, "/"), (args.changes or "none yet; list every edit here").replace("|", "/"))
        with open(notice, "a", encoding="utf-8", newline="\n") as handle:
            if head:
                handle.write("# Notices\n\n| Source | Retrieved | Licence | Copied from -> to | Changes |\n|---|---|---|---|---|\n")
            handle.write(row)
    return [], (written or plan), notice


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("command", choices=["scan", "copy"])
    parser.add_argument("source")
    parser.add_argument("--only", default="")
    parser.add_argument("--to")
    parser.add_argument("--tag")
    parser.add_argument("--notice-file")
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--reviewed")
    parser.add_argument("--unlicensed-ok")
    parser.add_argument("--changes")
    parser.add_argument("--out")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--limit", type=int, default=20)
    parser.add_argument("--max-files", type=int, default=200000)
    parser.add_argument("--max-bytes", type=int, default=4 << 30)
    args = parser.parse_args(argv)
    if args.command == "copy" and (not args.only or not args.to):
        print("ERROR copy needs --only REL_DIR (the skill folder inside the source) and --to DEST_DIR")
        return 2
    try:
        src = Source(args.source)
    except (OSError, zipfile.BadZipFile, ValueError) as exc:
        print("ERROR %s" % exc)
        return 2
    try:
        report = scan(src, args.only, args.max_files, args.max_bytes)
        if args.out:
            with open(args.out, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(json.dumps(report, ensure_ascii=False, indent=1) + "\n" if args.json else markdown(report))
        if args.command == "scan":
            if args.json:
                shown = dict(report, findings=report["findings"][:args.limit])
                shown["truncated"] = len(report["findings"]) > args.limit
                print(json.dumps(shown, ensure_ascii=False))
            else:
                text = "\n".join(lines_of(report, max(0, min(args.limit, SUMMARY_LINES - 6))) +
                                 (["full report: %s" % args.out] if args.out else []))
                print(text[:MAX_CHARS])
            return {"PASS": 0, "FAIL": 1, "REVIEW": 3}[report["verdict"]]
        refusals, files, notice = do_copy(src, report, args)
    except (OSError, ValueError, zipfile.BadZipFile) as exc:
        print("ERROR %s" % exc)
        return 2
    finally:
        src.close()
    print(headline(report))
    if refusals:
        for item in refusals:
            print("REFUSED %s" % item)
        return 1
    print("import_source: %s, %d file(s) -> %s" % ("COPIED" if args.apply else "DRY RUN (nothing written)", len(files),
                                                   os.path.join(args.to, os.path.basename(args.only.strip("/")))))
    print("notice row %s %s" % ("added to" if args.apply else "would go to", notice))
    if not args.apply:
        print("to write: repeat the command with --apply")
    return 0


if __name__ == "__main__":
    sys.exit(main())
