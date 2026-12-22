#!/usr/bin/env python3
"""svg_chart.py - one static SVG chart for a printed report, from a CSV file. Standard library only.

Usage:
  python svg_chart.py --data FILE.csv --type bar|line|stacked --x COLUMN --y COLUMN[,COLUMN...]
                      --title "the message of the chart" --out FILE.svg
                      [--unit TEXT] [--source TEXT] [--lang vi|en|ja] [--tokens report-tokens.json]
                      [--width-mm 160] [--height-mm 90] [--decimal-comma] [--allow-gaps] [--force]

Rules:
- Every plotted value is a cell of the CSV. Nothing is filled, rounded into new values or smoothed. An empty or
  non-numeric cell stops the script with its line number; --allow-gaps leaves empty cells as gaps and the source
  note says so. Numbers use "." as decimal mark (1234.5); --decimal-comma reads "1234,5" instead. Thousands
  separators (",", "_", spaces) are not guessed: remove them or the script stops. Labels and <desc> show each
  value as written in its cell; the float is used only to place it. A column name used twice in the header
  stops the script.
- The value axis of bar and stacked charts starts at 0 and always reaches the largest value (or stacked total).
  Labels sit on the chart (value above each bar of a one-series bar chart, series name at the end of each line);
  a legend is drawn only for bar and stacked charts with more than one series.
- Colours, fonts and sizes come from the report tokens; line series also differ by dash pattern so the chart
  reads in black and white. At most 6 series.
- Every chart has a <title>, a <desc> with the plotted numbers, and a source note
  (default: "Source: <file> · columns: ..."; --source replaces the text, it is never dropped).
- CSV encoding: UTF-8 (with or without BOM) or Shift-JIS (cp932). Blank lines are skipped.
- Never overwrites an existing file unless --force is given.

Exit code: 0 = written, 1 = input error (file, column, value), 2 = usage error.
"""
import argparse
import csv
import json
import math
import os
import re
import sys
from xml.sax.saxutils import escape

HERE = os.path.dirname(os.path.abspath(__file__))
DEFAULT_TOKENS = os.path.join(os.path.dirname(HERE), "tokens", "report-tokens.json")
WORDS = {
    "vi": {"source": "Nguồn", "columns": "cột", "gaps": "ô trống không vẽ", "unit": "Đơn vị"},
    "en": {"source": "Source", "columns": "columns", "gaps": "empty cells not drawn", "unit": "Unit"},
    "ja": {"source": "出典", "columns": "列", "gaps": "空欄は描画なし", "unit": "単位"},
}
DASHES = ["", "6 3", "2 3", "8 3 2 3", "1 2", "10 4"]
PLAIN_NUMBER = re.compile(r"[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?")
PT_TO_MM = 25.4 / 72


class InputError(Exception):
    pass


def read_csv(path):
    """-> (header, [(line number, row)]); blank lines skipped."""
    if not os.path.isfile(path):
        raise InputError("file not found: %s" % path)
    for encoding in ("utf-8-sig", "cp932"):
        try:
            with open(path, encoding=encoding, newline="") as handle:
                reader = csv.reader(handle)
                rows = [(reader.line_num, row) for row in reader]
            break
        except UnicodeDecodeError:
            continue
    else:
        raise InputError("%s is neither UTF-8 nor Shift-JIS: save it as CSV UTF-8" % path)
    rows = [(n, r) for n, r in rows if any(cell.strip() for cell in r)]
    if len(rows) < 2:
        raise InputError("%s has no data rows" % path)
    return [h.strip() for h in rows[0][1]], rows[1:]


def number(text, decimal_comma):
    raw = text.strip().replace("−", "-")
    if decimal_comma:
        if "." in raw:
            raise ValueError(raw)
        raw = raw.replace(",", ".")
    elif "," in raw:
        raise ValueError(raw)
    if not PLAIN_NUMBER.fullmatch(raw):
        raise ValueError(raw)
    value = float(raw)
    if math.isnan(value) or math.isinf(value):
        raise ValueError(raw)
    return value


