#!/usr/bin/env python3
"""storyline_check.py - check a storyline file of the present skill (format: references/storyline-file.md).

Rules:
  S01 FAIL   no slide found (no "## <n>. <headline>" line)
  S02 FAIL   a slide has no headline text
  S03 CHECK  headline is a topic label ("Overview", "Tổng quan", "概要"; or 1-2 words without a digit),
             except on slides with Role: title / agenda / divider / appendix / qa
  S04 CHECK  headline too long: EN > 15 words, VI > 25 words, JA > 40 characters
  S05 FAIL   no speaker notes (skip with --no-notes; Role: title / divider need none)
  S06 CHECK  more than 6 top-level bullets on one slide
  S07 FAIL   placeholder left: TODO, TBD, XXX, ???, ○○, [...], lorem ipsum
  S08 CHECK  the notes take longer than the time slot (--minutes or "Minutes:"), rate EN 130 words,
             VI 150 words, JA 300 characters per minute
  S09 CHECK  method label printed on a slide (Situation:, Complication:, SCQA, Tình huống:, 状況: …)
  S10 CHECK  slides not numbered 1, 2, 3 … in order
  S11 CHECK  the same headline on two slides
  S12 CHECK  a slide with a number in its headline or bullets has no Source: line
  S13 CHECK  unknown Role: value
  S14 CHECK  a change (+12 %, -3) in a headline or bullet with no comparison point on that line
             (so với, vs, compared, 比, 前月 …). Idea: unslop (CC BY 4.0), see NOTICES

Usage: python storyline_check.py FILE.md [--lang auto|vi|en|ja] [--minutes N] [--no-notes] [--json]
Output: a summary line first, then one line per finding: "FAIL|CHECK S<nn> slide <n>: <message>".
Exit code: 0 = no FAIL (CHECK lines may exist); 1 = at least one FAIL; 2 = usage error.
Standard library only; reads the one file, writes nothing, no network.
"""
import argparse
import json
import re
import sys
import unicodedata

RATE = {"en": 130, "vi": 150, "ja": 300}
HEADLINE_MAX = {"en": 15, "vi": 25, "ja": 40}
MAX_BULLETS = 6
LABEL_OK_ROLES = {"title", "agenda", "divider", "appendix", "qa"}
NO_NOTES_ROLES = {"title", "divider"}
ROLES = LABEL_OK_ROLES | {"closing"}
TOPIC_LABELS = {
    "en": ["overview", "agenda", "background", "introduction", "summary", "conclusion", "conclusions", "results",
           "findings", "next steps", "q&a", "questions", "appendix", "market overview", "key points", "status",
           "thank you", "schedule", "issues", "risks", "outline", "contents", "discussion"],
    "vi": ["tổng quan", "giới thiệu", "bối cảnh", "nội dung", "kết quả", "kết luận", "tóm tắt", "chương trình",
           "phụ lục", "hỏi đáp", "cảm ơn", "xin cảm ơn", "các bước tiếp theo", "hiện trạng", "vấn đề", "các ý chính",
           "lịch", "lịch trình", "rủi ro", "mục lục", "thảo luận"],
    "ja": ["概要", "背景", "目次", "アジェンダ", "はじめに", "まとめ", "結果", "結論", "今後の予定", "課題", "現状",
           "質疑応答", "ご清聴ありがとうございました", "付録", "スケジュール", "リスク", "ポイント", "議題"],
}
METHOD_LABEL = re.compile(r"^\s*(situation|complication|question|answer|scqa|governing thought|key line|"
                          r"tình huống|vấn đề phát sinh|câu hỏi|trả lời|状況|複雑化|疑問|答え)\s*[:：]", re.I)
