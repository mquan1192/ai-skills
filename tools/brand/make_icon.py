#!/usr/bin/env python3
"""make_icon.py - the Q Kit icon, drawn from parameters (no hand-drawn SVG).

Usage: python -I -B tools/brand/make_icon.py [--write | --check] [--out <dir>]

  --write  write the SVG files to docs/img/brand/ (or --out)
  --check  exit 1 when a file in docs/img/brand/ differs from what this script draws (stale icon)
  (none)   print the parameters and the file names

Picture: a silver box (isometric cube, three faces) with a gold seam, inside a gold Q ring with two gaps and a
tail that runs down-right over the ring. Gold and silver metal, rims, gloss and drop shadow follow the house icon
style of the owner.

Files (all square, viewBox 0 0 512 512):
  qkit-badge.svg        the badge alone, transparent background (README, docs)
  qkit-badge-small.svg  the badge for 16 px: no seam, no rims, no gloss, thicker strokes
  qkit-app.svg          app tile: rounded square (22.5 % corner), dark background, thin gold border, badge at 80 %
  qkit-maskable.svg     maskable tile: full-bleed background, badge inside the 80 % safe zone
  qkit-favicon.svg      favicon: the tile with the small badge (readable on light and dark pages)

PNG files are taken from these SVG files by tools/brand/render_png.js (Node + Playwright, maintainer only).
Standard library only, Python 3.8+.
"""
import argparse
import math
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(ROOT, "docs", "img", "brand")

S = 512.0          # canvas edge
C = S / 2          # centre

P = {
    # house-style metals (gradient stops: offset, colour), diagonal top-left -> bottom-right
    "gold": [(0, "#FFF1B8"), (0.35, "#F6C552"), (0.7, "#D4952A"), (1, "#8F520C")],
    "silver": [(0, "#FFFFFF"), (0.33, "#E8EDF3"), (0.66, "#B8C3D0"), (1, "#7C889A")],
    # Q ring
    "ring_r": 186.0,          # radius of the stroke centre line
    "ring_w": 34.0,           # stroke width
    "gaps_deg": [225.0, 330.0],  # gap centres; 0 = 3 o'clock, clockwise (225 = upper left, 330 = upper right)
    "gap_deg": 16.0,          # width of each gap
    # Q tail: straight bar from tail_from to tail_to along tail_deg, light gold -> dark gold
    "tail_deg": 42.0,         # 0 = right, 90 = down; 45 = exact diagonal
    "tail_from": 140.0,       # distance from centre where the tail starts (outside the box)
    "tail_to": 248.0,         # where it ends (past the ring)
    "tail_w": 48.0,           # bar width at the start
    "tail_w_end": 34.0,       # bar width at the end
    # box (isometric cube)
    "box_r": 104.0,           # centre -> corner
    "seam_w": 9.0,            # gold seam on the lid
    # rims, gloss, shadow
    "rim_w": 3.0,
    "shadow_dy": 0.013,       # x edge
    "shadow_blur": 0.012,     # x edge
    "shadow_op": 0.45,
    # app tile
    "tile_bg": [(0, "#3A2470"), (0.55, "#1E1240"), (1, "#0E0820")],  # radial, Q Kit purple (README hero)
    "tile_corner": 0.225,
    "tile_border": 0.01,
    "tile_badge": 0.80,
    "maskable_badge": 0.72,   # badge inside the 80 % safe circle of a maskable icon
    # 16 px variant
    "small_ring_w": 50.0,
    "small_tail_w": 66.0,
    "small_tail_to": 262.0,
    "small_box_r": 112.0,
    "favicon_badge": 0.96,    # favicon tile: badge fills almost the whole tile, no border
}


def f(x):
    """Short number for SVG."""
    s = ("%.2f" % x).rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def pt(deg, r):
    a = math.radians(deg)
    return C + r * math.cos(a), C + r * math.sin(a)


def stops(lst, opacity=None):
    out = []
    for off, col in lst:
        extra = ' stop-opacity="%s"' % f(opacity) if opacity is not None else ""
        out.append('<stop offset="%s" stop-color="%s"%s/>' % (f(off), col, extra))
    return "".join(out)


