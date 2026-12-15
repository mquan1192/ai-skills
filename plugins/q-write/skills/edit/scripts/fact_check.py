#!/usr/bin/env python3
"""fact_check.py - compare the numbers, dates, times and IDs of a source text with its edited or
translated version (skill writing-style). Read-only: writes a file only with --full.

Standard library only, Python 3.8+, no network, no log.

What it reads (per line, after Unicode NFKC, so full-width digits count):
  date    2026-12-07 · 2026/12/07 · 07/12/2026 (vi: day first; en, ja: both readings) · 07/12 ·
          ngày 7 tháng 12 năm 2026 · 2026年12月7日 · 12月7日 · 7 December 2026 · Dec 7, 2026 ·
          tháng 12/2026 · December 2026 · 2026年12月
  time    11:24 · 11:24:05 · 11h24 · 11時24分 · 11時 (not 11時間)
  id      a token that starts with a letter and holds a digit: DEMO-20260315-01, v2.2.0, TKT-0042, UTF-8;
          a digit-letter-digit token such as a hash (3fa9c1e0); a version 2.2.0 (compared as written)
  number  everything else that is a number; separators by language: vi 1.234,5 · en / ja 1,234.5;
          a scale word is applied: vi nghìn / ngàn / triệu / tỷ / tỉ · en thousand / million / billion ·
          ja 千 / 万 / 百万 / 千万 / 億 (so "1,35 triệu" = "1.35 million" = "135万")
Not read: numbers written as words (ba, three, 三), Roman numerals, sums such as 1億2000万.

Mode summary also checks, in the output only (a summary, minutes, a comparison):
  file    a file name or path with a known extension (spec_v2.pdf, docs/plan.md): must occur in the source text
  quote   text in quotes "…" “…” 「…」 『…』 (8 characters or more) or in `backticks`: must occur in the source
          text, spaces ignored; only when source and output have the same language
  An ADDED number that is a source number rounded (to 2 or more significant digits or to whole units), or
  the same value ×/÷ 100 or 1000 (unit change: % or ms -> s), is a hint, not an error.

Levels:
  MISSING  in the source, not in the output: error (mode keep), hint (mode summary)
  ADDED    in the output, not in the source: error in both modes (file, quote: mode summary only)
  A whole number from 0 to 10 is a hint only (often written as a word or a list number).
  --strict: hints fail too.

Examples:
  python fact_check.py VN_report.md JP_report.md
  python fact_check.py notes.md summary.md --mode summary --ui vi
  python fact_check.py src.md out.md --json --full facts.json
Exit code: 0 = no error; 1 = error (or hint with --strict); 2 = the command or a file cannot be used.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
import unicodedata

LANGS = ("vi", "ja", "en")
OUTPUT_CAP = 30000  # Claude Code cuts command output near this size
BINARY = (".docx", ".xlsx", ".pptx", ".pdf", ".doc", ".xls", ".ppt", ".zip")

MSG = {
    "en": {
        "summary": "fact_check: {result}; {missing} missing, {added} added, {hints} hint(s); facts: source {src}, output {out}; languages {sl} -> {ol}; mode {mode}",
        "missing": "MISSING {kind} \"{text}\" (source line {line}{more}): not in the output. Fix: copy it from the source, or tell the approver it was changed on purpose",
        "added": "ADDED {kind} \"{text}\" (output line {line}{more}): not in the source. Fix: remove it, or name its source",
        "hint_missing": "hint MISSING {kind} \"{text}\" (source line {line}{more}): {why}",
        "hint_added": "hint ADDED {kind} \"{text}\" (output line {line}{more}): {why}",
        "why_small": "small number, may be written as a word or a list number; check by eye",
        "why_summary": "mode summary: a summary may drop it; check that it is not important",
        "why_rounded": "near source number {near} (rounded or unit changed?); check that the value is right",
        "more_lines": ", {n} times",
        "rest": "... {n} more line(s). All of them: {cmd}",
        "err_read": "fact_check: cannot read {path}: {why}. Fix: give a UTF-8 text file (.md, .txt, .csv)",
        "err_binary": "fact_check: {path} is a {ext} file, not text. Fix: save it as text first; for a translated .pptx use pptx_check.py",
        "err_exists": "fact_check: --full {path} already exists; nothing was written. Fix: give a new file name",
        "err_regex": "fact_check: --ignore {pattern} is not a valid regular expression: {why}",
        "full_written": "full report: {path}",
    },
    "vi": {
        "summary": "fact_check: {result}; thiếu {missing}, thêm {added}, gợi ý {hints}; dữ kiện: nguồn {src}, bản ra {out}; ngôn ngữ {sl} -> {ol}; chế độ {mode}",
        "missing": "THIẾU {kind} \"{text}\" (nguồn dòng {line}{more}): bản ra không có. Sửa: chép đúng từ nguồn, hoặc ghi cho người duyệt là cố ý đổi",
        "added": "THÊM {kind} \"{text}\" (bản ra dòng {line}{more}): nguồn không có. Sửa: bỏ đi, hoặc ghi rõ nguồn",
        "hint_missing": "gợi ý THIẾU {kind} \"{text}\" (nguồn dòng {line}{more}): {why}",
        "hint_added": "gợi ý THÊM {kind} \"{text}\" (bản ra dòng {line}{more}): {why}",
        "why_small": "số nhỏ, có thể viết bằng chữ hoặc là số thứ tự; xem bằng mắt",
        "why_summary": "chế độ summary: bản tóm tắt được bỏ; kiểm xem có quan trọng không",
        "why_rounded": "gần số nguồn {near} (làm tròn hay đổi đơn vị?); kiểm lại giá trị",
        "more_lines": ", {n} lần",
        "rest": "... còn {n} dòng. Xem hết: {cmd}",
        "err_read": "fact_check: không đọc được {path}: {why}. Sửa: dùng file văn bản UTF-8 (.md, .txt, .csv)",
        "err_binary": "fact_check: {path} là file {ext}, không phải văn bản. Sửa: lưu thành văn bản trước; bản dịch .pptx thì dùng pptx_check.py",
        "err_exists": "fact_check: --full {path} đã có; chưa ghi gì. Sửa: đặt tên file mới",
        "err_regex": "fact_check: --ignore {pattern} không phải biểu thức chính quy hợp lệ: {why}",
        "full_written": "báo cáo đầy đủ: {path}",
    },
}
KIND = {"en": {"number": "number", "date": "date", "time": "time", "id": "ID", "file": "file", "quote": "quote"},
        "vi": {"number": "số", "date": "ngày", "time": "giờ", "id": "mã", "file": "tên file", "quote": "trích dẫn"}}

# ---- scale words ----
SCALE = {
    "vi": [("nghìn", 1e3), ("ngàn", 1e3), ("triệu", 1e6), ("tỷ", 1e9), ("tỉ", 1e9)],
    "en": [("thousand", 1e3), ("million", 1e6), ("billion", 1e9)],
    "ja": [("千万", 1e7), ("百万", 1e6), ("千", 1e3), ("万", 1e4), ("億", 1e8)],
}
_VI_LETTER = "A-Za-zÀ-ỹĐđ"
SCALE_RX = {
    "vi": re.compile(r"\s*(%s)(?![%s])" % ("|".join(w for w, _ in SCALE["vi"]), _VI_LETTER)),
    "en": re.compile(r"\s*(%s)(?![A-Za-z])" % "|".join(w for w, _ in SCALE["en"]), re.IGNORECASE),
    "ja": re.compile(r"(%s)" % "|".join(w for w, _ in SCALE["ja"])),
}

# ---- dates ----
B = r"(?<![0-9A-Za-z])"   # left edge: not inside a word or a number (Japanese text has no spaces)
E = r"(?![0-9A-Za-z])"
MONTHS = {m: i + 1 for i, m in enumerate(("jan", "feb", "mar", "apr", "may", "jun",
                                           "jul", "aug", "sep", "oct", "nov", "dec"))}
MON = r"(Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|June?|July?|Aug(?:ust)?|Sep(?:t(?:ember)?)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)\.?"
ORD = r"(?:st|nd|rd|th)?"
DATE_PATTERNS = [
    # (regex, reader) ; reader(match, lang) -> set of keys or None
    (re.compile(B + r"(\d{4})[-/.](\d{1,2})[-/.](\d{1,2})" + E), "ymd"),
    (re.compile(r"(?:(\d{4})\s*年\s*)?(\d{1,2})\s*月\s*(\d{1,2})\s*日"), "ja_md"),
    (re.compile(B + r"(\d{4})\s*年\s*(\d{1,2})\s*月(?!\s*\d)"), "ja_ym"),
    (re.compile(r"ngày\s+(\d{1,2})\s+tháng\s+(\d{1,2})(?:\s+năm\s+(\d{4}))?" + E, re.IGNORECASE), "vi_words"),
    (re.compile(r"tháng\s+(\d{1,2})\s*(?:/|năm)\s*(\d{4})" + E, re.IGNORECASE), "vi_ym"),
    (re.compile(B + r"(\d{1,2})" + ORD + r"\s+(?:of\s+)?" + MON + r"(?:,?\s+(\d{4}))?" + E, re.IGNORECASE), "en_dm"),
    (re.compile(B + MON + r"\s+(\d{1,2})" + ORD + r"(?:,?\s+(\d{4}))?" + E, re.IGNORECASE), "en_md"),
    (re.compile(B + MON + r"\s+(\d{4})" + E, re.IGNORECASE), "en_my"),
    (re.compile(B + r"(\d{1,2})[/.-](\d{1,2})[/.-](\d{4})" + E), "xy_y"),
    (re.compile(B + r"(\d{1,2})/(\d{1,2})(?![/\d])" + r"(?![0-9A-Za-z])"), "xy"),
]
TIME_PATTERNS = [
    re.compile(B + r"(\d{1,2}):(\d{2})(?::(\d{2}))?" + E),
    re.compile(B + r"(\d{1,2})h(\d{2})" + E),
    re.compile(r"(\d{1,2})時(?!間)(?:(\d{1,2})分)?"),
]
ID_LETTER = re.compile(B + r"[A-Za-z][A-Za-z0-9]*(?:[-_.][A-Za-z0-9]+)*" + E)
ID_HASH = re.compile(B + r"\d+[A-Za-z]+\d[A-Za-z0-9]*" + E)
NUMBER = re.compile(r"(?<![0-9])\d+(?:[.,]\d+)*")


def _ok(m, d):
    return 1 <= m <= 12 and 1 <= d <= 31


def _key(y, m, d):
    return ("date:%04d-%02d-%02d" % (y, m, d)) if y else ("date:--%02d-%02d" % (m, d))


def read_date(kind, g, lang):
    """Keys for one date match, or None when the numbers are not a date."""
    num = [int(x) if x and x.isdigit() else x for x in g]
    if kind == "ymd":
        y, m, d = num
        return {_key(y, m, d)} if _ok(m, d) else None
    if kind == "ja_md":
        y, m, d = num
        return {_key(y, m, d)} if _ok(m, d) else None
    if kind == "ja_ym" or kind == "vi_ym":
        y, m = (num[0], num[1]) if kind == "ja_ym" else (num[1], num[0])
        return {"date:%04d-%02d" % (y, m)} if 1 <= m <= 12 else None
    if kind == "vi_words":
        d, m, y = num
        return {_key(y, m, d)} if _ok(m, d) else None
    if kind == "en_dm":
        d, mon, y = num
        m = MONTHS[mon[:3].lower()]
        return {_key(y, m, d)} if _ok(m, d) else None
    if kind == "en_md":
        mon, d, y = num
        m = MONTHS[mon[:3].lower()]
        return {_key(y, m, d)} if _ok(m, d) else None
    if kind == "en_my":
        mon, y = num
        return {"date:%04d-%02d" % (y, MONTHS[mon[:3].lower()])}
    if kind in ("xy_y", "xy"):
        a, b = num[0], num[1]
        y = num[2] if kind == "xy_y" else None
        keys = set()
        if _ok(b, a):                      # day first (vi; also en / ja when it is the only reading)
            keys.add(_key(y, b, a))
        if lang != "vi" and _ok(a, b):     # month first (en, ja)
            keys.add(_key(y, a, b))
        return keys or None
    return None


def parse_number(tok, lang):
    """Return ("number", [values]) or ("id", tok) for a digit token."""
    thousands, decimal = (".", ",") if lang == "vi" else (",", ".")
    seps = re.findall(r"[.,]", tok)
    groups = re.split(r"[.,]", tok)
    if not seps:
        return "number", [float(tok)]
    if len(seps) == 1:
        head, tail = groups
        if seps[0] == thousands and len(tail) == 3:
            return "number", [float(head + tail)]
        if seps[0] == decimal or lang == "vi":   # vi "1.5" read leniently as a decimal
            return "number", [float(head + "." + tail)]
        return "number", [float(head), float(tail)]   # en / ja "1,5": a list
    if len(set(seps)) == 1:
        if seps[0] == thousands and all(len(x) == 3 for x in groups[1:]):
            return "number", [float("".join(groups))]
        if seps[0] == ",":                           # 1,2,3 (en / ja) or an odd list
            return "number", [float(x) for x in groups]
        return "id", tok                             # a version such as 2.2.0: as written
    # both separators: 1.234,5 (vi) or 1,234.5 (en / ja)
    if tok.count(decimal) == 1 and tok.rfind(decimal) > tok.rfind(thousands):
        whole, frac = tok.rsplit(decimal, 1)
        if all(len(x) == 3 for x in whole.split(thousands)[1:]):
            return "number", [float(whole.replace(thousands, "") + "." + frac)]
    return "id", tok


def fmt(value):
    return ("%.6f" % value).rstrip("0").rstrip(".") if abs(value) < 1e15 else repr(value)


def detect(text):
    ja = len(re.findall(r"[぀-ヿ一-鿿]", text))
    vi = len(re.findall(r"[ăâđêôơưạảấầẩẫậắằẳẵặẹẻẽếềểễệỉịọỏốồổỗộớờởỡợụủứừửữựỳỵỷỹĂÂĐÊÔƠƯ]", text))
    letters = max(1, len(re.findall(r"[^\W\d_]", text)))
    # shares, not counts: a short Vietnamese line has few marked letters, an English text may hold a Vietnamese name
    if ja and ja / letters >= 0.10:
        return "ja"
    if vi and vi / letters >= 0.03:
        return "vi"
    return "en"


def _mask(line, spans):
    chars = list(line)
    for a, b in spans:
        for i in range(a, b):
            chars[i] = " "
    return "".join(chars)


def _take(line, matches):
    """Choose non-overlapping matches: earliest start, then longest."""
    matches.sort(key=lambda t: (t[0], -(t[1] - t[0])))
    chosen, end = [], -1
    for t in matches:
        if t[0] >= end:
            chosen.append(t)
            end = t[1]
    return chosen


def extract(text, lang, ignore=()):
    """List of facts: {kind, text, keys, line, small}."""
    facts = []
    for lineno, raw in enumerate(text.splitlines(), 1):
        line = unicodedata.normalize("NFKC", raw).replace("−", "-")
        found = []
        # dates
        cands = []
        for rx, kind in DATE_PATTERNS:
            for m in rx.finditer(line):
                keys = read_date(kind, m.groups(), lang)
                if keys:
                    cands.append((m.start(), m.end(), "date", keys))
        found += _take(line, cands)
        line = _mask(line, [(a, b) for a, b, _, _ in found])
        # times
        cands = []
        for rx in TIME_PATTERNS:
            for m in rx.finditer(line):
                h, mi = int(m.group(1)), int(m.group(2) or 0)
                sec = m.group(3) if rx.groups >= 3 else None
                if h <= 24 and mi < 60:
                    key = "time:%02d:%02d" % (h, mi) + (":" + sec if sec else "")
                    cands.append((m.start(), m.end(), "time", {key}))
        chosen = _take(line, cands)
        found += chosen
        line = _mask(line, [(a, b) for a, b, _, _ in chosen])
        # IDs
        cands = []
        for rx in (ID_LETTER, ID_HASH):
            for m in rx.finditer(line):
                if any(c.isdigit() for c in m.group(0)):
                    cands.append((m.start(), m.end(), "id", {"id:" + m.group(0)}))
        chosen = _take(line, cands)
        found += chosen
        line = _mask(line, [(a, b) for a, b, _, _ in chosen])
        # numbers
        for m in NUMBER.finditer(line):
            kind, val = parse_number(m.group(0), lang)
            if kind == "id":
                found.append((m.start(), m.end(), "id", {"id:" + val}))
                continue
            scale = SCALE_RX[lang].match(line, m.end())
            factor = 1.0
            if scale and len(val) == 1:
                word = scale.group(1).lower()
                factor = dict((w.lower(), f) for w, f in SCALE[lang])[word]
            for v in val:
                found.append((m.start(), (scale.end() if factor != 1.0 else m.end()), "number",
                              {"number:" + fmt(v * factor)}))
        for start, end, kind, keys in sorted(found, key=lambda t: t[0]):
            shown = unicodedata.normalize("NFKC", raw)[start:end].strip() or next(iter(keys)).split(":", 1)[1]
            if any(rx.search(shown) for rx in ignore):
                continue
            key = next(iter(keys))
            small = kind == "number" and key.split(":", 1)[1] in {str(i) for i in range(11)}
            facts.append({"kind": kind, "text": shown, "keys": sorted(keys), "line": lineno, "small": small})
    return facts


# ---- mode summary: file names and quotes of the output must occur in the source ----
FILE_EXT = ("md txt csv tsv json jsonl yaml yml xml html htm css js ts py ps1 psm1 sh bat cmd ini cfg toml sql log "
            "docx doc xlsx xls xlsm pptx ppt pdf zip png jpg jpeg gif svg drawio c cpp h hpp cs java go rs").split()
FILE_RX = re.compile(r"(?<![\w./\\-])(?:[\w.-]+[/\\])*[\w][\w.-]*\.(?:%s)(?![\w])" % "|".join(FILE_EXT), re.IGNORECASE)
QUOTE_RX = re.compile(r"\"([^\"\n]{8,}?)\"|“([^”\n]{8,}?)”|「([^」\n]{8,}?)」|『([^』\n]{8,}?)』|`([^`\n]{2,}?)`")


def _flat(text):
    return re.sub(r"\s+", "", unicodedata.normalize("NFKC", text)).lower()


def claims(out_text, src_text, quotes=True, ignore=()):
    """ADDED items for file names / quotes of the output that the source text lacks (mode summary)."""
    src = _flat(src_text)
    seen, items = {}, []
    for lineno, raw in enumerate(out_text.splitlines(), 1):
        line = unicodedata.normalize("NFKC", raw)
        found = [("file", m.group(0)) for m in FILE_RX.finditer(line)]
        if quotes:
            found += [("quote", next(g for g in m.groups() if g is not None)) for m in QUOTE_RX.finditer(line)]
        for kind, text in found:
            text = text.strip()
            if not text or _flat(text) in src or any(rx.search(text) for rx in ignore):
                continue
            ident = (kind, text)
            if ident in seen:
                seen[ident]["count"] += 1
                continue
            seen[ident] = {"kind": kind, "text": text, "keys": [kind + ":" + text], "line": lineno, "small": False,
                           "type": "added", "level": "error", "why": None, "count": 1}
            items.append(seen[ident])
    return items


def _near(value, src_values):
    """A source number this value may be a rounded or unit-changed form of (a hint, not an error), else None."""
    def same(x, y):
        return abs(x - y) <= 1e-9 * max(1.0, abs(x), abs(y))
    for src in src_values:
        if src == 0 or same(value, src):
            continue
        for v in (value, value * 100, value / 100, value * 1000, value / 1000):
            if same(v, src):
                return src                                    # same value, other unit (% <-> share, ms <-> s)
            if any(same(v, round(src, k)) for k in range(4)):
                return src                                    # rounded to 0-3 decimals
            if any(same(v, float("%.*g" % (n, src))) for n in range(2, 7)):
                return src                                    # rounded to 2-6 significant digits
    return None


def compare(src_facts, out_facts, mode="keep", strict=False):
    src_keys = {k for f in src_facts for k in f["keys"]}
    src_numbers = sorted({float(k.split(":", 1)[1]) for f in src_facts for k in f["keys"] if k.startswith("number:")})
    out_keys = {k for f in out_facts for k in f["keys"]}

    def group(facts, other, label):
        seen = {}
        for f in facts:
            if any(k in other for k in f["keys"]):
                continue
            ident = (f["kind"], tuple(f["keys"]))
            if ident in seen:
                seen[ident]["count"] += 1
                continue
            level = "error"
            why = None
            if f["small"]:
                level, why = "hint", "why_small"
            elif label == "missing" and mode == "summary":
                level, why = "hint", "why_summary"
            elif label == "added" and mode == "summary" and f["kind"] == "number":
                near = _near(float(f["keys"][0].split(":", 1)[1]), src_numbers)
                if near is not None:
                    level, why = "hint", "why_rounded"
                    f = dict(f, near=fmt(near))
            if strict and level == "hint":
                level = "error"
            seen[ident] = dict(f, type=label, level=level, why=why, count=1)
        return list(seen.values())

    items = group(src_facts, out_keys, "missing") + group(out_facts, src_keys, "added")
    errors = sum(1 for i in items if i["level"] == "error")
    return items, errors


def render(item, ui):
    t = MSG[ui]
    more = t["more_lines"].format(n=item["count"]) if item["count"] > 1 else ""
    args = dict(kind=KIND[ui][item["kind"]], text=item["text"], line=item["line"], more=more)
    if item["level"] == "hint" and item["why"]:
        return t["hint_" + item["type"]].format(why=t[item["why"]].format(near=item.get("near", "")), **args)
    return t[item["type"]].format(**args)


def read_text(path, ui):
    ext = os.path.splitext(path)[1].lower()
    if ext in BINARY:
        raise ValueError(MSG[ui]["err_binary"].format(path=path, ext=ext))
    try:
        with open(path, "rb") as handle:
            data = handle.read()
        return data[3:].decode("utf-8") if data.startswith(b"\xef\xbb\xbf") else data.decode("utf-8")
    except (OSError, UnicodeDecodeError) as exc:
        raise ValueError(MSG[ui]["err_read"].format(path=path, why=exc.__class__.__name__))


def command_line(args, extra):
    parts = ["python", "-I", "-B", "fact_check.py", args.source, args.output]
    for flag, value in (("--from", args.src_lang), ("--to", args.out_lang), ("--mode", args.mode), ("--ui", args.ui)):
        if value and value not in ("auto", "keep", "en"):
            parts += [flag, value]
    if args.strict:
        parts.append("--strict")
    for pattern in args.ignore or ():
        parts += ["--ignore", pattern]
    return " ".join('"%s"' % p if " " in p else p for p in parts + extra)


def main(argv=None):
    ap = argparse.ArgumentParser(description="Compare numbers, dates, times and IDs of a source text and its edited "
                                             "or translated version.")
    ap.add_argument("source", help="source text file (UTF-8)")
    ap.add_argument("output", help="edited or translated text file (UTF-8)")
    ap.add_argument("--from", dest="src_lang", choices=("auto",) + LANGS, default="auto",
                    help="language of the source (default: detected)")
    ap.add_argument("--to", dest="out_lang", choices=("auto",) + LANGS, default="auto",
                    help="language of the output (default: detected)")
    ap.add_argument("--mode", choices=("keep", "summary"), default="keep",
                    help="keep: every fact must stay (edit, translate); summary: facts may be dropped, none added; "
                         "file names and quotes of the output must be in the source")
    ap.add_argument("--strict", action="store_true", help="hints fail too")
    ap.add_argument("--ignore", action="append", metavar="REGEX", help="skip facts whose text matches (repeatable)")
    ap.add_argument("--limit", type=int, default=30, help="item lines printed (default 30; 0 = all, still capped)")
    ap.add_argument("--json", action="store_true", help="machine-readable output")
    ap.add_argument("--full", metavar="FILE", help="also write the complete report as JSON to a new FILE")
    ap.add_argument("--ui", choices=("en", "vi"), default="en", help="message language (default en)")
    args = ap.parse_args(argv)
    t = MSG[args.ui]
    try:
        ignore = [re.compile(p) for p in (args.ignore or ())]
    except re.error as exc:
        sys.stderr.write(t["err_regex"].format(pattern=exc.pattern, why=exc) + "\n")
        return 2
    try:
        src_text, out_text = read_text(args.source, args.ui), read_text(args.output, args.ui)
    except ValueError as exc:
        sys.stderr.write("%s\n" % exc)
        return 2
    if args.full and os.path.exists(args.full):
        sys.stderr.write(t["err_exists"].format(path=args.full) + "\n")
        return 2
    sl = args.src_lang if args.src_lang != "auto" else detect(src_text)
    ol = args.out_lang if args.out_lang != "auto" else detect(out_text)
    src_facts, out_facts = extract(src_text, sl, ignore), extract(out_text, ol, ignore)
    items, errors = compare(src_facts, out_facts, args.mode, args.strict)
    if args.mode == "summary":
        reported = {i["text"] for i in items if i["type"] == "added"}
        extra = [i for i in claims(out_text, src_text, sl == ol, ignore) if i["text"] not in reported]
        items += extra
        errors += len(extra)
    items.sort(key=lambda i: (i["level"] != "error", i["type"], i["line"]))
    result = "FAIL" if errors else "PASS"
    counts = {"missing": sum(1 for i in items if i["type"] == "missing" and i["level"] == "error"),
              "added": sum(1 for i in items if i["type"] == "added" and i["level"] == "error"),
              "hints": sum(1 for i in items if i["level"] == "hint"),
              "source_facts": len(src_facts), "output_facts": len(out_facts)}
    report = {"result": result, "mode": args.mode, "source_lang": sl, "output_lang": ol, "counts": counts,
              "items": [{k: i[k] for k in ("type", "level", "kind", "text", "line", "count", "keys")} for i in items]}
    if args.full:
        with open(args.full, "w", encoding="utf-8") as handle:
            json.dump(report, handle, ensure_ascii=False, indent=1)
    rest_cmd = command_line(args, ["--full", "facts.json"]) if not args.full else None
    if args.json:
        report["truncated"] = False
        report["next"] = None
        text = json.dumps(report, ensure_ascii=False, indent=1)
        while len(text) > OUTPUT_CAP and report["items"]:
            report["items"] = report["items"][: len(report["items"]) // 2]
            report["truncated"], report["next"] = True, rest_cmd or args.full
            text = json.dumps(report, ensure_ascii=False, indent=1)
        sys.stdout.write(text + "\n")
    else:
        lines = [t["summary"].format(result=result, missing=counts["missing"], added=counts["added"],
                                     hints=counts["hints"], src=len(src_facts), out=len(out_facts), sl=sl, ol=ol,
                                     mode=args.mode)]
        shown = items if args.limit <= 0 else items[: args.limit]
        size = len(lines[0])
        printed = 0
        for item in shown:
            line = render(item, args.ui)
            if size + len(line) + 200 > OUTPUT_CAP:
                break
            lines.append(line)
            size += len(line) + 1
            printed += 1
        if printed < len(items):
            lines.append(t["rest"].format(n=len(items) - printed, cmd=rest_cmd or args.full))
        if args.full:
            lines.append(t["full_written"].format(path=args.full))
        sys.stdout.write("\n".join(lines) + "\n")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