def load(args):
    header, rows = read_csv(args.data)
    ys = [c.strip() for c in args.y.split(",") if c.strip()]
    for col in [args.x] + ys:
        if col not in header:
            raise InputError("column %r not in %s (columns: %s)" % (col, args.data, ", ".join(header)))
        if header.count(col) > 1:
            raise InputError("column %r appears %d times in the header of %s: rename one" % (
                col, header.count(col), args.data))
    if len(set(ys)) != len(ys):
        raise InputError("a column is named twice in --y")
    if len(ys) > 6:
        raise InputError("at most 6 series; split the chart or group the rest as 'other' in the data")
    xi = header.index(args.x)
    labels, series, gaps = [], {c: [] for c in ys}, 0
    args.texts = {c: [] for c in ys}
    for line, row in rows:
        row = row + [""] * (len(header) - len(row))
        labels.append(row[xi].strip())
        for col in ys:
            cell = row[header.index(col)]
            if not cell.strip():
                if not args.allow_gaps:
                    raise InputError("line %d, column %r: empty cell (fill it in the file, or use --allow-gaps)" % (line, col))
                series[col].append(None)
                args.texts[col].append("-")
                gaps += 1
                continue
            try:
                series[col].append(number(cell, args.decimal_comma))
            except ValueError:
                raise InputError("line %d, column %r: %r is not a number%s" % (
                    line, col, cell, "" if args.decimal_comma else " (decimal mark '.', no thousands separator)"))
            args.texts[col].append(cell.strip())
    if all(v is None for c in ys for v in series[c]):
        raise InputError("no values to draw: every cell of %s is empty" % ", ".join(ys))
    if args.type in ("bar", "stacked") and any(v is not None and v < 0 for c in ys for v in series[c]):
        raise InputError("negative values: use a line chart, or a chart made for gains and losses")
    return labels, ys, series, gaps


def nice_ticks(lo, hi, count=5):
    if hi == lo:
        hi = lo + 1
    step = (hi - lo) / count
    mag = 10 ** math.floor(math.log10(step))
    step = next(m * mag for m in (1, 2, 2.5, 5, 10) if m * mag >= step)
    start = math.floor(lo / step) * step
    ticks, value = [round(start, 10)], start
    while ticks[-1] < hi:
        value += step
        ticks.append(round(value, 10))
    return ticks


def fmt(value, decimal_comma):
    """Axis tick text (ticks are computed, not data): plain digits, no exponent."""
    text = ("%.10f" % value).rstrip("0").rstrip(".") if value != int(value) else str(int(value))
    return text.replace(".", ",") if decimal_comma else text


def text_width(text, size):
    """Rough width in mm of text at size (mm): wide characters count double."""
    return sum(1.0 if ord(ch) > 0x2E80 else 0.56 for ch in text) * size