def defs(p, uid):
    d = S * p["shadow_dy"]
    b = S * p["shadow_blur"]
    return (
        '<defs>'
        '<linearGradient id="%(u)sgold" x1="0" y1="0" x2="1" y2="1">%(gold)s</linearGradient>'
        '<linearGradient id="%(u)sgoldU" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="512" y2="512">%(gold)s'
        '</linearGradient>'
        '<linearGradient id="%(u)ssilver" x1="0" y1="0" x2="1" y2="1">%(silver)s</linearGradient>'
        '<linearGradient id="%(u)stail" gradientUnits="userSpaceOnUse" x1="%(tx1)s" y1="%(ty1)s" x2="%(tx2)s" '
        'y2="%(ty2)s"><stop offset="0" stop-color="#FFF1B8"/><stop offset="0.45" stop-color="#F6C552"/>'
        '<stop offset="1" stop-color="#8F520C"/></linearGradient>'
        '<linearGradient id="%(u)srimL" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="512" y2="512">'
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.95"/><stop offset="0.5" stop-color="#FFFFFF" '
        'stop-opacity="0"/></linearGradient>'
        '<linearGradient id="%(u)srimD" gradientUnits="userSpaceOnUse" x1="0" y1="0" x2="512" y2="512">'
        '<stop offset="0.5" stop-color="#000000" stop-opacity="0"/><stop offset="1" stop-color="#000000" '
        'stop-opacity="0.3"/></linearGradient>'
        '<linearGradient id="%(u)sgloss" x1="0" y1="0" x2="0" y2="1">'
        '<stop offset="0" stop-color="#FFFFFF" stop-opacity="0.38"/><stop offset="0.5" stop-color="#FFFFFF" '
        'stop-opacity="0.06"/><stop offset="0.5" stop-color="#FFFFFF" stop-opacity="0"/></linearGradient>'
        '<radialGradient id="%(u)sbg" cx="0.35" cy="0.25" r="0.95">%(bg)s</radialGradient>'
        '<filter id="%(u)sshadow" x="-10%%" y="-10%%" width="120%%" height="125%%">'
        '<feDropShadow dx="0" dy="%(d)s" stdDeviation="%(b)s" flood-color="#000000" flood-opacity="%(op)s"/>'
        '</filter>'
        '</defs>'
    ) % {
        "u": uid, "gold": stops(p["gold"]), "silver": stops(p["silver"]), "bg": stops(p["tile_bg"]),
        "d": f(d), "b": f(b), "op": f(p["shadow_op"]),
        "tx1": f(pt(p["tail_deg"], p["tail_from"])[0]), "ty1": f(pt(p["tail_deg"], p["tail_from"])[1]),
        "tx2": f(pt(p["tail_deg"], p["tail_to"])[0]), "ty2": f(pt(p["tail_deg"], p["tail_to"])[1]),
    }


def ring_arcs(p, r):
    """The ring as arcs between the gaps (path data, one 'M..A..' per arc)."""
    gaps = sorted(g % 360 for g in p["gaps_deg"])
    half = p["gap_deg"] / 2
    parts = []
    for i, g in enumerate(gaps):
        start = g + half
        end = gaps[(i + 1) % len(gaps)] - half
        if end <= start:
            end += 360
        x1, y1 = pt(start, r)
        x2, y2 = pt(end, r)
        large = 1 if end - start > 180 else 0
        parts.append("M%s %sA%s %s 0 %d 1 %s %s" % (f(x1), f(y1), f(r), f(r), large, f(x2), f(y2)))
    return "".join(parts)


def box_points(r):
    top = (C, C - r)
    ur = (C + r * math.cos(math.radians(30)), C - r / 2)
    lr = (C + r * math.cos(math.radians(30)), C + r / 2)
    bot = (C, C + r)
    ll = (C - r * math.cos(math.radians(30)), C + r / 2)
    ul = (C - r * math.cos(math.radians(30)), C - r / 2)
    return top, ur, lr, bot, ll, ul, (C, C)


def poly(points):
    return "M" + "L".join("%s %s" % (f(x), f(y)) for x, y in points) + "Z"


def tail_path(p, w_start, w_end, to=None):
    a = math.radians(p["tail_deg"])
    nx, ny = -math.sin(a), math.cos(a)
    x0, y0 = pt(p["tail_deg"], p["tail_from"])
    x1, y1 = pt(p["tail_deg"], to or p["tail_to"])
    pts = [(x0 + nx * w_start / 2, y0 + ny * w_start / 2), (x1 + nx * w_end / 2, y1 + ny * w_end / 2),
           (x1 - nx * w_end / 2, y1 - ny * w_end / 2), (x0 - nx * w_start / 2, y0 - ny * w_start / 2)]
    # round both ends with arcs
    return ("M%s %sL%s %sA%s %s 0 0 0 %s %sL%s %sA%s %s 0 0 0 %s %sZ" % (
        f(pts[0][0]), f(pts[0][1]), f(pts[1][0]), f(pts[1][1]), f(w_end / 2), f(w_end / 2), f(pts[2][0]), f(pts[2][1]),
        f(pts[3][0]), f(pts[3][1]), f(w_start / 2), f(w_start / 2), f(pts[0][0]), f(pts[0][1])))