SCQA_WORD = re.compile(r"\bSCQA\b")
PLACEHOLDER = re.compile(r"\bTODO\b|\bTBD\b|\bXXX\b|\?\?\?|○○|\[\.\.\.\]|\[…\]|lorem ipsum", re.I)
SLIDE = re.compile(r"^##\s+(?:(\d+)[.)]\s*)?(.*?)\s*$")
KEY = re.compile(r"^(Lang|Minutes|Audience|Message|Role|Visual|Source|Notes)\s*:\s*(.*)$", re.I)
DIGIT = re.compile(r"\d")
CHANGE = re.compile(r"(?<![\w.\-/])[+\-−±]\d+(?:[.,]\d+)?\s?(%|％|pt|points?|điểm|件|個|人)?(?![\w/\-])")
COMPARE = re.compile(r"so với|vs\.?|versus|compared|than|from \S+ to|từ \S+ (?:lên|xuống)|比|前月|前週|前年|前回|"
                     r"tháng trước|tuần trước|năm trước|kỳ trước|last (?:month|week|year|quarter)|baseline", re.I)
JA_CHAR = re.compile(r"[぀-ヿ一-鿿]")
VI_CHAR = re.compile("[ăâđêôơưạ-ỹ]", re.I)
JA_SKIP = re.compile(r"[\s、。，．・「」『』（）()\[\]【】:：!！?？]")


def detect_lang(text):
    if len(JA_CHAR.findall(text)) >= 10:
        return "ja"
    letters = sum(c.isalpha() for c in text) or 1
    return "vi" if len(VI_CHAR.findall(text)) / letters >= 0.03 else "en"


def size(text, lang):
    """Words (EN, VI syllables) or characters without spaces and punctuation (JA)."""
    if lang == "ja":
        return len(JA_SKIP.sub("", text))
    return len(text.split())


def norm(text):
    text = unicodedata.normalize("NFC", text).strip().lower()
    return re.sub(r"[\s.:：。!！?？]+$", "", text)


def parse(text):
    header, slides, cur, field = {}, [], None, None
    for no, raw in enumerate(text.splitlines(), 1):
        line = raw.rstrip()
        m = SLIDE.match(line)
        if m and not line.startswith("###"):
            cur = {"line": no, "num": int(m.group(1)) if m.group(1) else None, "headline": m.group(2),
                   "bullets": 0, "body": [], "notes": [], "role": "", "source": False}
            slides.append(cur)
            field = None
            continue
        k = KEY.match(line)
        if k:
            key, value = k.group(1).lower(), k.group(2).strip()
            if cur is None:
                header[key] = value
                continue
            field = None
            if key == "notes":
                field = "notes"
                if value:
                    cur["notes"].append(value)
            elif key == "role":
                cur["role"] = value.lower()
            elif key == "source":
                cur["source"] = bool(value)
            continue
        if cur is None:
            continue
        if field == "notes":
            if line.strip():
                cur["notes"].append(line.strip())
            continue
        if re.match(r"^[-*]\s+", line):
            cur["bullets"] += 1
            cur["body"].append(line[2:].strip())
        elif re.match(r"^\s+[-*]\s+", line):
            cur["body"].append(line.strip()[2:].strip())
        elif line.strip():
            cur["body"].append(line.strip())
    return header, slides


