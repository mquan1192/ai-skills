#!/usr/bin/env python3
"""storyboard_check.py - read-only check of a video storyboard written in Markdown.

Usage: python storyboard_check.py FILE.md [--lang vi|en|ja] [--target SECONDS] [--json] [--out FILE] [--limit N]
  FILE.md     the storyboard (format: references/storyboard-format.md)
  --lang      language of the narration; default: the "Language:" line of the file, else en
  --target    target length in seconds; default: the "Target:" line of the file
  --json      the same result as JSON;  --out FILE  full report to a file;  --limit N  findings on screen (default 30)
The first line is the result; then one line per finding: FAIL|CHECK S<nn> line <n>: <message>.
FAIL = the storyboard is wrong or incomplete. CHECK = look at it (an estimate or a judgement call).
Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = unreadable input. Standard library only; nothing is written
except --out.
"""
import argparse
import json
import re
import sys

FIELDS = {
    "target": ("target length", "target", "thời lượng mục tiêu", "目標尺"),
    "language": ("language", "lang", "ngôn ngữ", "言語"),
    "duration": ("duration", "length", "thời lượng", "尺", "長さ"),
    "narration": ("narration", "voice-over", "voiceover", "lời dẫn", "lời thoại", "ナレーション"),
    "onscreen": ("on-screen text", "on-screen", "on screen", "chữ trên màn hình", "テロップ", "画面テキスト"),
    "visual": ("visual", "hình ảnh", "映像"),
}
ALIAS = {alias: key for key, names in FIELDS.items() for alias in names}
SCENE_RX = re.compile(r"^#{1,6}\s*(?:scene|cảnh|canh|シーン)\s*(\d+)\b", re.IGNORECASE)
NO_NARRATION = ("no narration", "none", "không lời", "không có lời dẫn", "なし", "無し", "-", "n/a")
# estimated speaking speed: English words / minute, Vietnamese syllables / minute, Japanese characters / minute
SPEED = {"en": 150, "vi": 160, "ja": 300}
TOLERANCE_FAIL = 0.10
TOLERANCE_CHECK = 0.05


def parse_time(text):
    """Seconds from '8', '8s', '8.5 s', '0:08', '1:05', '8 giây', '8秒'; None when not a time."""
    t = text.strip().lower()
    m = re.match(r"^(\d+):(\d{1,2})(?::(\d{1,2}))?(?:\.\d+)?$", t)
    if m:
        a, b, c = int(m.group(1)), int(m.group(2)), m.group(3)
        return a * 3600 + b * 60 + int(c) if c is not None else a * 60 + b
    m = re.match(r"^(\d+(?:\.\d+)?)\s*(?:s|sec|secs|seconds?|giây|秒)?$", t)
    return float(m.group(1)) if m else None


def split_field(line):
    """(field, value) when the line is 'Key: value' with a known key, else (None, None)."""
    text = re.sub(r"^[\s>*\-]+", "", line)
    m = re.match(r"^\**([^:：*]{1,40}?)\**\s*[:：]\**\s*(.*)$", text)
    if not m:
        return None, None
    key = m.group(1).strip().lower()
    return (ALIAS[key], m.group(2).strip()) if key in ALIAS else (None, None)


def parse(text):
    head = {"target": None, "language": None, "target_line": 0}
    scenes, cur, last = [], None, None
    for n, raw in enumerate(text.splitlines(), 1):
        m = SCENE_RX.match(raw.strip())
        if m:
            cur = {"no": int(m.group(1)), "line": n, "duration": None, "duration_text": None, "narration": None,
                   "narration_line": 0, "onscreen": None}
            scenes.append(cur)
            last = None
            continue
        field, value = split_field(raw)
        if field is None:
            if raw.strip() and last in ("narration", "onscreen") and cur is not None and not raw.lstrip().startswith("#"):
                cur[last] = (cur[last] + " " + raw.strip()).strip()
            elif not raw.strip():
                last = None
            continue
        if cur is None:
            if field == "target":
                head["target"], head["target_line"] = parse_time(value), n
            elif field == "language":
                head["language"] = value.lower()[:2]
            continue
        last = field if field in ("narration", "onscreen") else None
        if field == "duration":
            cur["duration"], cur["duration_text"] = parse_time(value), value
        elif field == "narration":
            cur["narration"], cur["narration_line"] = value, n
        elif field == "onscreen":
            cur["onscreen"] = value
    return head, scenes


def narration_seconds(text, lang):
    """Estimated speaking time in seconds (an estimate, not a measurement)."""
    if lang == "ja":
        units = len(re.sub(r"\s", "", text))
    elif lang == "vi":
        units = len(text.split())
    else:
        units = len(re.findall(r"[^\W_]+(?:['’-][^\W_]+)*", text))
    return units * 60.0 / SPEED[lang]


