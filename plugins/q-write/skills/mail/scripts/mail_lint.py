#!/usr/bin/env python3
"""mail_lint.py - check a business mail or chat message before it is sent. Read only; standard library only;
nothing is sent or written.

Usage: python -I -B mail_lint.py FILE --lang vi|ja|en [--kind mail|chat] [--json]

A mail file starts with a subject line: "Subject:", "Tiêu đề:" or "件名:" / "件名：". Code blocks are skipped.
Rules (FAIL = fix before sending; CHECK = look at the line and fix it or say why it stays):
  M01 FAIL   mail without a subject line
  M02 CHECK  subject too long (EN 70, VI 80, JA 40 characters)
  M03 FAIL   a placeholder is left ([Name], [名前], <name>, {{...}}, XXX, TODO, 〇〇, ○○)
  M04 CHECK  mail without a greeting or addressee in its first lines
  M05 CHECK  mail without a closing line
  M06 CHECK  an attachment is mentioned: make sure the file is attached
  M07 CHECK  exclamation mark in a business message
  M08 CHECK  a change (+12 %, -3) without what it is compared with
  M09 CHECK  Japanese: です・ます and である mixed
  M10 CHECK  Japanese chat: ceremonial phrases (何卒, 申し上げ, させていただ) used twice or more
  M11 CHECK  chat longer than 15 lines or 600 characters: a mail or a file may fit better
  M12 CHECK  a date written d/m or m/d without a year where both readings are possible
Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage error.
"""
import argparse
import json
import re
import sys
import unicodedata

FENCE = re.compile(r"^\s{0,3}(```+|~~~+)")
SUBJECT = re.compile(r"^\s*(subject|tiêu đề|件名)\s*[:：]\s*(.*)$", re.I)
SUBJECT_MAX = {"en": 70, "vi": 80, "ja": 40}
PLACEHOLDER = re.compile(r"\[(?:name|tên[^\]]*|名前|氏名|会社名|date|ngày)\]|<(?:name|tên)>|\{\{[^}]*\}\}"
                         r"|\bXXX+\b|\bTODO\b|〇〇|○○", re.I)
GREETING = {
    "ja": re.compile(r"様|さん|各位|殿|お世話になって|お疲れ様"),
    "vi": re.compile(r"^(kính gửi|chào|thân gửi|gửi|dear|hi)\b|\b(anh|chị|em|quý)\b", re.I),
    "en": re.compile(r"^(hi|hello|dear|good (morning|afternoon|evening)|hey)\b", re.I),
}
CLOSING = {
    "ja": re.compile(r"よろしくお願い|宜しくお願い|以上(です|となります)?。?$|ご確認(の程|を)?お願い"),
    "vi": re.compile(r"trân trọng|cảm ơn|cám ơn|thân mến|thân ái|xin cảm ơn", re.I),
    "en": re.compile(r"\b(regards|thanks|thank you|best|sincerely|cheers)\b", re.I),
}
ATTACH = re.compile(r"添付|đính kèm|\battach(ed|ment|ments)?\b", re.I)
EXCLAIM = re.compile(r"[!！]")
CHANGE = re.compile(r"(?<![\w.\-/])[+\-−±]\d+(?:[.,]\d+)?\s?(%|％|pt|points?|điểm|件|個|人)?(?![\w/\-])")
COMPARE = re.compile(r"so với|vs\.?|versus|compared|than|比|前月|前週|前年|前回|từ \S+ lên|từ \S+ xuống|from \S+ to",
                     re.I)
DESU = re.compile(r"(です|ます|でした|ました|ません|ください)[。.!！?？]?\s*$")
DEARU = re.compile(r"(である|だ|であった|だった|ない|した)[。.]\s*$")
CEREMONY = re.compile(r"何卒|申し上げ|させていただ")
DATE = re.compile(r"(?<![\d/.\-])(\d{1,2})/(\d{1,2})(?![\d/])")


def read(path):
    with open(path, "rb") as handle:
        text = handle.read().decode("utf-8-sig")
    return unicodedata.normalize("NFC", text).replace("\r\n", "\n").replace("\r", "\n")