def badge(p, uid, small=False):
    """The badge group (ring, box, tail), with rims and gloss unless small."""
    ring_w = p["small_ring_w"] if small else p["ring_w"]
    box_r = p["small_box_r"] if small else p["box_r"]
    tw0 = p["small_tail_w"] if small else p["tail_w"]
    tw1 = p["small_tail_w"] * 0.8 if small else p["tail_w_end"]
    top, ur, lr, bot, ll, ul, mid = box_points(box_r)
    ring = ring_arcs(p, p["ring_r"])
    tail = tail_path(p, tw0, tw1, p["small_tail_to"] if small else None)
    lid, left, right = poly([top, ur, mid, ul]), poly([ul, mid, bot, ll]), poly([mid, ur, lr, bot])
    out = ['<g id="%sbadge" filter="url(#%sshadow)">' % (uid, uid)]
    # ring (layer kept separate: id ...ring can spin on its own)
    out.append('<g id="%sring"><path d="%s" fill="none" stroke="url(#%sgoldU)" stroke-width="%s" '
               'stroke-linecap="butt"/>' % (uid, ring, uid, f(ring_w)))
    if not small:
        out.append('<path d="%s" fill="none" stroke="url(#%srimL)" stroke-width="%s"/>'
                   % (ring_arcs(p, p["ring_r"] + ring_w / 2 - p["rim_w"] / 2), uid, f(p["rim_w"])))
        out.append('<path d="%s" fill="none" stroke="url(#%srimD)" stroke-width="%s"/>'
                   % (ring_arcs(p, p["ring_r"] + ring_w / 2 - p["rim_w"] / 2), uid, f(p["rim_w"])))
        out.append('<path d="%s" fill="none" stroke="url(#%srimD)" stroke-width="%s"/>'
                   % (ring_arcs(p, p["ring_r"] - ring_w / 2 + p["rim_w"] / 2), uid, f(p["rim_w"] * 0.8)))
    out.append('</g>')
    # box: three silver faces, shaded
    out.append('<g id="%sbox">' % uid)
    out.append('<path d="%s" fill="url(#%ssilver)"/>' % (lid, uid))
    out.append('<path d="%s" fill="url(#%ssilver)"/><path d="%s" fill="#5A6578" fill-opacity="%s"/>'
               % (left, uid, left, "0.4" if small else "0.28"))
    out.append('<path d="%s" fill="url(#%ssilver)"/><path d="%s" fill="#2E3646" fill-opacity="%s"/>'
               % (right, uid, right, "0.65" if small else "0.5"))
    if not small:
        # gold seam: across the lid (mid of UL-top to mid of mid-UR) and down the front edge
        a = ((ul[0] + top[0]) / 2, (ul[1] + top[1]) / 2)
        b = ((mid[0] + ur[0]) / 2, (mid[1] + ur[1]) / 2)
        c = ((bot[0] + lr[0]) / 2, (bot[1] + lr[1]) / 2)
        out.append('<path d="M%s %sL%s %sL%s %s" fill="none" stroke="url(#%sgoldU)" stroke-width="%s" '
                   'stroke-linejoin="round" stroke-linecap="round"/>'
                   % (f(a[0]), f(a[1]), f(b[0]), f(b[1]), f(c[0]), f(c[1]), uid, f(p["seam_w"])))
        # edges: light on the upper left, dark on the lower right
        out.append('<path d="M%s %sL%s %sL%s %s" fill="none" stroke="#FFFFFF" stroke-opacity="0.85" '
                   'stroke-width="%s" stroke-linejoin="round"/>'
                   % (f(ll[0]), f(ll[1]), f(ul[0]), f(ul[1]), f(top[0]), f(top[1]), f(p["rim_w"])))
        out.append('<path d="M%s %sL%s %sL%s %s" fill="none" stroke="#000000" stroke-opacity="0.3" '
                   'stroke-width="%s" stroke-linejoin="round"/>'
                   % (f(ur[0]), f(ur[1]), f(lr[0]), f(lr[1]), f(bot[0]), f(bot[1]), f(p["rim_w"])))
        out.append('<path d="M%s %sL%s %sL%s %s" fill="none" stroke="#FFFFFF" stroke-opacity="0.55" '
                   'stroke-width="%s"/>' % (f(ul[0]), f(ul[1]), f(mid[0]), f(mid[1]), f(ur[0]), f(ur[1]),
                                            f(p["rim_w"] * 0.8)))
    else:
        out.append('<path d="%s" fill="none" stroke="#1B2130" stroke-opacity="0.55" stroke-width="6" '
                   'stroke-linejoin="round"/>' % poly([top, ur, lr, bot, ll, ul]))
    out.append('</g>')
    # tail, over the ring
    out.append('<g id="%stail"><path d="%s" fill="url(#%stail)"/>' % (uid, tail, uid))
    if not small:
        out.append('<path d="%s" fill="none" stroke="#000000" stroke-opacity="0.3" stroke-width="%s"/>'
                   % (tail, f(p["rim_w"] * 0.8)))
    out.append('</g>')
    if not small:
        # gloss: white, upper half, only over the shapes (mask = the shapes)
        out.append('<mask id="%sglossmask" maskUnits="userSpaceOnUse" x="0" y="0" width="512" height="512">'
                   '<path d="%s" fill="none" stroke="#FFFFFF" stroke-width="%s"/>'
                   '<path d="%s" fill="#FFFFFF"/><path d="%s" fill="#FFFFFF"/></mask>'
                   % (uid, ring, f(ring_w), poly([top, ur, lr, bot, ll, ul]), tail))
        out.append('<rect x="0" y="0" width="512" height="512" fill="url(#%sgloss)" mask="url(#%sglossmask)"/>'
                   % (uid, uid))
    out.append('</g>')
    return "".join(out)


