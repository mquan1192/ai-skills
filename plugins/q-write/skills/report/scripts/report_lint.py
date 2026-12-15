#!/usr/bin/env python3
"""report_lint.py - machine checks for the wording and frame of a report draft (report skill).

Rules:
  R01 FAIL   placeholder left: TODO, TBD, XXX, ???, ○○, 〇〇, [...]
  R02 CHECK  conclusion not first: the first section after the title is not a summary / decision section
             (types report, status, approval; minutes: the decisions section comes before the discussion)
  R03 CHECK  section numbers skip or repeat at one heading level (1, 2, 4 / I, II, IV / 第1, 第3)
  R04 CHECK  more than one date format in the report (dd/mm/yyyy, yyyy-mm-dd, yyyy/mm/dd, ngày … tháng … năm …,
             yyyy年m月d日, d Month yyyy)
  R05 CHECK  (vi) number written the English way: 1,234 or 12.5 with a unit (Vietnamese: 1.234 / 12,5)
  R06 CHECK  (ja) です・ます and である styles mixed in body sentences (2 or more of each)
  R07 CHECK  long sentence: EN > 35 words, VI > 45 words, JA > 80 characters (first 10 shown)
  R08 CHECK  a table without a numbered caption line ("Bảng 1. …", "表1　…", "Table 1: …") in the two lines
             before or after it
  R09 CHECK  an abbreviation (2-6 capitals) that is never given with its full form in brackets
  R10 CHECK  a change (+12 %, -3) with no comparison point on its line (so với, vs, compared, 比, 前月 …);
             table rows are skipped (the header names the comparison). Idea: unslop (CC BY 4.0), see NOTICES
Skipped: fenced code blocks, inline code, HTML comments, YAML front matter.

Usage: python report_lint.py FILE.md [--lang auto|vi|ja|en] [--type report|status|minutes|approval] [--json]
Output: a summary line first, then one line per finding: "FAIL|CHECK R<nn> line <n>: <message>".
Exit code: 0 = no FAIL (CHECK lines may exist); 1 = at least one FAIL; 2 = usage error.
Standard library only; reads the one file, writes nothing, no network.
"""
import argparse
import json
import re
import sys

PLACEHOLDER = re.compile(r"\bTODO\b|\bTBD\b|\bXXX\b|\?\?\?|○○|〇〇|\[\.\.\.\]|\[…\]")
SUMMARY_HEAD = re.compile(r"tóm tắt|tóm lược|kết luận|tình trạng chung|nội dung đề nghị|summary|conclusion|"
                          r"key findings|overall status|what is to be approved|要旨|要約|概要|結論|まとめ|全体状況|"
                          r"稟議事項|件名", re.I)
DECISION_HEAD = re.compile(r"kết luận|quyết định|decisions?|決定事項|結論", re.I)
DISCUSSION_HEAD = re.compile(r"nội dung trao đổi|discussion|議事内容", re.I)
HEADING = re.compile(r"^(#{1,6})\s+(.*?)\s*#*\s*$")
NUMBER = re.compile(r"^(?:第\s*(\d+)|([IVXLC]+)[.)]|(\d+)[.)]?(?=\s)|(\d+(?:\.\d+)+)\.?(?=\s))")
DATE_FORMS = [
    ("dd/mm/yyyy", re.compile(r"\b\d{1,2}/\d{1,2}/\d{4}\b")),
    ("yyyy-mm-dd", re.compile(r"\b\d{4}-\d{2}-\d{2}\b")),
    ("yyyy/mm/dd", re.compile(r"\b\d{4}/\d{1,2}/\d{1,2}\b")),
    ("ngày … tháng … năm …", re.compile(r"ngày\s+\d{1,2}\s+tháng\s+\d{1,2}\s+năm\s+\d{4}", re.I)),
    ("yyyy年m月d日", re.compile(r"\d{4}\s*年\s*\d{1,2}\s*月\s*\d{1,2}\s*日")),
    ("d Month yyyy", re.compile(r"\b\d{1,2}\s+(January|February|March|April|May|June|July|August|September|"
                                r"October|November|December)\s+\d{4}\b")),
]
VI_EN_THOUSANDS = re.compile(r"(?<![\d.,])\d{1,3}(?:,\d{3})+(?:\.\d+)?(?![\d.,])")
VI_EN_DECIMAL = re.compile(r"(?<![\d.,v])\d+\.\d+\s?(?:%|triệu|tỷ|nghìn|giờ|ngày|phút|giây|kg|km|cm|mm|MB|GB|KB|TB|ms|"
                           r"đồng|USD|VND)(?![\w])")