def lines_of(text):
    out, fence = [], None
    for no, line in enumerate(text.split("\n"), 1):
        m = FENCE.match(line)
        if m:
            fence = None if fence == m.group(1)[0] else (fence or m.group(1)[0])
            continue
        if fence is None:
            out.append((no, line))
    return out


def check(text, lang, kind):
    found = []

    def add(level, rule, line, message):
        found.append({"level": level, "rule": rule, "line": line, "message": message})

    lines = lines_of(text)
    filled = [(no, l) for no, l in lines if l.strip()]
    subject = next(((no, m.group(2)) for no, l in filled[:3] for m in [SUBJECT.match(l)] if m), None)
    body = [(no, l) for no, l in filled if not (subject and no == subject[0])]
    if kind == "mail":
        if subject is None:
            add("FAIL", "M01", 0, "no subject line (Subject: / Tiêu đề: / 件名:)")
        elif len(subject[1].strip()) > SUBJECT_MAX[lang]:
            add("CHECK", "M02", subject[0], "subject is %d characters (limit %d): name the topic and the ask"
                % (len(subject[1].strip()), SUBJECT_MAX[lang]))
        if not any(GREETING[lang].search(l.strip()) for _, l in body[:3]):
            add("CHECK", "M04", body[0][0] if body else 0, "no greeting or addressee in the first lines")
        if not any(CLOSING[lang].search(l.strip()) for _, l in body[-4:]):
            add("CHECK", "M05", body[-1][0] if body else 0, "no closing line")
    desu = dearu = ceremony = 0
    for no, line in filled:
        for m in PLACEHOLDER.finditer(line):
            add("FAIL", "M03", no, "placeholder left: %s" % m.group(0))
        if ATTACH.search(line):
            add("CHECK", "M06", no, "an attachment is mentioned: is the file attached?")
        if EXCLAIM.search(line):
            add("CHECK", "M07", no, "exclamation mark: state it plainly")
        for m in CHANGE.finditer(line):
            if not COMPARE.search(line):
                add("CHECK", "M08", no, "change %s: say what it is compared with" % m.group(0).strip())
                break
        for m in DATE.finditer(line):
            a, b = int(m.group(1)), int(m.group(2))
            if 1 <= a <= 12 and 1 <= b <= 12 and a != b:
                add("CHECK", "M12", no, "date %s can be read two ways: write the month in words or add the year"
                    % m.group(0))
        if lang == "ja":
            for part in re.split(r"(?<=[。！？])", line):
                if DESU.search(part):
                    desu += 1
                elif DEARU.search(part):
                    dearu += 1
            ceremony += len(CEREMONY.findall(line))
    if lang == "ja" and desu >= 2 and dearu >= 2:
        add("CHECK", "M09", 0, "です・ます (%d) and である (%d) mixed: use one" % (desu, dearu))
    if lang == "ja" and kind == "chat" and ceremony >= 2:
        add("CHECK", "M10", 0, "chat with %d ceremonial phrases (何卒, 申し上げ, させていただ): plain です・ます is enough"
            % ceremony)
    if kind == "chat":
        size = sum(len(l) for _, l in filled)
        if len(filled) > 15 or size > 600:
            add("CHECK", "M11", 0, "chat of %d lines, %d characters: a mail or a file may fit better"
                % (len(filled), size))
    return found


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("file")
    parser.add_argument("--lang", required=True, choices=("vi", "ja", "en"))
    parser.add_argument("--kind", default="mail", choices=("mail", "chat"))
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    try:
        found = check(read(args.file), args.lang, args.kind)
    except (OSError, UnicodeDecodeError) as error:
        print("mail_lint: cannot read: %s" % error, file=sys.stderr)
        return 2
    fails = sum(1 for f in found if f["level"] == "FAIL")
    if args.json:
        print(json.dumps({"fail": fails, "check": len(found) - fails, "findings": found}, ensure_ascii=False,
                         indent=1))
    else:
        print("mail_lint: %s, %d FAIL, %d CHECK" % ("FAIL" if fails else "OK", fails, len(found) - fails))
        for f in found:
            where = " line %d" % f["line"] if f["line"] else ""
            print("%s %s%s: %s" % (f["level"], f["rule"], where, f["message"]))
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