def svg(body, p, uid, title):
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" width="512" height="512">'
            '<title>%s</title>%s%s</svg>\n' % (title, defs(p, uid), body))


def scaled(inner, scale):
    off = C * (1 - scale)
    return '<g transform="translate(%s %s) scale(%s)">%s</g>' % (f(off), f(off), f(scale), inner)


def tile(p, uid, inner, maskable=False, favicon=False):
    if favicon:
        r = S * p["tile_corner"]
        bg = '<rect width="512" height="512" rx="%s" fill="url(#%sbg)"/>' % (f(r), uid)
        return bg + scaled(inner, p["favicon_badge"])
    if maskable:
        bg = '<rect width="512" height="512" fill="url(#%sbg)"/>' % uid
        return bg + scaled(inner, p["maskable_badge"])
    r = S * p["tile_corner"]
    bw = S * p["tile_border"]
    bg = ('<rect x="%s" y="%s" width="%s" height="%s" rx="%s" fill="url(#%sbg)" stroke="url(#%sgoldU)" '
          'stroke-width="%s"/>' % (f(bw / 2), f(bw / 2), f(S - bw), f(S - bw), f(r - bw / 2), uid, uid, f(bw)))
    return bg + scaled(inner, p["tile_badge"])


def build(p=P):
    return {
        "qkit-badge.svg": svg(badge(p, "q"), p, "q", "Q Kit"),
        "qkit-badge-small.svg": svg(badge(p, "q", small=True), p, "q", "Q Kit"),
        "qkit-app.svg": svg(tile(p, "q", badge(p, "q")), p, "q", "Q Kit"),
        "qkit-maskable.svg": svg(tile(p, "q", badge(p, "q"), maskable=True), p, "q", "Q Kit"),
        "qkit-favicon.svg": svg(tile(p, "q", badge(p, "q", small=True), favicon=True), p, "q", "Q Kit"),
    }


def main(argv=None):
    ap = argparse.ArgumentParser(description="Draw the Q Kit icon SVG files from parameters.")
    g = ap.add_mutually_exclusive_group()
    g.add_argument("--write", action="store_true", help="write the SVG files")
    g.add_argument("--check", action="store_true", help="exit 1 when a file is stale")
    ap.add_argument("--out", default=OUT, help="folder (default docs/img/brand)")
    a = ap.parse_args(argv)
    files = build()
    if a.write:
        os.makedirs(a.out, exist_ok=True)
        for name, text in files.items():
            with open(os.path.join(a.out, name), "w", encoding="utf-8", newline="\n") as h:
                h.write(text)
            print("[OK] wrote %s" % name)
        return 0
    if a.check:
        bad = 0
        for name, text in files.items():
            path = os.path.join(a.out, name)
            try:
                with open(path, encoding="utf-8") as h:
                    same = h.read() == text
            except OSError:
                same = False
            if not same:
                bad += 1
                print("[FAIL] %s is missing or stale: run tools/brand/make_icon.py --write" % name)
        if not bad:
            print("[OK] %d icon SVG files match the script" % len(files))
        return 1 if bad else 0
    for k in ("ring_r", "ring_w", "gaps_deg", "gap_deg", "tail_deg", "tail_from", "tail_to", "box_r", "tile_bg"):
        print("%-10s %s" % (k, P[k]))
    print("files: " + ", ".join(sorted(files)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