def check(head, scenes, lang, target):
    out = []

    def add(level, code, line, msg):
        out.append((level, code, line, msg))

    if not scenes:
        add("FAIL", "S04", 1, "no scene found; start each scene with a heading such as '## Scene 1'")
        return out
    for i, sc in enumerate(scenes, 1):
        if sc["no"] != i:
            add("FAIL", "S01", sc["line"], "scene number is %d, expected %d; number the scenes 1, 2, 3 ... without gaps" % (sc["no"], i))
        if sc["duration"] is None:
            what = "unreadable duration %r" % sc["duration_text"] if sc["duration_text"] else "no Duration line"
            add("FAIL", "S02", sc["line"], "scene %d: %s; write 'Duration: 8s' or '0:08'" % (sc["no"], what))
        elif sc["duration"] <= 0:
            add("FAIL", "S02", sc["line"], "scene %d: duration must be more than 0" % sc["no"])
        if sc["narration"] is None or not sc["narration"].strip():
            add("FAIL", "S03", sc["line"], "scene %d: no Narration line; write the text or 'Narration: no narration'" % sc["no"])
        elif sc["duration"] and sc["narration"].strip().lower().rstrip(".") not in NO_NARRATION:
            need = narration_seconds(sc["narration"], lang)
            if need > sc["duration"] * 1.10:
                add("CHECK", "S06", sc["narration_line"],
                    "scene %d: the narration needs about %.1f s at %d %s/min (estimate), the scene lasts %.1f s" % (
                        sc["no"], need, SPEED[lang], {"en": "words", "vi": "syllables", "ja": "characters"}[lang], sc["duration"]))
    total = sum(sc["duration"] for sc in scenes if sc["duration"])
    if target:
        gap = abs(total - target) / target
        if gap > TOLERANCE_FAIL:
            add("FAIL", "S05", head["target_line"] or 1, "total %.1f s differs from the target %.1f s by %.0f %%; change a scene or the target" % (total, target, gap * 100))
        elif gap > TOLERANCE_CHECK:
            add("CHECK", "S05", head["target_line"] or 1, "total %.1f s is %.0f %% away from the target %.1f s" % (total, gap * 100, target))
    return out


def emit(summary, findings, args):
    findings = sorted(findings, key=lambda f: (f[0] != "FAIL", f[2]))
    fails = sum(1 for f in findings if f[0] == "FAIL")
    head = "storyboard_check: %s (%d FAIL, %d CHECK; %s)" % ("FAIL" if fails else "OK", fails, len(findings) - fails, summary)
    lines = ["%s %s line %d: %s" % f for f in findings]
    if args.out:
        try:
            with open(args.out, "w", encoding="utf-8", newline="\n") as handle:
                handle.write("\n".join([head] + lines) + "\n")
        except OSError as exc:
            print("storyboard_check: cannot write --out (%s); give a file in a folder that exists" % (exc.strerror or exc))
            return 2
    shown = lines[:args.limit]
    if args.json:
        print(json.dumps({"result": "FAIL" if fails else "OK", "summary": summary, "findings": [
            {"level": a, "code": b, "line": c, "message": d} for a, b, c, d in findings[:args.limit]],
            "total": len(findings), "truncated": len(shown) < len(lines)}, ensure_ascii=False))
    else:
        print("\n".join([head] + shown))
        if len(shown) < len(lines):
            print("... %d more; full list: python storyboard_check.py %s --out report.txt" % (len(lines) - len(shown), args.file))
    return 1 if fails else 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("file")
    ap.add_argument("--lang", choices=sorted(SPEED))
    ap.add_argument("--target", type=float)
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--out")
    ap.add_argument("--limit", type=int, default=30)
    args = ap.parse_args(argv)
    try:
        with open(args.file, "r", encoding="utf-8-sig") as handle:
            text = handle.read()
    except (OSError, UnicodeDecodeError) as exc:
        print("storyboard_check: cannot read %s (%s); give an existing UTF-8 text file" % (args.file, exc.__class__.__name__))
        return 2
    head, scenes = parse(text)
    lang = args.lang or (head["language"] if head["language"] in SPEED else "en")
    target = args.target if args.target else head["target"]
    total = sum(sc["duration"] for sc in scenes if sc["duration"])
    summary = "%d scene(s), %.1f s total%s, language %s" % (len(scenes), total, ", target %.1f s" % target if target else "", lang)
    return emit(summary, check(head, scenes, lang, target), args)


if __name__ == "__main__":
    sys.exit(main())