DESU = re.compile(r"(?:です|ます|でした|ました|ません|ましょう|ください)。")
DEARU = re.compile(r"(?:である|であった|であろう|(?<!で)(?<!ま)した|(?<!ま)せん(?=。)|する|ない|いる|ある|れる|られる)。")
JA_CHAR = re.compile(r"[぀-ヿ一-鿿]")
VI_CHAR = re.compile("[ăâđêôơưạ-ỹ]", re.I)
CAPTION = re.compile(r"^\s*(?:\*\*|_)?\s*(?:Bảng|Hình|Table|Figure|表|図)\s*[0-9A-Z]+(?:[.:：　]|\s*$)", re.I)
CHANGE = re.compile(r"(?<![\w.\-/])[+\-−±]\d+(?:[.,]\d+)?\s?(%|％|pt|points?|điểm|件|個|人)?(?![\w/\-])")
COMPARE = re.compile(r"so với|vs\.?|versus|compared|than|from \S+ to|từ \S+ (?:lên|xuống)|比|前月|前週|前年|前回|"
                     r"tháng trước|tuần trước|năm trước|kỳ trước|last (?:month|week|year|quarter)|baseline", re.I)
ACRONYM = re.compile(r"(?<![A-Za-z0-9_/.-])([A-Z]{2,6})(?![A-Za-z0-9_-])")
KNOWN_ACRONYMS = {"OK", "PDF", "HTML", "CSS", "URL", "ID", "IT", "AI", "CPU", "GPU", "OS", "PC", "USB", "CSV",
                  "JSON", "XML", "API", "UI", "QA", "TODO", "TBD", "XXX", "VN", "JP", "EN", "VI", "JA", "PM", "AM",
                  "USD", "VND", "JPY", "GB", "MB", "KB", "TB", "IP", "SQL", "FAQ", "PR"}


def detect_lang(text):
    if len(JA_CHAR.findall(text)) >= 20:
        return "ja"
    letters = sum(c.isalpha() for c in text) or 1
    return "vi" if len(VI_CHAR.findall(text)) / letters >= 0.03 else "en"


def prose_lines(text):
    """[(line number, text)] with code blocks, front matter and HTML comments removed; inline code blanked."""
    out, fence, in_comment = [], None, False
    lines = text.splitlines()
    start = 0
    if lines and lines[0].strip() == "---":
        for i in range(1, len(lines)):
            if lines[i].strip() == "---":
                start = i + 1
                break
    for no, line in enumerate(lines[start:], start + 1):
        s = line.strip()
        if fence:
            if s.startswith(fence):
                fence = None
            continue
        if s.startswith(("```", "~~~")):
            fence = s[:3]
            continue
        if in_comment:
            if "-->" in line:
                in_comment = False
                line = line.split("-->", 1)[1]
            else:
                continue
        if "<!--" in line:
            before, _, after = line.partition("<!--")
            if "-->" in after:
                line = before + after.split("-->", 1)[1]
            else:
                line, in_comment = before, True
        out.append((no, re.sub(r"`[^`]*`", "", line)))
    return out


def sentences(line, lang):
    if lang == "ja":
        return [s for s in re.split(r"(?<=[。！？])", line) if s.strip()]
    return [s for s in re.split(r"(?<=[.!?])\s+", line) if s.strip()]


