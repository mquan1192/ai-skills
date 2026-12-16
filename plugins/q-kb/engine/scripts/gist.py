"""One-sentence gist per search result (3.1.0), computed at search time: nothing is stored, the index schema is unchanged.

The sentence is quoted from the page, never written by the engine: the one that holds most words of the question, else
the first sentence of the section. Headings, code blocks, table rulers and page-history lines ("Last update: …",
"Source: …", "<commit> (<date>) …") are skipped; in a section that holds only
such lines the same choice is made among them."""
from __future__ import annotations

import re

from core import QError, fold

WIDTH = 160
FENCE = re.compile(r"^\s*(```|~~~)")
RULER = re.compile(r"^[\s|:=+*_-]+$")
PREFIX = re.compile(r"^\s*(?:>\s*)*(?:[-*+]\s+|\d+[.)]\s+)?(?:\[[ xX]\]\s+)?")
DATE = r"\d{4}[-/]\d{1,2}[-/]\d{1,2}|\d{1,2}/\d{1,2}/\d{4}"
# After the keyword only a few fixed words, a date, a commit or a bracket may stand before the colon: "Last updated on 2026-12-10:" is
# page history, "Before you run the command:" is prose.
HISTORY = re.compile(
    r"^(?:(?:last\s+)?updated?|last\s+(?:change|modified)|history|change\s*log|revision|before|sources?|code\s+refs?|aliases"
    r"|cập\s+nhật(?:\s+lần\s+cuối)?|lịch\s+sử|nguồn|更新(?:日|履歴)?|改訂(?:履歴)?|出典)\b"
    r"(?:\s+(?:on|at|by|date|log|list|files?|docs?|documents?|chính|gốc|tài\s+liệu|ngày|lúc))*"
    r"(?:\s+(?:(?:" + DATE + r")(?:\s+\d{1,2}:\d{2})?|[0-9a-f]{7,40}))?(?:\s*…)?(?:\s*\([^()]{0,40}\))?\s*[:：]"
    r"|^(?:v?\d+(?:\.\d+)+|[0-9a-f]{7,40})\s*\((?:" + DATE + r")"
    r"|^\[?(?:" + DATE + r")\]?(?:\s|$|[:：,·—-])", re.I)
SENTENCE = re.compile(r"(?<=[.!?])\s+(?=\S)|(?<=[。！？])")


def _plain(line):
    """Text of one Markdown line: list / quote prefix, link targets and emphasis removed, table cells joined."""
    line = PREFIX.sub("", line)
    if line.lstrip().startswith("|"):
        line = " · ".join(cell.strip() for cell in line.strip().strip("|").split("|") if cell.strip())
    line = re.sub(r"<!--.*?-->", " ", line)
    line = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", line)
    line = re.sub(r"\*\*|__|`", "", line)
    return " ".join(re.sub(r"[\x00-\x1f\x7f\x85  ]", " ", line).split())


def _lines(content):
    """(normal sentences, history sentences) of a section, in page order."""
    normal, history, fence, header = [], [], False, None
    lines = content.lstrip("\ufeff").splitlines()
    end = 0                               # frontmatter: "---", a "key:" line, ..., a closing "---"; else it is a ruler
    if len(lines) > 2 and lines[0].strip() == "---" and re.match(r"[\w-]+\s*:", lines[1]):
        end = next((n + 1 for n, raw in enumerate(lines[1:], 1) if raw.strip() == "---"), 0)
    for raw in lines[end:]:
        if FENCE.match(raw):
            fence = not fence
            continue
        if "|" in raw and RULER.match(raw) and header and not fence:
            normal.remove(header)         # the row above a table ruler holds column names only
        header = None
        if fence or not raw.strip() or re.match(r"^\s{0,3}#{1,6}\s", raw) or RULER.match(raw):
            continue
        text = _plain(raw)
        for part in (s.strip() for s in SENTENCE.split(text)):
            if part:
                (history if HISTORY.match(part) else normal).append(part)
        if raw.lstrip().startswith("|") and normal and normal[-1] == text:
            header = text
    return normal, history


def sentence(content, groups=(), width=WIDTH):
    """The gist of a section text, or None when it has no prose. groups: [[folded alternative, ...], ...]."""
    normal, history = _lines(content)
    sentences = normal or history
    if not sentences:
        return None

    def hits(text):
        folded = fold(text)
        return sum(any(a and a in folded for a in group) for group in groups)
    best = max(sentences, key=hits)           # max keeps the first of equals: page order decides
    return best if len(best) <= width else best[:width-1].rstrip() + "…"


def annotate(store, query, result):
    """Add `gist` to every entry of result["results"]; None when the source is not current or has no prose."""
    items = result.get("results") or []
    if not items:
        return result
    import retrieval
    groups = [g["alternatives"] for g in retrieval.analyse(store, query)["groups"]]
    for item in items:
        item["gist"] = None
        if item.get("source_status") != "CURRENT":
            continue
        if item.get("section_id"):
            rows = store.rows("SELECT content FROM sections WHERE id=?", (item["id"],))
            item["gist"] = sentence(rows[0]["content"], groups) if rows else None
        elif item.get("start"):               # symbol or ID node: its definition line
            try:
                lines = store.scope.read(item["path"])[0].splitlines()
            except (QError, OSError):
                continue
            if item["start"] <= len(lines):
                text = _plain(lines[item["start"]-1].lstrip("# "))
                item["gist"] = (text if len(text) <= WIDTH else text[:WIDTH-1].rstrip() + "…") or None
    return result
