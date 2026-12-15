#!/usr/bin/env python3
"""brief_check.py - check the shape of a decision brief (a Markdown file).

Usage: python -I -B brief_check.py FILE [--json] [--strict] [--max-words N]

Checks (rules BC01-BC13, see references/brief-format.md): the conclusion comes first, the evidence, risks,
next-step and sources sections exist, every [S#] citation has a source row, evidence points carry a citation,
the body is short, no text looks like a secret. The first output line is the summary (OK or FAIL), then at most
39 more lines of findings; --json prints every finding.
Exit code: 0 = no error (with --strict: no warning either), 1 = an error, 2 = the file cannot be read.
Reads one file; writes nothing; no network; starts no other program.
"""
import argparse
import json
import re
import sys

VERSION = "1.0.0"
MAX_BYTES = 1024 * 1024
SCREEN_LINES = 40

KINDS = {
    "conclusion": r"conclusion|bottom line|answer|recommendation|kết luận|khuyến nghị|trả lời|結論|提案|回答",
    "evidence": r"evidence|findings|bằng chứng|căn cứ|phát hiện|根拠|調査結果",
    "risks": r"risks?|caveats?|rủi ro|lưu ý|リスク|懸念",
    "unverified": r"not verified|unverified|open points?|gaps|chưa xác minh|điểm mở|未確認|未検証",
    "next": r"next steps?|action|bước tiếp theo|việc tiếp theo|次のステップ|次の一手",
    "sources": r"sources?|references?|nguồn|tài liệu tham khảo|出典|参考",
}
KIND_RX = {k: re.compile(v, re.IGNORECASE) for k, v in KINDS.items()}
HEADING_RX = re.compile(r"^(#{1,6})\s+(.*?)\s*#*\s*$")
CITE_RX = re.compile(r"\[(S\d+(?:\s*[,;]\s*S\d+)*)\]")
DEF_RX = re.compile(r"^[\s|>*\-]*\[?(S\d+)\]?(?=\s*[|:.\-–)]|\s|$)")
BULLET_RX = re.compile(r"^\s*(?:[-*+]|\d+[.)])\s+\S")
LABEL_RX = re.compile(r"assumption|inference|giả định|suy luận|仮定|推測", re.IGNORECASE)
DATE_RX = re.compile(r"\b\d{4}[-/.]\d{1,2}(?:[-/.]\d{1,2})?\b|\b\d{1,2}[-/.]\d{1,2}[-/.]\d{4}\b|\b(?:19|20)\d{2}\b|"
                     r"undated|n\.d\.|không rõ ngày|日付なし", re.IGNORECASE)