def build(args, labels, ys, series, gaps, tokens):
    color, font = tokens["color"], tokens["font"]
    family = font["ja"] if args.lang == "ja" else font["latin"]
    size = float(tokens["size"]["chart-text"].rstrip("pt")) * PT_TO_MM
    width, height = args.width_mm, args.height_mm
    palette = [color["chart-1"], color["chart-2"], color["chart-3"], color["chart-4"], color["chart-other"], color["text-muted"]]
    words = WORDS[args.lang]
    stacked = args.type == "stacked"
    values = [v for c in ys for v in series[c] if v is not None]
    if stacked:
        values = [sum(series[c][i] or 0 for c in ys) for i in range(len(labels))]
    lo = 0 if args.type in ("bar", "stacked") else min(values)
    hi = max(values) if values else 1
    ticks = nice_ticks(min(lo, 0) if args.type != "line" else lo, hi)
    vmin, vmax = ticks[0], ticks[-1]
    title_h = size * 2.2
    legend = args.type in ("bar", "stacked") and len(ys) > 1
    legend_h = size * 2 if legend else 0
    left = max(text_width(fmt(t, args.decimal_comma), size) for t in ticks) + size * 1.2
    right = size * 1.5
    if args.type == "line" and len(ys) > 1:
        right += max(text_width(c, size) for c in ys) + size
    top = title_h + legend_h + (size * 2.4 if args.unit else size * 1.0)
    bottom = size * 4.2
    plot_w, plot_h = width - left - right, height - top - bottom
    if plot_w < 20 or plot_h < 15:
        raise InputError("the chart is too small for its labels: raise --width-mm / --height-mm")

    def y_of(value):
        return top + plot_h - (value - vmin) / (vmax - vmin) * plot_h

    out = []
    add = out.append
    add('<svg xmlns="http://www.w3.org/2000/svg" role="img" aria-labelledby="t d" width="%gmm" height="%gmm" '
        'viewBox="0 0 %g %g" font-family=\'%s\' font-size="%.3f">' % (width, height, width, height, family, size))
    add('<title id="t">%s</title>' % escape(args.title))
    shown = args.texts  # each value as written in its CSV cell
    desc = "; ".join("%s: %s" % (c, ", ".join("%s %s" % (labels[i], shown[c][i]) for i in range(len(labels))))
                     for c in ys)
    add('<desc id="d">%s</desc>' % escape(desc))
    add('<rect width="%g" height="%g" fill="%s"/>' % (width, height, color["paper"]))
    add('<text x="0" y="%.2f" font-size="%.3f" font-weight="600" fill="%s">%s</text>' % (
        size * 1.3, size * 1.25, color["text"], escape(args.title)))
    if args.unit:
        add('<text x="0" y="%.2f" fill="%s">%s: %s</text>' % (top - size * 1.3, color["text-muted"], words["unit"], escape(args.unit)))
    for t in ticks:
        y = y_of(t)
        add('<line x1="%.2f" x2="%.2f" y1="%.2f" y2="%.2f" stroke="%s" stroke-width="%s"/>' % (
            left, left + plot_w, y, y, color["rule-strong"] if t == 0 else color["rule"], "0.3" if t == 0 else "0.2"))
        add('<text x="%.2f" y="%.2f" text-anchor="end" fill="%s">%s</text>' % (
            left - size * 0.5, y + size * 0.35, color["text-muted"], fmt(t, args.decimal_comma)))
    n = len(labels)
    band = plot_w / n
    for i, label in enumerate(labels):
        add('<text x="%.2f" y="%.2f" text-anchor="middle" fill="%s">%s</text>' % (
            left + band * (i + 0.5), top + plot_h + size * 1.4, color["text"], escape(label)))
    if args.type == "bar":
        group = band * 0.7
        bar_w = group / len(ys)
        for k, col in enumerate(ys):
            for i, v in enumerate(series[col]):
                if v is None:
                    continue
                x = left + band * i + (band - group) / 2 + bar_w * k
                add('<rect x="%.2f" y="%.2f" width="%.2f" height="%.2f" fill="%s"><title>%s %s: %s</title></rect>' % (
                    x, y_of(v), bar_w * 0.92, y_of(0) - y_of(v), palette[k], escape(col), escape(labels[i]),
                    escape(shown[col][i])))
                if len(ys) == 1:
                    add('<text x="%.2f" y="%.2f" text-anchor="middle" fill="%s">%s</text>' % (
                        x + bar_w * 0.46, y_of(v) - size * 0.4, color["text"], escape(shown[col][i])))
    elif stacked:
        bar_w = band * 0.6
        base = [0.0] * n
        for k, col in enumerate(ys):
            for i, v in enumerate(series[col]):
                if not v:
                    continue
                x = left + band * i + (band - bar_w) / 2
                add('<rect x="%.2f" y="%.2f" width="%.2f" height="%.2f" fill="%s" stroke="%s" stroke-width="0.3">'
                    '<title>%s %s: %s</title></rect>' % (x, y_of(base[i] + v), bar_w, y_of(base[i]) - y_of(base[i] + v),
                                                         palette[k], color["paper"], escape(col), escape(labels[i]),
                                                         escape(shown[col][i])))
                base[i] += v
    if legend:
        lx = 0.0
        for k, col in enumerate(ys):
            add('<rect x="%.2f" y="%.2f" width="%.2f" height="%.2f" fill="%s"/>' % (
                lx, title_h, size, size, palette[k]))
            add('<text x="%.2f" y="%.2f" fill="%s">%s</text>' % (lx + size * 1.4, title_h + size * 0.85, color["text"], escape(col)))
            lx += text_width(col, size) + size * 3
    if args.type == "line":
        for k, col in enumerate(ys):
            points, last = [], None
            for i, v in enumerate(series[col]):
                if v is None:
                    if len(points) > 1:
                        add(polyline(points, palette[k], DASHES[k]))
                    points = []
                    continue
                points.append((left + band * (i + 0.5), y_of(v)))
                last = points[-1]
                add('<circle cx="%.2f" cy="%.2f" r="%.2f" fill="%s"><title>%s %s: %s</title></circle>' % (
                    points[-1][0], points[-1][1], size * 0.22, palette[k], escape(col), escape(labels[i]), escape(shown[col][i])))
            if len(points) > 1:
                add(polyline(points, palette[k], DASHES[k]))
            if last and len(ys) > 1:
                add('<text x="%.2f" y="%.2f" fill="%s">%s</text>' % (last[0] + size * 0.6, last[1] + size * 0.35, palette[k], escape(col)))
    note = args.source or "%s: %s · %s: %s" % (words["source"], os.path.basename(args.data), words["columns"], ", ".join([args.x] + ys))
    if gaps:
        note += " · %s (%d)" % (words["gaps"], gaps)
    add('<text x="0" y="%.2f" fill="%s">%s</text>' % (height - size * 0.5, color["text-muted"], escape(note)))
    add("</svg>")
    return "\n".join(out) + "\n"