def check(text, lang="auto", minutes=None, need_notes=True):
    header, slides = parse(text)
    if lang == "auto":
        lang = header.get("lang", "").lower() if header.get("lang", "").lower() in RATE else detect_lang(text)
    if minutes is None and re.match(r"^\d+(\.\d+)?$", header.get("minutes", "")):
        minutes = float(header["minutes"])
    items = []

    def add(level, rule, slide, msg):
        items.append({"level": level, "rule": rule, "slide": slide, "message": msg})

    if not slides:
        add("FAIL", "S01", 0, "no slide found: each slide starts with '## <n>. <headline>'")
    labels = set(TOPIC_LABELS["en"]) | set(TOPIC_LABELS[lang])
    seen = {}
    spoken = 0
    for idx, s in enumerate(slides, 1):
        n = s["num"] if s["num"] is not None else idx
        head = s["headline"]
        role = s["role"]
        if role and role not in ROLES:
            add("CHECK", "S13", n, "unknown Role '%s' (use %s)" % (role, ", ".join(sorted(ROLES))))
        if s["num"] != idx:
            add("CHECK", "S10", n, "slide number %s at position %d: number slides 1, 2, 3 … in order"
                % (s["num"] if s["num"] is not None else "missing", idx))
        if not head:
            add("FAIL", "S02", n, "no headline")
        else:
            key = norm(head)
            short = size(head, lang) <= (6 if lang == "ja" else 2) and not DIGIT.search(head)
            if role not in LABEL_OK_ROLES and (key in labels or short):
                add("CHECK", "S03", n, "headline '%s' is a topic label: state the slide's conclusion" % head)
            limit = HEADLINE_MAX[lang]
            if size(head, lang) > limit:
                add("CHECK", "S04", n, "headline has %d %s (limit %d): two claims or context that belongs in the notes"
                    % (size(head, lang), "characters" if lang == "ja" else "words", limit))
            if key in seen:
                add("CHECK", "S11", n, "same headline as slide %s" % seen[key])
            seen.setdefault(key, n)
        if need_notes and role not in NO_NOTES_ROLES and not s["notes"]:
            add("FAIL", "S05", n, "no speaker notes (Notes:)")
        if s["bullets"] > MAX_BULLETS:
            add("CHECK", "S06", n, "%d bullets (at most %d): move detail to the notes or split the slide"
                % (s["bullets"], MAX_BULLETS))
        for part in [head] + s["body"] + s["notes"]:
            if PLACEHOLDER.search(part):
                add("FAIL", "S07", n, "placeholder left: '%s'" % PLACEHOLDER.search(part).group(0))
                break
        for part in [head] + s["body"]:
            if METHOD_LABEL.match(part) or SCQA_WORD.search(part):
                add("CHECK", "S09", n, "method label on the slide: '%s'" % part[:40])
                break
        if not s["source"] and any(DIGIT.search(p) for p in [head] + s["body"]) and role not in LABEL_OK_ROLES:
            add("CHECK", "S12", n, "the slide has a number but no Source: line")
        for part in [head] + s["body"]:
            hit = CHANGE.search(part)
            if hit and not COMPARE.search(part):
                add("CHECK", "S14", n, "change '%s' without a comparison point: say what it is compared with"
                    % hit.group(0).strip())
                break
        spoken += sum(size(p, lang) for p in s["notes"])
    est = spoken / float(RATE[lang])
    if minutes and est > minutes:
        add("CHECK", "S08", 0, "notes take about %.1f min at %d %s/min; the slot is %g min"
            % (est, RATE[lang], "characters" if lang == "ja" else "words", minutes))
    return {"lang": lang, "slides": len(slides), "minutes_estimate": round(est, 1), "minutes": minutes,
            "fail": sum(i["level"] == "FAIL" for i in items), "check": sum(i["level"] == "CHECK" for i in items),
            "items": items}


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    p = argparse.ArgumentParser(description="Check a storyline file of the present skill.")
    p.add_argument("file")
    p.add_argument("--lang", default="auto", choices=["auto", "vi", "en", "ja"])
    p.add_argument("--minutes", type=float)
    p.add_argument("--no-notes", action="store_true", help="speaker notes are not required")
    p.add_argument("--json", action="store_true")
    args = p.parse_args(argv)
    try:
        with open(args.file, encoding="utf-8-sig") as handle:
            text = handle.read()
    except (OSError, UnicodeDecodeError) as exc:
        print("storyline_check: cannot read %s: %s" % (args.file, exc), file=sys.stderr)
        return 2
    report = check(text, args.lang, args.minutes, not args.no_notes)
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=1))
    else:
        print("storyline_check: %d slide(s), %d FAIL, %d CHECK, notes about %.1f min (lang %s)%s"
              % (report["slides"], report["fail"], report["check"], report["minutes_estimate"], report["lang"],
                 "" if not report["minutes"] else ", slot %g min" % report["minutes"]))
        for i in report["items"]:
            where = "file" if not i["slide"] else "slide %s" % i["slide"]
            print("%s %s %s: %s" % (i["level"], i["rule"], where, i["message"]))
    return 1 if report["fail"] else 0


if __name__ == "__main__":
    sys.exit(main())