CJK_RX = re.compile(r"[぀-ヿ㐀-鿿]")
SECRET_RXS = (
    ("private key header", re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----")),
    ("cloud key id", re.compile(r"\bAKIA[0-9A-Z]{16}\b")),
    ("token prefix", re.compile(r"\b(?:ghp|gho|ghs|xox[bap])[_-][A-Za-z0-9-]{20,}")),
    ("api key prefix", re.compile(r"\bsk-[A-Za-z0-9_-]{20,}")),
    ("assigned password", re.compile(r"(?i)\b(?:password|passwd|secret|api[_-]?key|token)\s*[:=]\s*[\"']?"
                                     r"(?!\[MASKED\]|<|\*|x{3,}|your|example|changeme)[^\s\"']{8,}")),
)


def classify(title):
    for kind, rx in KIND_RX.items():
        if rx.search(title):
            return kind
    return None


def parse(text):
    """Sections: list of {title, kind, start, end, lines}; lines are (number, text)."""
    sections, current = [], None
    for number, line in enumerate(text.split("\n"), 1):
        m = HEADING_RX.match(line)
        if m and len(m.group(1)) == 2:
            current = {"title": m.group(2), "kind": classify(m.group(2)), "start": number, "lines": []}
            sections.append(current)
        elif m and len(m.group(1)) == 1:
            current = None
        elif current is not None:
            current["lines"].append((number, line))
    return sections


def count_words(text):
    return len(re.sub(r"[぀-ヿ㐀-鿿]", " ", text).split()) + len(CJK_RX.findall(text)) // 2


def check(text, max_words):
    items = []

    def add(code, level, line, message):
        items.append({"code": code, "level": level, "line": line, "message": message})

    sections = parse(text)
    kinds = {}
    for s in sections:
        kinds.setdefault(s["kind"], s)
    sources, cited = {}, {}
    if not sections:
        add("BC01", "ERROR", 1, "no '##' sections; write the brief with the sections of references/brief-format.md")
    else:
        if sections[0]["kind"] != "conclusion":
            add("BC02", "ERROR", sections[0]["start"], "the first section is '%s'; the conclusion must come first" %
                sections[0]["title"][:40])
        for code, kind, name in (("BC03", "evidence", "evidence"), ("BC04", "risks", "risks"),
                                 ("BC05", "next", "next step"), ("BC06", "sources", "sources")):
            if kind not in kinds:
                add(code, "ERROR", 1, "no %s section" % name)
        if "unverified" not in kinds:
            add("BC10", "WARN", 1, "no 'not verified' section; say what was not checked, or that nothing was left out")
    src = kinds.get("sources")
    if src:
        for number, line in src["lines"]:
            m = DEF_RX.match(line)
            if m:
                sources[m.group(1)] = number
                if not DATE_RX.search(line):
                    add("BC13", "WARN", number, "source %s has no date; write the date or 'undated'" % m.group(1))
    for s in sections:
        if s is src:
            continue
        for number, line in s["lines"]:
            for m in CITE_RX.finditer(line):
                for sid in re.split(r"\s*[,;]\s*", m.group(1)):
                    cited.setdefault(sid, number)
    for sid, number in sorted(cited.items(), key=lambda kv: kv[1]):
        if sid not in sources:
            add("BC07", "ERROR", number, "citation [%s] has no row in the sources section" % sid)
    for sid, number in sorted(sources.items(), key=lambda kv: kv[1]):
        if sid not in cited:
            add("BC08", "WARN", number, "source %s is never cited" % sid)
    ev = kinds.get("evidence")
    if ev:
        for number, line in ev["lines"]:
            if BULLET_RX.match(line) and not CITE_RX.search(line) and not LABEL_RX.search(line):
                add("BC09", "WARN", number, "evidence point has no [S#] citation and no Assumption label")
    body = "\n".join(line for s in sections if s is not src for _n, line in s["lines"])
    words = count_words(body)
    if words > max_words:
        add("BC11", "WARN", 1, "body has %d words; the limit is %d" % (words, max_words))
    for number, line in enumerate(text.split("\n"), 1):
        for label, rx in SECRET_RXS:
            if rx.search(line):
                add("BC12", "ERROR", number, "looks like a secret (%s); the value is not shown; remove it and rotate it" % label)
                break
    order = {"ERROR": 0, "WARN": 1}
    items.sort(key=lambda i: (order[i["level"]], i["line"], i["code"]))
    return items, {"words": words, "sources": len(sources), "citations": len(cited), "sections": len(sections)}


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("file")
    parser.add_argument("--json", action="store_true", help="print every finding as JSON")
    parser.add_argument("--strict", action="store_true", help="a warning also gives exit code 1")
    parser.add_argument("--max-words", type=int, default=450)
    args = parser.parse_args(argv)
    try:
        with open(args.file, "rb") as handle:
            raw = handle.read(MAX_BYTES + 1)
        if len(raw) > MAX_BYTES:
            raise ValueError("file is larger than 1 MiB")
        text = raw.decode("utf-8-sig").replace("\r\n", "\n")
    except (OSError, ValueError) as exc:
        print("brief_check: cannot read %s: %s" % (args.file, exc), file=sys.stderr)
        return 2
    items, stats = check(text, args.max_words)
    errors = [i for i in items if i["level"] == "ERROR"]
    warns = [i for i in items if i["level"] == "WARN"]
    bad = errors or (args.strict and warns)
    summary = "brief_check: %s (%d error(s), %d warning(s); %d words, %d source(s), %d citation(s))" % (
        "FAIL" if bad else "OK", len(errors), len(warns), stats["words"], stats["sources"], stats["citations"])
    out = sys.stdout
    if hasattr(out, "reconfigure"):
        out.reconfigure(encoding="utf-8", newline="\n")
    if args.json:
        out.write(json.dumps({"tool": "brief_check", "version": VERSION, "result": "FAIL" if bad else "OK",
                              "summary": summary, "stats": stats, "findings": items}, ensure_ascii=False, indent=1) + "\n")
    else:
        lines = ["%s %s line %d: %s" % (i["level"], i["code"], i["line"], i["message"]) for i in items]
        room = SCREEN_LINES - 1
        if len(lines) > room:
            lines = lines[:room - 1] + ["... %d more finding(s); use --json" % (len(lines) - room + 1)]
        out.write("\n".join([summary] + lines) + "\n")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