def roman(value):
    vals = {"I": 1, "V": 5, "X": 10, "L": 50, "C": 100}
    total = 0
    for i, ch in enumerate(value):
        v = vals[ch]
        total += -v if i + 1 < len(value) and vals[value[i + 1]] > v else v
    return total


def lint(text, lang="auto", kind="report"):
    if lang == "auto":
        lang = detect_lang(text)
    lines = prose_lines(text)
    items = []

    def add(level, rule, no, msg):
        items.append({"level": level, "rule": rule, "line": no, "message": msg})

    headings = []
    for no, line in lines:
        m = HEADING.match(line)
        if m:
            headings.append((no, len(m.group(1)), m.group(2)))
        hit = PLACEHOLDER.search(line)
        if hit:
            add("FAIL", "R01", no, "placeholder left: '%s'" % hit.group(0))

    # R02 conclusion first
    top = min([h[1] for h in headings if h[1] > 1] or [0])
    body = [h for h in headings if h[1] == top]
    if kind == "minutes":
        dec = next((h for h in body if DECISION_HEAD.search(h[2])), None)
        disc = next((h for h in body if DISCUSSION_HEAD.search(h[2])), None)
        if dec is None:
            add("CHECK", "R02", 0, "no decisions section (Kết luận và quyết định / 決定事項 / Decisions)")
        elif disc is not None and disc[0] < dec[0]:
            add("CHECK", "R02", dec[0], "decisions come after the discussion: put them first")
    elif body:
        first = body[0]
        if not SUMMARY_HEAD.search(first[2]):
            add("CHECK", "R02", first[0], "first section '%s' is not a summary: write the conclusion first"
                % first[2][:50])
    else:
        add("CHECK", "R02", 0, "no section headings: is the conclusion in the first paragraph?")

    # R03 numbering per level
    last = {}
    for no, level, title in headings:
        m = NUMBER.match(title)
        if not m:
            continue
        if m.group(1):
            kind_n, value = "dai", int(m.group(1))
        elif m.group(2):
            kind_n, value = "roman", roman(m.group(2))
        elif m.group(3):
            kind_n, value = "arabic", int(m.group(3))
        else:
            parts = m.group(4).split(".")
            kind_n, value = "dotted:" + ".".join(parts[:-1]), int(parts[-1])
        key = (level, kind_n)
        for other in [k for k in last if k[0] > level]:
            del last[other]
        prev = last.get(key)
        if prev is not None and value != prev + 1:
            add("CHECK", "R03", no, "section number %s follows %s at the same level" % (value, prev))
        elif prev is None and value > 1 and not kind_n.startswith("dotted"):
            add("CHECK", "R03", no, "first section number at this level is %s, not 1" % value)
        last[key] = value

    # R04 date formats
    found = {}
    for no, line in lines:
        for name, rx in DATE_FORMS:
            if rx.search(line):
                found.setdefault(name, []).append(no)
    if len(found) > 1:
        add("CHECK", "R04", 0, "date formats mixed: " + "; ".join("%s (line %s)" % (k, ", ".join(map(str, v[:3])))
                                                               for k, v in sorted(found.items())))

    # R05 Vietnamese number format
    if lang == "vi":
        for no, line in lines:
            if HEADING.match(line) and NUMBER.match(HEADING.match(line).group(2)):
                line = HEADING.match(line).group(2)
                line = line[NUMBER.match(line).end():]
            for rx in (VI_EN_THOUSANDS, VI_EN_DECIMAL):
                m = rx.search(line)
                if m:
                    add("CHECK", "R05", no, "'%s' is written the English way; Vietnamese uses 1.234,5" % m.group(0))
                    break

    # R06 Japanese style mix (body sentences only)
    if lang == "ja":
        desu, dearu = [], []
        for no, line in lines:
            s = line.strip()
            if not s or HEADING.match(s) or s.startswith(("|", "-", "*", ">", "・")) or re.match(r"^\d+[.)]", s):
                continue
            desu += [no] * len(DESU.findall(s))
            dearu += [no] * len(DEARU.findall(s))
        if len(desu) >= 2 and len(dearu) >= 2:
            add("CHECK", "R06", min(desu[0], dearu[0]), "です・ます (%d) and である (%d) mixed in body sentences: "
                "use one style (lines %s / %s)" % (len(desu), len(dearu), desu[0], dearu[0]))

    # R07 long sentences
    limit = {"en": 35, "vi": 45, "ja": 80}[lang]
    long_count = 0
    for no, line in lines:
        s = line.strip()
        if not s or s.startswith("|") or HEADING.match(s):
            continue
        for sent in sentences(s, lang):
            n = len(re.sub(r"\s", "", sent)) if lang == "ja" else len(sent.split())
            if n > limit:
                long_count += 1
                if long_count <= 10:
                    add("CHECK", "R07", no, "sentence of %d %s (limit %d): split it"
                        % (n, "characters" if lang == "ja" else "words", limit))

    # R08 tables without caption
    numbered = [no for no, _ in lines]
    texts = dict(lines)
    i = 0
    while i < len(numbered):
        no = numbered[i]
        if texts[no].strip().startswith("|") and i + 1 < len(numbered) and \
                re.match(r"^\s*\|?\s*:?-{3,}", texts[numbered[i + 1]]):
            j = i
            while j < len(numbered) and texts[numbered[j]].strip().startswith("|"):
                j += 1
            near = [texts[numbered[k]] for k in list(range(max(0, i - 2), i)) + list(range(j, min(len(numbered), j + 2)))]
            if not any(CAPTION.match(t) for t in near):
                add("CHECK", "R08", no, "table without a numbered caption (Bảng 1 / 表1 / Table 1)")
            i = j
            continue
        i += 1

    # R09 abbreviations never expanded
    whole = "\n".join(t for _, t in lines)
    unexplained = []
    for ab in sorted(set(ACRONYM.findall(whole)) - KNOWN_ACRONYMS):
        if not re.search(r"\(\s*%s\s*[)）,;]|（\s*%s\s*[)）]|%s\s*[（(][^)）]{4,}[)）]" % (ab, ab, ab), whole):
            unexplained.append(ab)
    if unexplained:
        add("CHECK", "R09", 0, "abbreviation(s) never given with the full form: %s" % ", ".join(unexplained[:10]))

    # R10 change without a comparison point
    for no, line in lines:
        if line.lstrip().startswith("|") or COMPARE.search(line):
            continue
        hit = CHANGE.search(line)
        if hit:
            add("CHECK", "R10", no, "change '%s' without a comparison point: say what it is compared with"
                % hit.group(0).strip())

    items.sort(key=lambda x: (x["line"], x["rule"]))
    return {"lang": lang, "type": kind, "fail": sum(i["level"] == "FAIL" for i in items),
            "check": sum(i["level"] == "CHECK" for i in items), "items": items}


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    p = argparse.ArgumentParser(description="Machine checks for a report draft.")
    p.add_argument("file")
    p.add_argument("--lang", default="auto", choices=["auto", "vi", "ja", "en"])
    p.add_argument("--type", default="report", choices=["report", "status", "minutes", "approval"])
    p.add_argument("--json", action="store_true")
    args = p.parse_args(argv)
    try:
        with open(args.file, encoding="utf-8-sig") as handle:
            text = handle.read()
    except (OSError, UnicodeDecodeError) as exc:
        print("report_lint: cannot read %s: %s" % (args.file, exc), file=sys.stderr)
        return 2
    report = lint(text, args.lang, args.type)
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=1))
    else:
        print("report_lint: %d FAIL, %d CHECK (lang %s, type %s)"
              % (report["fail"], report["check"], report["lang"], report["type"]))
        for i in report["items"]:
            where = "file" if not i["line"] else "line %d" % i["line"]
            print("%s %s %s: %s" % (i["level"], i["rule"], where, i["message"]))
    return 1 if report["fail"] else 0


if __name__ == "__main__":
    sys.exit(main())