def polyline(points, stroke, dash):
    extra = ' stroke-dasharray="%s"' % dash if dash else ""
    return '<polyline fill="none" stroke="%s" stroke-width="0.6"%s points="%s"/>' % (
        stroke, extra, " ".join("%.2f,%.2f" % p for p in points))


class ArgParser(argparse.ArgumentParser):
    """argparse that names every missing or wrong parameter on stdout as well as stderr, then exits 2 (4.0.0, L4:
    a caller that reads only stdout still sees which parameter is missing)."""

    def error(self, message):
        if "required:" in message:
            text = "%s: missing parameter(s): %s" % (self.prog, message.split("required:", 1)[1].strip())
        else:
            text = "%s: %s" % (self.prog, message)
        text += "; usage: %s (--help for all)" % " ".join(self.format_usage().split()[1:])
        sys.stdout.write(text + "\n")
        sys.stdout.flush()
        sys.stderr.write(text + "\n")
        sys.exit(2)


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = ArgParser(description="Static SVG chart for a printed report, from a CSV file.")
    parser.add_argument("--data", required=True)
    parser.add_argument("--type", required=True, choices=["bar", "line", "stacked"])
    parser.add_argument("--x", required=True)
    parser.add_argument("--y", required=True)
    parser.add_argument("--title", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--unit", default="")
    parser.add_argument("--source", default="")
    parser.add_argument("--lang", default="en", choices=sorted(WORDS))
    parser.add_argument("--tokens", default=DEFAULT_TOKENS)
    parser.add_argument("--width-mm", type=float, default=160.0)
    parser.add_argument("--height-mm", type=float, default=90.0)
    parser.add_argument("--decimal-comma", action="store_true")
    parser.add_argument("--allow-gaps", action="store_true")
    parser.add_argument("--force", action="store_true")
    args = parser.parse_args(argv)
    if not args.out.lower().endswith(".svg"):
        print("svg_chart: --out must end with .svg")
        return 2
    if os.path.exists(args.out) and not args.force:
        print("svg_chart: %s exists; use another name or --force" % args.out)
        return 2
    try:
        with open(args.tokens, encoding="utf-8") as handle:
            tokens = json.load(handle)
        labels, ys, series, gaps = load(args)
        svg = build(args, labels, ys, series, gaps, tokens)
    except (InputError, OSError, KeyError, ValueError) as exc:
        print("svg_chart: %s" % exc)
        return 1
    folder = os.path.dirname(os.path.abspath(args.out))
    os.makedirs(folder, exist_ok=True)
    with open(args.out, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(svg)
    print("svg_chart: wrote %s (%s, %d point(s), %d series%s)" % (
        args.out, args.type, len(labels), len(ys), ", %d gap(s)" % gaps if gaps else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())
