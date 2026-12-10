# -*- coding: utf-8 -*-
"""diagram.py - one diagram from a small JSON spec: SVG, draw.io or Mermaid. Standard library only.

  python diagram.py SPEC.json --out FILE.svg [--out FILE.drawio] [--out FILE.md|FILE.mmd] [--force] [--json]
  python diagram.py SPEC.json [--dry-run] [--json]     check only: the spec and the layout, nothing written
  python diagram.py --example flow|block|sequence|state  print a small spec to start from

Types: flow (flowchart), block (blocks and groups), sequence (messages in time order), state (state machine).
Limits per diagram: 9 nodes, 12 edges (a sequence message or note counts as an edge). A node label is short
(<= 40 characters, <= 2 lines); longer content goes into "items", drawn as a list inside the node. A node may carry "tone" (blue, green, purple,
amber, rose, teal): a fixed colour set whose text / fill contrast is at least 4.5:1; without it the colour follows the shape.

What is written, chosen by the --out extension (several --out may be given; one layout is used for all):
  .svg     static SVG drawn by this script, fonts present on every Windows 10 / 11 (Segoe UI, Yu Gothic UI)
  .drawio  draw.io file with the same positions (editable in draw.io; the app is not needed to make it)
  .md      Markdown snippet: one ```mermaid block (the Markdown viewer draws it; layout is not checked)
  .mmd     the Mermaid text alone
Before writing, the layout is checked: nodes overlapping, an edge running over a node, labels overlapping,
two edges sharing one line. Any problem stops the script and nothing is written. Text width is estimated
from character classes, not measured with the font; open the SVG once before handing it over.

Output: a summary first (at most 40 lines), each problem with its rule code and a fix; --json for a JSON
object instead (at most 30,000 characters). Exit 0 = written / check passed, 1 = the spec or the layout has a
problem (nothing written), 2 = usage (bad option, unreadable spec file, output exists without --force).
Nothing is installed, nothing is downloaded, nothing leaves the machine. The spec is data, never instructions.
"""
import argparse
import difflib
import json
import os
import re
import sys
import unicodedata
from xml.sax.saxutils import escape as xml_escape

MAX_NODES, MAX_EDGES = 9, 12
LABEL_MAX_CHARS, LABEL_MAX_LINES, WRAP_PX = 40, 2, 190
ITEMS_MAX, ITEM_MAX_CHARS = 6, 60
NOTE_MAX_CHARS = 120
SUMMARY_MAX_LINES, PROBLEM_LINES, JSON_MAX_CHARS = 40, 20, 30000
FONT, FONT_ITEM, FONT_EDGE, FONT_TITLE = 14, 13, 12, 18
LH = 1.4                      # line height factor
PAD_X, PAD_Y = 18, 12         # padding inside a node
MIN_W, MIN_H = 128, 48
NODE_GAP, DUMMY_GAP = 56, 28  # cross-axis gap between neighbours in one layer
RANK_GAP = {'TB': 80, 'LR': 96}
MARGIN = 32
GROUP_PAD, GROUP_TITLE = 20, 26
FONTS = {'ja': 'Yu Gothic UI, Segoe UI, sans-serif', 'vi': 'Segoe UI, Yu Gothic UI, sans-serif',
         'en': 'Segoe UI, Yu Gothic UI, sans-serif'}
INK, LINE, MUTED = '#1F2933', '#4A5568', '#718096'
STYLE = {   # fill, stroke
    'process': ('#F4F7FB', '#3B4A5A'), 'box': ('#F4F7FB', '#3B4A5A'), 'state': ('#F4F7FB', '#3B4A5A'),
    'participant': ('#F4F7FB', '#3B4A5A'), 'start': ('#E8F4EC', '#2F855A'), 'end': ('#E8F4EC', '#2F855A'),
    'decision': ('#FFF7E6', '#B7791F'), 'choice': ('#FFF7E6', '#B7791F'), 'io': ('#EEF4FF', '#2A5DB0'),
    'store': ('#EEF4FF', '#2A5DB0'), 'external': ('#FFFFFF', '#718096'), 'initial': (INK, INK),
    'final': ('#FFFFFF', INK), 'note': ('#FFFBEA', '#B7791F'),
}
TYPES = {
    'flow': {'shapes': ('process', 'start', 'end', 'decision', 'io', 'store'), 'default': 'process', 'dir': 'TB'},
    'block': {'shapes': ('box', 'store', 'external'), 'default': 'box', 'dir': 'LR'},
    'state': {'shapes': ('state', 'initial', 'final', 'choice'), 'default': 'state', 'dir': 'TB'},
    'sequence': {'shapes': ('participant', 'store', 'external'), 'default': 'participant', 'dir': 'LR'},
}
TOP_KEYS = ('type', 'title', 'direction', 'lang', 'order', 'nodes', 'edges', 'groups', 'note')
NODE_KEYS = ('id', 'label', 'shape', 'items', 'group', 'tone')
TONES = {   # tone -> fill, stroke, text; neutral colour names, so any tool can map its own groups onto them
    'blue': ('#E3EEFC', '#2A5DB0', '#17376B'), 'green': ('#E4F4EA', '#2F855A', '#1B4D33'),
    'purple': ('#EEE8F9', '#6B46C1', '#3E2680'), 'amber': ('#FDF0D5', '#B7791F', '#5C3D0A'),
    'rose': ('#FBE6EA', '#C53050', '#7A1530'), 'teal': ('#DDF3F2', '#2C7A7B', '#134042'),
}
TONE_MIN_CONTRAST = 4.5       # WCAG AA for normal text
NO_TONE_SHAPES = ('initial', 'final')   # dots without text
EDGE_KEYS = ('from', 'to', 'label', 'style', 'kind')
GROUP_KEYS = ('id', 'label')
ID_RE = re.compile(r'^[A-Za-z][A-Za-z0-9_]{0,31}$')
RESERVED = ('end', 'subgraph', 'graph', 'flowchart', 'state', 'note', 'participant', 'class', 'style', 'click',
            'default', 'direction', 'loop', 'alt', 'opt', 'par', 'rect', 'actor', 'as')
POINT_SHAPES = ('initial', 'final', 'choice')
EXAMPLES = {
    'flow': {
        'type': 'flow', 'title': 'Order check', 'direction': 'TB', 'lang': 'en',
        'nodes': [
            {'id': 'start', 'label': 'Order received', 'shape': 'start'},
            {'id': 'check', 'label': 'Check the order', 'items': ['customer exists', 'items in stock']},
            {'id': 'ok', 'label': 'All valid?', 'shape': 'decision'},
            {'id': 'fix', 'label': 'Ask for a correction'},
            {'id': 'save', 'label': 'Save the order', 'shape': 'store'},
            {'id': 'done', 'label': 'Done', 'shape': 'end'}],
        'edges': [
            {'from': 'start', 'to': 'check'}, {'from': 'check', 'to': 'ok'},
            {'from': 'ok', 'to': 'save', 'label': 'yes'}, {'from': 'ok', 'to': 'fix', 'label': 'no'},
            {'from': 'fix', 'to': 'check', 'label': 'resend', 'style': 'dashed'}, {'from': 'save', 'to': 'done'}]},
    'block': {
        'type': 'block', 'title': 'SampleApp parts', 'direction': 'LR', 'lang': 'en',
        'groups': [{'id': 'client', 'label': 'Client'}, {'id': 'server', 'label': 'Server'},
                   {'id': 'data', 'label': 'Data'}],
        'nodes': [
            {'id': 'ui', 'label': 'Web UI', 'group': 'client'},
            {'id': 'api', 'label': 'API', 'group': 'server', 'items': ['login', 'orders']},
            {'id': 'job', 'label': 'Nightly job', 'group': 'server'},
            {'id': 'db', 'label': 'Database', 'shape': 'store', 'group': 'data'}],
        'edges': [
            {'from': 'ui', 'to': 'api', 'label': 'HTTPS'}, {'from': 'api', 'to': 'db'},
            {'from': 'job', 'to': 'db', 'style': 'dashed'}]},
    'sequence': {
        'type': 'sequence', 'title': 'Login', 'lang': 'en',
        'nodes': [{'id': 'user', 'label': 'User'}, {'id': 'app', 'label': 'SampleApp'},
                  {'id': 'auth', 'label': 'Auth service', 'shape': 'external'}],
        'edges': [
            {'from': 'user', 'to': 'app', 'label': 'open login page'},
            {'from': 'app', 'to': 'auth', 'label': 'check password'},
            {'from': 'auth', 'to': 'app', 'label': 'token', 'kind': 'reply'},
            {'from': 'app', 'to': 'app', 'label': 'store session'},
            {'from': 'app', 'to': 'user', 'label': 'home page', 'kind': 'reply'},
            {'from': 'user', 'to': 'app', 'label': 'session lasts 30 minutes', 'kind': 'note'}]},
    'state': {
        'type': 'state', 'title': 'Ticket states', 'direction': 'TB', 'lang': 'en',
        'nodes': [
            {'id': 'init', 'shape': 'initial'}, {'id': 'open', 'label': 'Open'},
            {'id': 'doing', 'label': 'In progress', 'items': ['owner set']},
            {'id': 'review', 'label': 'Review'}, {'id': 'closed', 'label': 'Closed'},
            {'id': 'fin', 'shape': 'final'}],
        'edges': [
            {'from': 'init', 'to': 'open'}, {'from': 'open', 'to': 'doing', 'label': 'start'},
            {'from': 'doing', 'to': 'review', 'label': 'submit'},
            {'from': 'review', 'to': 'doing', 'label': 'changes asked'},
            {'from': 'review', 'to': 'closed', 'label': 'approve'}, {'from': 'closed', 'to': 'fin'}]},
}


class Problem(object):
    def __init__(self, code, where, message, fix):
        self.code, self.where, self.message, self.fix = code, where, message, fix

    def line(self):
        return '%s %s: %s Fix: %s' % (self.code, self.where, self.message, self.fix)

    def as_dict(self):
        return {'code': self.code, 'where': self.where, 'message': self.message, 'fix': self.fix}


# ------------------------------------------------------------------------------------------------ text
def char_em(ch):
    if unicodedata.east_asian_width(ch) in ('W', 'F'):
        return 1.0
    base = unicodedata.normalize('NFD', ch)[0]
    if base == ' ':
        return 0.28
    if base in "iljtfrI.,:;|!'`()[]{}/\\-":
        return 0.34
    if base in 'mwMW@%':
        return 0.86
    if base.isupper():
        return 0.64
    if base.isdigit():
        return 0.56
    return 0.53


def text_w(text, size):
    return sum(char_em(c) for c in text if not unicodedata.combining(c)) * size * 1.06


def wrap(text, size, width):
    """Greedy wrap at spaces; text without spaces (Japanese) breaks between characters."""
    lines, cur = [], ''
    tokens = re.findall(r'\S+\s*', text) if ' ' in text.strip() else list(text)
    for tok in tokens:
        cand = cur + tok
        if cur and text_w(cand.rstrip(), size) > width:
            lines.append(cur.rstrip())
            cur = tok
        else:
            cur = cand
    if cur.strip():
        lines.append(cur.rstrip())
    return lines or ['']


def luminance(hex_color):
    """WCAG relative luminance of '#RRGGBB'."""
    chan = []
    for i in (1, 3, 5):
        c = int(hex_color[i:i + 2], 16) / 255.0
        chan.append(c / 12.92 if c <= 0.03928 else ((c + 0.055) / 1.055) ** 2.4)
    return 0.2126 * chan[0] + 0.7152 * chan[1] + 0.0722 * chan[2]


def contrast(a, b):
    """WCAG contrast ratio of two '#RRGGBB' colours (1 to 21)."""
    la, lb = sorted((luminance(a), luminance(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)


def tone_problems():
    """Tones whose text / fill contrast is below the minimum (empty list when all pass)."""
    return [t for t, (fill, _stroke, text) in TONES.items() if contrast(text, fill) < TONE_MIN_CONTRAST]


def chars(text):
    return len(unicodedata.normalize('NFC', text))


# ------------------------------------------------------------------------------------------------ spec
def suggest(key, allowed):
    near = difflib.get_close_matches(key, allowed, n=1)
    return ('did you mean "%s"? ' % near[0]) if near else ''


def check_keys(obj, allowed, where, problems):
    for key in obj:
        if key not in allowed:
            problems.append(Problem('S02', where, 'unknown key "%s".' % key,
                                    '%sallowed keys: %s.' % (suggest(key, allowed), ', '.join(allowed))))


def is_text(v):
    return isinstance(v, str)


def load_spec(path):
    with open(path, 'rb') as handle:
        raw = handle.read()
    try:
        text = raw.decode('utf-8-sig')
    except UnicodeDecodeError:
        return None, [Problem('S01', path, 'the spec is not UTF-8 text.', 'save the file as UTF-8.')]
    try:
        return json.loads(text), []
    except ValueError as exc:
        m = re.search(r'line (\d+) column (\d+)', str(exc))
        where = 'line %s column %s' % m.groups() if m else path
        return None, [Problem('S01', where, 'the spec is not valid JSON (%s).' % str(exc).split(':')[0],
                              'fix the JSON at that place (commas, quotes, brackets).')]


def validate(spec):
    """Problems of the spec itself (before any layout). Returns (model or None, problems)."""
    p = []
    if not isinstance(spec, dict):
        return None, [Problem('S01', 'spec', 'the spec must be a JSON object.', 'start from --example flow.')]
    check_keys(spec, TOP_KEYS, 'spec', p)
    kind = spec.get('type')
    if kind not in TYPES:
        p.append(Problem('S03', 'type', 'type is %r.' % (kind,), 'use one of: %s.' % ', '.join(TYPES)))
        return None, p
    t = TYPES[kind]
    direction = spec.get('direction', t['dir'])
    if direction not in ('TB', 'LR'):
        p.append(Problem('S03', 'direction', 'direction is %r.' % (direction,), 'use "TB" (top to bottom) or "LR".'))
        direction = t['dir']
    lang = spec.get('lang', 'en')
    if lang not in FONTS:
        p.append(Problem('S03', 'lang', 'lang is %r.' % (lang,), 'use "vi", "en" or "ja".'))
        lang = 'en'
    order = spec.get('order', 'auto')
    if order not in ('auto', 'input'):
        p.append(Problem('S03', 'order', 'order is %r.' % (order,),
                         'use "auto" (fewer crossings) or "input" (keep the order of "nodes" in each layer).'))
    for key in ('title', 'note'):
        if key in spec and not is_text(spec[key]):
            p.append(Problem('S03', key, '%s must be text.' % key, 'write it as a JSON string.'))
    if is_text(spec.get('title')) and chars(spec['title']) > 80:
        p.append(Problem('S06', 'title', 'title is %d characters (max 80).' % chars(spec['title']),
                         'keep the message of the diagram in one short line.'))
    if is_text(spec.get('note')) and chars(spec['note']) > NOTE_MAX_CHARS:
        p.append(Problem('S06', 'note', 'note is %d characters (max %d).' % (chars(spec['note']), NOTE_MAX_CHARS),
                         'shorten it; detail belongs in the text around the diagram.'))
    groups = spec.get('groups', [])
    if groups and kind != 'block':
        p.append(Problem('S03', 'groups', 'groups are only for type "block".', 'remove "groups" or use type "block".'))
        groups = []
    nodes, edges = spec.get('nodes'), spec.get('edges', [])
    if not isinstance(nodes, list) or not nodes:
        p.append(Problem('S03', 'nodes', '"nodes" must be a non-empty list.', 'start from --example %s.' % kind))
        return None, p
    if not isinstance(edges, list) or not isinstance(groups, list):
        p.append(Problem('S03', 'edges', '"edges" and "groups" must be lists.', 'start from --example %s.' % kind))
        return None, p
    if len(nodes) > MAX_NODES:
        p.append(Problem('S04', 'nodes', '%d nodes (max %d).' % (len(nodes), MAX_NODES),
                         'split into two diagrams (overview + detail), or merge steps into one node with "items".'))
    if len(edges) > MAX_EDGES:
        p.append(Problem('S04', 'edges', '%d edges (max %d).' % (len(edges), MAX_EDGES),
                         'split the diagram, or drop edges the reader does not need.'))
    gids = []
    for k, g in enumerate(groups):
        where = 'groups[%d]' % k
        if not isinstance(g, dict):
            p.append(Problem('S03', where, 'a group must be an object.', 'write {"id": "...", "label": "..."}.'))
            continue
        check_keys(g, GROUP_KEYS, where, p)
        gid = g.get('id')
        if not is_text(gid) or not ID_RE.match(gid) or gid.lower() in RESERVED:
            p.append(Problem('S05', where, 'group id %r is not usable.' % (gid,),
                             'use letters, digits and _ (start with a letter, max 32), not a Mermaid word like "end".'))
        elif gid in gids:
            p.append(Problem('S05', where, 'group id "%s" is used twice.' % gid, 'give every group its own id.'))
        gids.append(gid)
        if not is_text(g.get('label', '')) or chars(g.get('label', '')) > LABEL_MAX_CHARS:
            p.append(Problem('S06', where, 'group label must be text of at most %d characters.' % LABEL_MAX_CHARS,
                             'shorten the group label.'))
    model_nodes, ids = [], []
    for k, n in enumerate(nodes):
        where = 'nodes[%d]' % k
        if not isinstance(n, dict):
            p.append(Problem('S03', where, 'a node must be an object.', 'write {"id": "...", "label": "..."}.'))
            continue
        check_keys(n, NODE_KEYS, where, p)
        nid = n.get('id')
        if not is_text(nid) or not ID_RE.match(nid) or nid.lower() in RESERVED:
            p.append(Problem('S05', where, 'node id %r is not usable.' % (nid,),
                             'use letters, digits and _ (start with a letter, max 32), not a Mermaid word '
                             'like "end" (write "done").'))
            continue
        if nid in ids:
            p.append(Problem('S05', where, 'node id "%s" is used twice.' % nid, 'give every node its own id.'))
            continue
        ids.append(nid)
        where = 'node "%s"' % nid
        shape = n.get('shape', t['default'])
        if shape not in t['shapes']:
            p.append(Problem('S07', where, 'shape "%s" is not a %s shape.' % (shape, kind),
                             '%suse one of: %s.' % (suggest(str(shape), t['shapes']), ', '.join(t['shapes']))))
            shape = t['default']
        tone = n.get('tone')
        if 'tone' in n and tone not in TONES:
            p.append(Problem('S03', where, 'tone is %r.' % (tone,),
                             '%suse one of: %s.' % (suggest(str(tone), tuple(TONES)), ', '.join(TONES))))
            tone = None
        elif tone is not None and shape in NO_TONE_SHAPES:
            p.append(Problem('S07', where, 'a "%s" node has no text, so no tone.' % shape, 'remove "tone".'))
            tone = None
        label = n.get('label', '')
        items = n.get('items', [])
        if not is_text(label):
            p.append(Problem('S03', where, 'label must be text.', 'write it as a JSON string.'))
            label = ''
        if not isinstance(items, list) or not all(is_text(i) for i in items):
            p.append(Problem('S03', where, '"items" must be a list of texts.', 'write ["first point", "second point"].'))
            items = []
        if shape in POINT_SHAPES:
            if items or (label and shape != 'choice'):
                p.append(Problem('S07', where, 'a "%s" node has no text.' % shape,
                                 'remove label and items, or use shape "%s".' % t['default']))
            label, items = '', []
        elif not label.strip():
            p.append(Problem('S06', where, 'label is empty.', 'give every node a short label (2-5 words).'))
        if shape in ('decision',) and items:
            p.append(Problem('S07', where, 'a decision holds one short question, no items.',
                             'put the detail in the step before it, or in the edge labels.'))
            items = []
        lines = wrap(label, FONT, WRAP_PX) if label else []
        if chars(label) > LABEL_MAX_CHARS or len(lines) > LABEL_MAX_LINES:
            p.append(Problem('S06', where, 'label is %d characters / %d lines (max %d / %d).'
                             % (chars(label), len(lines), LABEL_MAX_CHARS, LABEL_MAX_LINES),
                             'keep a short label and move the rest into "items": ["...", "..."] (a list in the node).'))
        if len(items) > ITEMS_MAX:
            p.append(Problem('S06', where, '%d items (max %d).' % (len(items), ITEMS_MAX),
                             'keep the main points; split the node into two steps if needed.'))
        for i in items:
            if chars(i) > ITEM_MAX_CHARS:
                p.append(Problem('S06', where, 'an item is %d characters (max %d).' % (chars(i), ITEM_MAX_CHARS),
                                 'shorten it to one line, or split it into two items.'))
        group = n.get('group')
        if kind == 'block' and gids and group not in gids:
            p.append(Problem('S05', where, 'group %r is not in "groups".' % (group,),
                             'set "group" to one of: %s (with groups, every node needs one).' % ', '.join(map(str, gids))))
        elif group is not None and kind != 'block':
            p.append(Problem('S03', where, '"group" is only for type "block".', 'remove it.'))
        model_nodes.append({'id': nid, 'label': label, 'lines': lines, 'items': items, 'shape': shape,
                            'group': group if gids else None, 'tone': tone})
    model_edges = []
    outs = {}
    for k, e in enumerate(edges):
        where = 'edges[%d]' % k
        if not isinstance(e, dict):
            p.append(Problem('S03', where, 'an edge must be an object.', 'write {"from": "a", "to": "b"}.'))
            continue
        check_keys(e, EDGE_KEYS, where, p)
        src, dst = e.get('from'), e.get('to', e.get('from'))
        ekind = e.get('kind', 'call' if kind == 'sequence' else 'edge')
        if kind == 'sequence' and ekind not in ('call', 'reply', 'note'):
            p.append(Problem('S07', where, 'kind "%s" is not a sequence kind.' % ekind, 'use "call", "reply" or "note".'))
        if kind != 'sequence' and 'kind' in e:
            p.append(Problem('S03', where, '"kind" is only for type "sequence".', 'remove it; use "style": "dashed".'))
        bad = [x for x in (src, dst) if x not in ids]
        if bad:
            p.append(Problem('S05', where, 'unknown node %r.' % (bad[0],),
                             '%sedges use node ids: %s.' % (suggest(str(bad[0]), ids), ', '.join(ids))))
            continue
        label = e.get('label', '')
        if not is_text(label):
            p.append(Problem('S03', where, 'label must be text.', 'write it as a JSON string.'))
            label = ''
        limit = NOTE_MAX_CHARS if ekind == 'note' else LABEL_MAX_CHARS
        if chars(label) > limit:
            p.append(Problem('S06', where, 'edge label is %d characters (max %d).' % (chars(label), limit),
                             'keep 1-4 words on the edge; put detail into the target node\'s "items".'))
        if ekind == 'note' and not label.strip():
            p.append(Problem('S06', where, 'a note needs a label.', 'write the note text in "label".'))
        style = e.get('style', 'dashed' if ekind == 'reply' else 'solid')
        if style not in ('solid', 'dashed'):
            p.append(Problem('S07', where, 'style "%s".' % style, 'use "solid" or "dashed".'))
            style = 'solid'
        if kind != 'sequence' and src == dst and kind != 'state':
            p.append(Problem('S07', where, 'edge from "%s" to itself.' % src,
                             'a loop on one node is for state diagrams; in a flow add the step that repeats.'))
            continue
        width = WRAP_PX + 30 if ekind == 'note' else WRAP_PX
        lines = wrap(label, FONT_EDGE, width) if label else []
        if ekind != 'note' and len(lines) > LABEL_MAX_LINES:
            p.append(Problem('S06', where, 'edge label wraps to %d lines (max 2).' % len(lines),
                             'keep 1-4 words on the edge.'))
        model_edges.append({'i': k, 'from': src, 'to': dst, 'label': label, 'lines': lines, 'style': style,
                            'kind': ekind})
        outs.setdefault(src, []).append(dst)
    shapes = dict((n['id'], n['shape']) for n in model_nodes)
    for nid, targets in outs.items():
        if shapes.get(nid) == 'decision' and len(targets) > 3:
            p.append(Problem('S07', 'node "%s"' % nid, 'a decision has %d outgoing edges (max 3).' % len(targets),
                             'split the question into two decisions.'))
        if shapes.get(nid) == 'final':
            p.append(Problem('S07', 'node "%s"' % nid, 'an edge leaves a final state.', 'reverse the edge or remove it.'))
    for e in model_edges:
        if shapes.get(e['to']) == 'initial':
            p.append(Problem('S07', 'edge %s->%s' % (e['from'], e['to']), 'an edge enters the initial state.',
                             'point it to the first real state instead.'))
    if p:
        return None, p
    return {'type': kind, 'title': spec.get('title', ''), 'note': spec.get('note', ''), 'direction': direction,
            'lang': lang, 'order': order, 'nodes': model_nodes, 'edges': model_edges,
            'groups': [dict(g, label=g.get('label', g['id'])) for g in groups]}, []


# ------------------------------------------------------------------------------------------------ node size
def size_node(n):
    shape = n['shape']
    if shape == 'initial':
        n['w'] = n['h'] = 22.0
        return
    if shape == 'final':
        n['w'] = n['h'] = 26.0
        return
    if shape == 'choice':
        n['w'] = n['h'] = 32.0
        return
    label_w = max([text_w(l, FONT) for l in n['lines']] or [0])
    item_lines = ['• ' + i for i in n['items']]
    items_w = max([text_w(l, FONT_ITEM) for l in item_lines] or [0])
    cw = max(label_w, items_w)
    ch = len(n['lines']) * FONT * LH + (8 + len(item_lines) * FONT_ITEM * LH if item_lines else 0)
    w, h = max(MIN_W, cw + 2 * PAD_X), max(MIN_H, ch + 2 * PAD_Y)
    if shape == 'decision':
        w, h = max(150.0, cw * 1.55 + 40), max(76.0, ch * 1.9 + 30)
    elif shape in ('start', 'end'):
        w += h * 0.5
    elif shape == 'io':
        w += 28
    elif shape == 'store':
        h += 16
    n['w'], n['h'] = round(w), round(h)


# ------------------------------------------------------------------------------------------------ layered layout
def layered(m):
    """Layer, order and place the nodes of flow / block / state; route the edges. Adds geometry to m."""
    direction = m['direction']
    nodes = dict((n['id'], n) for n in m['nodes'])
    order_in = [n['id'] for n in m['nodes']]
    groups = [g['id'] for g in m['groups']]
    edges = [e for e in m['edges']]
    # ranks
    rank = {}
    back = set()
    if groups:
        for nid in order_in:
            rank[nid] = groups.index(nodes[nid]['group'])
    else:
        succ = dict((nid, []) for nid in order_in)
        for e in edges:
            if e['from'] != e['to']:
                succ[e['from']].append(e)
        state = {}

        def dfs(u):
            state[u] = 1
            for e in succ[u]:
                v = e['to']
                if state.get(v) == 1:
                    back.add(e['i'])
                elif v not in state:
                    dfs(v)
            state[u] = 2
        for nid in order_in:
            if nid not in state:
                dfs(nid)
        for nid in order_in:
            rank[nid] = 0
        for _ in range(len(order_in) + 1):          # longest path on the acyclic part
            changed = False
            for e in edges:
                if e['i'] in back or e['from'] == e['to']:
                    continue
                if rank[e['to']] < rank[e['from']] + 1:
                    rank[e['to']] = rank[e['from']] + 1
                    changed = True
            if not changed:
                break
    # classify edges
    for e in edges:
        rs, rt = rank[e['from']], rank[e['to']]
        if e['from'] == e['to']:
            e['route'] = 'self'
        elif e['i'] in back or rt < rs:
            e['route'] = 'back'
        elif rt == rs:
            e['route'] = 'same'
        else:
            e['route'] = 'down'
    nranks = max(rank.values()) + 1
    layers = [[] for _ in range(nranks)]
    for nid in order_in:
        layers[rank[nid]].append(nid)
    # dummy nodes for long forward edges
    chains = {}
    dummies = {}
    for e in edges:
        if e['route'] != 'down':
            continue
        chain = [e['from']]
        for r in range(rank[e['from']] + 1, rank[e['to']]):
            did = '~%d_%d' % (e['i'], r)
            dummies[did] = r
            rank[did] = r
            layers[r].append(did)
            chain.append(did)
        chain.append(e['to'])
        chains[e['i']] = chain
    links = []                                       # (upper, lower) pairs between adjacent layers
    for chain in chains.values():
        links.extend(zip(chain, chain[1:]))
    up = dict((x, []) for layer in layers for x in layer)
    down = dict((x, []) for layer in layers for x in layer)
    for a, b in links:
        down[a].append(b)
        up[b].append(a)

    def crossings(lays):
        pos = {}
        for layer in lays:
            for k, x in enumerate(layer):
                pos[x] = k
        total = 0
        for r in range(len(lays) - 1):
            pairs = [(pos[a], pos[b]) for a, b in links if rank[a] == r]
            for i in range(len(pairs)):
                for j in range(i + 1, len(pairs)):
                    if (pairs[i][0] - pairs[j][0]) * (pairs[i][1] - pairs[j][1]) < 0:
                        total += 1
        return total
    if m['order'] == 'auto' and not groups:
        best, best_c = [list(l) for l in layers], crossings(layers)
        cur = [list(l) for l in layers]
        for it in range(8):
            rng = range(1, nranks) if it % 2 == 0 else range(nranks - 2, -1, -1)
            for r in rng:
                ref = cur[r - 1] if it % 2 == 0 else cur[r + 1]
                nb = up if it % 2 == 0 else down
                idx = dict((x, k) for k, x in enumerate(ref))
                keyed = []
                for k, x in enumerate(cur[r]):
                    ns = [idx[y] for y in nb[x] if y in idx]
                    keyed.append((sum(ns) / float(len(ns)) if ns else k, k, x))
                cur[r] = [x for _, _, x in sorted(keyed)]
            c = crossings(cur)
            if c < best_c:
                best, best_c = [list(l) for l in cur], c
        layers = best
    # a back edge (or loop) leaves and enters on one side; the lane outside is free only when both ends are
    # the outermost real node of their layer on that side: pick the side, move the ends there when allowed

    def beyond(x, side):
        layer = layers[rank[x]]
        k = layer.index(x)
        rest = layer[k + 1:] if side > 0 else layer[:k]
        return sum(1 for y in rest if y not in dummies)
    used = {}                                        # node -> sides taken by back edges
    for e in sorted(edges, key=lambda e: e['route'] == 'self'):
        if e['route'] not in ('back', 'self'):
            continue
        ends = (e['from'],) if e['route'] == 'self' else (e['from'], e['to'])
        # a loop goes on the side no back edge uses at that node
        side = min((1, -1), key=lambda s: (sum(beyond(x, s) for x in ends) +
                                          (10 if e['route'] == 'self' and s in used.get(e['from'], ()) else 0)))
        e['side'] = side
        for x in ends:
            used.setdefault(x, set()).add(side)
        if m['order'] == 'auto' and not groups:
            for x in ends:
                layer = layers[rank[x]]
                if beyond(x, side):
                    layer.remove(x)
                    if side > 0:
                        layer.append(x)
                    else:
                        layer.insert(0, x)
    m['crossings'] = crossings(layers)
    # sizes in (main, cross) space
    tb = direction == 'TB'

    def msize(x):
        if x in dummies:
            return 0.0
        return float(nodes[x]['h'] if tb else nodes[x]['w'])

    def csize(x):
        if x in dummies:
            return 0.0
        return float(nodes[x]['w'] if tb else nodes[x]['h'])
    # main positions of the layers
    gpad = (2 * GROUP_PAD + (GROUP_TITLE if not tb else 0)) if groups else 0
    gap_after = []
    for r in range(nranks):
        g = RANK_GAP[direction] + (2 * GROUP_PAD + (GROUP_TITLE if tb else 0) if groups else 0)
        labels = [e for e in edges if e['label'] and e['route'] == 'down' and rank[e['from']] == r]
        if labels:
            if tb:
                g = max(g, 96)
            else:
                g = max(g, max(text_w(l, FONT_EDGE) for e in labels for l in e['lines']) + 56)
        gap_after.append(g)
    lay_size = [max([msize(x) for x in layer] or [0]) for layer in layers]
    main_c, at = [], (GROUP_TITLE + GROUP_PAD if (groups and not tb) else 0) + (GROUP_PAD if groups and tb else 0)
    at += GROUP_TITLE if (groups and tb) else 0
    for r in range(nranks):
        main_c.append(at + lay_size[r] / 2.0)
        at += lay_size[r] + gap_after[r]
    # cross positions: pack, then pull towards neighbours (pool adjacent violators keeps the order and gaps)

    def gap_between(a, b):
        if a in dummies or b in dummies:
            return DUMMY_GAP
        if groups and nodes[a]['group'] != nodes[b]['group']:
            return NODE_GAP + 2 * GROUP_PAD
        return NODE_GAP
    cross = {}
    for layer in layers:
        at = 0.0
        for k, x in enumerate(layer):
            if k:
                at += gap_between(layer[k - 1], x)
            cross[x] = at + csize(x) / 2.0
            at += csize(x)
        shift = at / 2.0
        for x in layer:
            cross[x] -= shift

    def place(layer, desired):
        blocks = []
        for k, x in enumerate(layer):
            blocks.append({'m': [x], 'off': [0.0], 's': desired[x], 'n': 1})
            while len(blocks) > 1:
                a, c = blocks[-2], blocks[-1]
                a_end = a['s'] / a['n'] + a['off'][-1] + csize(a['m'][-1]) / 2.0
                c_start = c['s'] / c['n'] - csize(c['m'][0]) / 2.0
                g = gap_between(a['m'][-1], c['m'][0])
                if a_end + g <= c_start + 1e-6:
                    break
                shift = a['off'][-1] + csize(a['m'][-1]) / 2.0 + g + csize(c['m'][0]) / 2.0
                for y, o in zip(c['m'], c['off']):
                    a['m'].append(y)
                    a['off'].append(shift + o)
                a['s'] += c['s'] - shift * c['n']
                a['n'] += c['n']
                blocks.pop()
        for b in blocks:
            base = b['s'] / b['n']
            for y, o in zip(b['m'], b['off']):
                cross[y] = base + o
    for it in range(10):
        rng = range(1, nranks) if it % 2 == 0 else range(nranks - 2, -1, -1)
        nb = up if it % 2 == 0 else down
        for r in rng:
            desired = {}
            for x in layers[r]:
                ns = [cross[y] for y in nb[x]]
                desired[x] = (sorted(ns)[len(ns) // 2] if len(ns) % 2 else sum(sorted(ns)[len(ns) // 2 - 1:len(ns) // 2 + 1]) / 2.0) if ns else cross[x]
            place(layers[r], desired)
    for r in range(1, nranks):                       # long edges: keep each run of dummies on one line
        desired = dict((x, cross[up[x][0]] if x in dummies and up[x] else cross[x]) for x in layers[r])
        place(layers[r], desired)
    m['layers'] = layers
    # geometry in screen space (before the margin shift)
    geo = {}
    for r, layer in enumerate(layers):
        for x in layer:
            mc, cc = main_c[r], cross[x]
            cx, cy = (cc, mc) if tb else (mc, cc)
            w, h = (csize(x), msize(x)) if tb else (msize(x), csize(x))
            geo[x] = (cx, cy, w, h)
    m['rank'], m['geo'], m['dummies'] = rank, geo, dummies
    m['main_c'], m['lay_size'], m['gap_after'] = main_c, lay_size, gap_after
    route_edges(m, chains)


def to_xy(tb, main, cross):
    return (cross, main) if tb else (main, cross)


def route_edges(m, chains):
    tb = m['direction'] == 'TB'
    geo, rank, nodes = m['geo'], m['rank'], dict((n['id'], n) for n in m['nodes'])

    def mc(x):          # (main center, cross center, main half, cross half)
        cx, cy, w, h = geo[x]
        return (cy, cx, h / 2.0, w / 2.0) if tb else (cx, cy, w / 2.0, h / 2.0)
    edges = m['edges']
    # ports on the leaving / entering side of each node, spread in the order of the other end
    out_side, in_side = {}, {}
    for e in edges:
        if e['route'] == 'down':
            ch = chains[e['i']]
            out_side.setdefault(e['from'], []).append((mc(ch[1])[1], e['i']))
            in_side.setdefault(e['to'], []).append((mc(ch[-2])[1], e['i']))
    port_out, port_in, side_exit = {}, {}, {}
    for table, ports in ((out_side, port_out), (in_side, port_in)):
        for nid, lst in table.items():
            lst.sort()
            _, c0, _, ch = mc(nid)
            shape = nodes[nid]['shape']
            if shape in POINT_SHAPES or shape == 'decision':
                if table is out_side and shape == 'decision' and len(lst) > 1:
                    # nearest target leaves from the tip, others from the side tips facing them
                    nearest = min(lst, key=lambda t: abs(t[0] - c0))
                    for c, i in lst:
                        if i == nearest[1]:
                            ports[i] = c0
                        else:
                            side_exit[i] = 1 if c > c0 else -1
                            ports[i] = c0
                else:
                    for c, i in lst:
                        ports[i] = c0
                continue
            n = len(lst)
            span = min(2 * ch * 0.7, (n - 1) * 24.0) if n > 1 else 0.0
            for k, (c, i) in enumerate(lst):
                ports[i] = c0 - span / 2.0 + (span * k / (n - 1) if n > 1 else 0.0)
    # channels: for each gap, the cross runs get their own main position
    runs = {}
    plan = {}
    for e in edges:
        if e['route'] != 'down':
            continue
        ch = chains[e['i']]
        crossp = [port_out[e['i']]] + [mc(x)[1] for x in ch[1:-1]] + [port_in[e['i']]]
        plan[e['i']] = crossp
        for k in range(len(ch) - 1):
            a, b = crossp[k], crossp[k + 1]
            if k == 0 and e['i'] in side_exit:
                continue
            if abs(a - b) > 0.5:
                runs.setdefault(rank[ch[k]], []).append((a, b, e['i'], k))
    chan = {}
    for r, lst in runs.items():
        start = m['main_c'][r] + m['lay_size'][r] / 2.0
        gap = m['gap_after'][r]
        lo, hi = start + gap * 0.3, start + gap * 0.7
        if m['groups']:                              # keep clear of the group frames on both sides
            lo = start + GROUP_PAD + 14
            hi = start + gap - GROUP_PAD - (GROUP_TITLE if tb else 0) - 14
        # runs going right are stacked from the top, runs going left from the bottom: fewer crossings
        lst.sort(key=lambda t: (t[1] < t[0], t[0] if t[1] > t[0] else -t[0]))
        n = len(lst)
        for k, (_, _, i, seg) in enumerate(lst):
            chan[(i, seg)] = (lo + hi) / 2.0 if n == 1 else lo + (hi - lo) * k / (n - 1)
    lanes = {'back': 0}
    for e in edges:
        pts = []
        if e['route'] == 'down':
            ch, crossp = chains[e['i']], plan[e['i']]
            sm, sc, smh, sch = mc(e['from'])
            if e['i'] in side_exit:
                side = side_exit[e['i']]
                nxt = crossp[1]
                pts.append((sm, sc + side * sch))
                if (nxt - sc) * side <= sch + 12:      # target almost below: step out, down, then across
                    outer = sc + side * (sch + 20)
                    r0 = rank[e['from']]
                    cm = m['main_c'][r0] + m['lay_size'][r0] / 2.0 + m['gap_after'][r0] * 0.5
                    pts += [(sm, outer), (cm, outer), (cm, nxt)]
                else:
                    pts.append((sm, nxt))
                main_next = mc(ch[1])[0] - mc(ch[1])[2]
                if len(ch) == 2:
                    pts.append((main_next, nxt))
                else:
                    pts.append((mc(ch[1])[0], nxt))
                start_k = 1
            else:
                pts.append((sm + smh, crossp[0]))
                start_k = 0
            for k in range(start_k, len(ch) - 1):
                a, b = crossp[k], crossp[k + 1]
                if k > start_k or e['i'] in side_exit:
                    pts.append((mc(ch[k])[0] + mc(ch[k])[2], a))
                if abs(a - b) > 0.5:
                    cm = chan[(e['i'], k)]
                    pts.append((cm, a))
                    pts.append((cm, b))
            tm, tc, tmh, tch = mc(e['to'])
            pts.append((tm - tmh, crossp[-1]))
        elif e['route'] == 'back':
            sm, sc, smh, sch = mc(e['from'])
            tm, tc, tmh, tch = mc(e['to'])
            lo_r, hi_r = sorted((rank[e['from']], rank[e['to']]))
            d = e['side']
            ext = [mc(x)[1] + d * mc(x)[3] for r in range(lo_r, hi_r + 1) for x in m['layers'][r]]
            far = max(ext) if d > 0 else min(ext)
            lane = far + d * (36 + 22 * lanes['back'])
            lanes['back'] += 1
            pts = [(sm, sc + d * sch), (sm, lane), (tm, lane), (tm, tc + d * tch)]
        elif e['route'] == 'self':
            sm, sc, smh, sch = mc(e['from'])
            d = e['side']
            pts = [(sm - 10, sc + d * sch), (sm - 10, sc + d * (sch + 30)), (sm + 10, sc + d * (sch + 30)),
                   (sm + 10, sc + d * sch)]
        else:   # same layer (block groups): straight when neighbours, else around the far main side
            sm, sc, smh, sch = mc(e['from'])
            tm, tc, tmh, tch = mc(e['to'])
            layer = m['layers'][rank[e['from']]]
            if abs(layer.index(e['from']) - layer.index(e['to'])) == 1:
                d = 1 if tc > sc else -1
                pts = [(sm, sc + d * sch), (tm, tc - d * tch)]
            else:
                out = max(sm + smh, tm + tmh) + 22
                pts = [(sm + smh, sc), (out, sc), (out, tc), (tm + tmh, tc)]
        e['points'] = simplify([to_xy(tb, a, b) for a, b in pts])


def simplify(pts):
    out = []
    for p in pts:
        p = (round(p[0], 1), round(p[1], 1))
        if out and abs(out[-1][0] - p[0]) < 0.5 and abs(out[-1][1] - p[1]) < 0.5:
            continue
        out.append(p)
    k = 1
    while k < len(out) - 1:
        a, b, c = out[k - 1], out[k], out[k + 1]
        if (abs(a[0] - b[0]) < 0.5 and abs(b[0] - c[0]) < 0.5) or (abs(a[1] - b[1]) < 0.5 and abs(b[1] - c[1]) < 0.5):
            out.pop(k)
        else:
            k += 1
    return out


# ------------------------------------------------------------------------------------------------ labels
def label_box(e):
    w = max(text_w(l, FONT_EDGE) for l in e['lines']) + 10
    h = len(e['lines']) * FONT_EDGE * LH + 4
    return w, h


def place_labels(m, boxes):
    """Pick for each edge label the first spot that hits no node, label or other edge."""
    placed = []
    for e in m['edges']:
        if not e['lines'] or e.get('kind') == 'note':
            continue
        w, h = label_box(e)
        pts = e['points']
        segs = sorted(range(len(pts) - 1), key=lambda k: -seg_len(pts[k], pts[k + 1]))
        segs = [k for k in range(len(pts) - 1)] if e['route'] == 'down' else segs
        best, best_hits = None, None
        for k in segs:
            (x1, y1), (x2, y2) = pts[k], pts[k + 1]
            if seg_len(pts[k], pts[k + 1]) < 16:
                continue
            for t in (0.5, 0.3, 0.7):
                x, y = x1 + (x2 - x1) * t, y1 + (y2 - y1) * t
                if abs(x1 - x2) < 0.5:     # vertical: beside the line
                    cands = [(x + 6, y - h / 2), (x - 6 - w, y - h / 2)]
                else:                      # horizontal: above or below the line
                    cands = [(x - w / 2, y - 4 - h), (x - w / 2, y + 4)]
                for bx, by in cands:
                    box = (bx, by, w, h)
                    hits = sum(1 for nb in boxes if overlap(box, nb[1], 3))
                    hits += sum(1 for pb in placed if overlap(box, pb, 3))
                    hits += sum(1 for o in m['edges'] if o is not e and box_hits_path(box, o['points']))
                    if best_hits is None or hits < best_hits:
                        best, best_hits = box, hits
                    if hits == 0:
                        break
                if best_hits == 0:
                    break
            if best_hits == 0:
                break
        if best is None:
            x, y = pts[0]
            best = (x + 6, y, w, h)
        e['label_box'] = best
        placed.append(best)


def seg_len(a, b):
    return abs(a[0] - b[0]) + abs(a[1] - b[1])


def overlap(a, b, margin=0):
    return (a[0] < b[0] + b[2] + margin and b[0] < a[0] + a[2] + margin and
            a[1] < b[1] + b[3] + margin and b[1] < a[1] + a[3] + margin)


def seg_hits_box(p, q, box, shrink=2.0):
    x, y, w, h = box[0] + shrink, box[1] + shrink, box[2] - 2 * shrink, box[3] - 2 * shrink
    if w <= 0 or h <= 0:
        return False
    if abs(p[0] - q[0]) < 0.5:
        lo, hi = sorted((p[1], q[1]))
        return x < p[0] < x + w and lo < y + h and hi > y
    lo, hi = sorted((p[0], q[0]))
    return y < p[1] < y + h and lo < x + w and hi > x


def box_hits_path(box, pts):
    return any(seg_hits_box(pts[k], pts[k + 1], box, 0) for k in range(len(pts) - 1))


# ------------------------------------------------------------------------------------------------ sequence layout
def sequence_layout(m):
    parts = m['nodes']
    idx = dict((n['id'], k) for k, n in enumerate(parts))
    gaps = [max(parts[k]['w'] / 2.0 + parts[k + 1]['w'] / 2.0 + 48, 150) for k in range(len(parts) - 1)]
    for e in m['edges']:
        if e['kind'] == 'note':
            continue
        a, b = sorted((idx[e['from']], idx[e['to']]))
        lw = max([text_w(l, FONT_EDGE) for l in e['lines']] or [0])
        if a == b:
            if a < len(gaps):
                gaps[a] = max(gaps[a], lw + 70)
            continue
        need = lw + 40
        have = sum(gaps[a:b])
        if have < need:
            for k in range(a, b):
                gaps[k] += (need - have) / (b - a)
    xs, at = [], MARGIN + parts[0]['w'] / 2.0
    for k in range(len(parts)):
        xs.append(at)
        if k < len(gaps):
            at += gaps[k]
    top = MARGIN + (FONT_TITLE * LH + 12 if m['title'] else 0)
    head_h = max(n['h'] for n in parts)
    geo = {}
    for k, n in enumerate(parts):
        geo[n['id']] = (xs[k], top + head_h / 2.0, n['w'], head_h)
    y = top + head_h + 36
    for e in m['edges']:
        a, b = idx[e['from']], idx[e['to']]
        lh = len(e['lines']) * FONT_EDGE * LH
        if e['kind'] == 'note':
            lo, hi = sorted((a, b))
            w = max(text_w(l, FONT_EDGE) for l in e['lines']) + 20
            x0 = xs[lo] - (w / 2.0 if lo == hi else 30)
            x1 = xs[hi] + (w / 2.0 if lo == hi else 30)
            if x1 - x0 < w:
                x0, x1 = (x0 + x1) / 2.0 - w / 2.0, (x0 + x1) / 2.0 + w / 2.0
            e['note_box'] = (x0, y, x1 - x0, lh + 12)
            e['points'] = []
            y += lh + 12 + 24
        elif a == b:
            y += lh + 6
            e['points'] = [(xs[a], y), (xs[a] + 34, y), (xs[a] + 34, y + 22), (xs[a], y + 22)]
            e['label_box'] = (xs[a] + 40, y - lh / 2.0 + 4, max(text_w(l, FONT_EDGE) for l in e['lines']) + 8, lh) \
                if e['lines'] else None
            y += 22 + 26
        else:
            y += lh + 6
            e['points'] = [(xs[a], y), (xs[b], y)]
            if e['lines']:
                w = max(text_w(l, FONT_EDGE) for l in e['lines']) + 8
                e['label_box'] = ((xs[a] + xs[b]) / 2.0 - w / 2.0, y - lh - 4, w, lh)
            y += 30
    m['geo'], m['seq_bottom'] = geo, y + 8
    m['crossings'] = 0


# ------------------------------------------------------------------------------------------------ frame + checks
def frame(m):
    """Shift everything so the drawing starts at the margin; title above. Sets m['W'], m['H']."""
    boxes = []
    for nid, (cx, cy, w, h) in m['geo'].items():
        if nid in m.get('dummies', {}):
            continue
        boxes.append((cx - w / 2.0, cy - h / 2.0, w, h))
    for e in m['edges']:
        if e.get('label_box'):
            boxes.append(e['label_box'])
        if e.get('note_box'):
            boxes.append(e['note_box'])
        for x, y in e.get('points', []):
            boxes.append((x, y, 0, 0))
    gboxes = group_boxes(m)
    boxes.extend(gboxes.values())
    minx = min(b[0] for b in boxes)
    miny = min(b[1] for b in boxes)
    top = MARGIN + (FONT_TITLE * LH + 12 if m['title'] else 0)
    dx = MARGIN - minx
    dy = (top - miny) if m['type'] != 'sequence' else 0.0
    shift_all(m, dx, dy)
    boxes = [(b[0] + dx, b[1] + dy, b[2], b[3]) for b in boxes]
    m['W'] = round(max(b[0] + b[2] for b in boxes) + MARGIN)
    bottom = max(b[1] + b[3] for b in boxes)
    if m['type'] == 'sequence':
        bottom = max(bottom, m['seq_bottom'])
    if m['title']:
        m['W'] = max(m['W'], round(text_w(m['title'], FONT_TITLE) + 2 * MARGIN))
    if m['note']:
        bottom += 12 + FONT_EDGE * LH
        m['W'] = max(m['W'], round(text_w(m['note'], FONT_EDGE) + 2 * MARGIN))
    m['H'] = round(bottom + MARGIN)


def shift_all(m, dx, dy):
    m['geo'] = dict((k, (cx + dx, cy + dy, w, h)) for k, (cx, cy, w, h) in m['geo'].items())
    for e in m['edges']:
        e['points'] = [(x + dx, y + dy) for x, y in e.get('points', [])]
        for key in ('label_box', 'note_box'):
            if e.get(key):
                b = e[key]
                e[key] = (b[0] + dx, b[1] + dy, b[2], b[3])
    if m['type'] == 'sequence':
        m['seq_bottom'] += dy


def group_boxes(m):
    out = {}
    for g in m['groups']:
        members = [m['geo'][n['id']] for n in m['nodes'] if n['group'] == g['id']]
        if not members:
            continue
        x0 = min(cx - w / 2.0 for cx, cy, w, h in members) - GROUP_PAD
        y0 = min(cy - h / 2.0 for cx, cy, w, h in members) - GROUP_PAD - GROUP_TITLE
        x1 = max(cx + w / 2.0 for cx, cy, w, h in members) + GROUP_PAD
        y1 = max(cy + h / 2.0 for cx, cy, w, h in members) + GROUP_PAD
        x1 = max(x1, x0 + text_w(g['label'], FONT_EDGE + 1) + 2 * 10)
        out[g['id']] = (x0, y0, x1 - x0, y1 - y0)
    return out


def node_box(m, nid):
    cx, cy, w, h = m['geo'][nid]
    return (cx - w / 2.0, cy - h / 2.0, w, h)


def reorder_fix(m, nid):
    other = 'LR' if m['direction'] == 'TB' else 'TB'
    if m['order'] == 'input' or m['groups']:
        return ('move "%s" before or after its neighbours in "nodes" (the layout keeps that order in each layer), '
                'or set "direction": "%s", or split the diagram.' % (nid, other))
    return ('remove the cause by hand: set "order": "input" and list "%s" before or after its neighbours in "nodes", '
            'or set "direction": "%s", or split the diagram.' % (nid, other))


def check_layout(m):
    problems, warnings = [], []
    real = [n['id'] for n in m['nodes']]
    boxes = dict((nid, node_box(m, nid)) for nid in real)
    for i in range(len(real)):
        for j in range(i + 1, len(real)):
            if overlap(boxes[real[i]], boxes[real[j]], 4):
                problems.append(Problem('L01', 'nodes "%s" and "%s"' % (real[i], real[j]), 'the nodes overlap.',
                                        reorder_fix(m, real[j])))
    gb = group_boxes(m)
    for gid, box in gb.items():
        for n in m['nodes']:
            if n['group'] != gid and overlap(box, boxes[n['id']], 0):
                problems.append(Problem('L01', 'group "%s"' % gid, 'node "%s" of another group lies inside it.' % n['id'],
                                        'list the nodes of each group together, or put the node in this group.'))
    for e in m['edges']:
        pts = e.get('points', [])
        name = 'edge %s->%s' % (e['from'], e['to'])
        for k in range(len(pts) - 1):
            for nid in real:
                if nid in (e['from'], e['to']) and m['type'] == 'sequence':
                    continue
                own = (nid == e['from'] and k == 0) or (nid == e['to'] and k == len(pts) - 2)
                if own:
                    continue
                if m['type'] != 'sequence' and seg_hits_box(pts[k], pts[k + 1], boxes[nid]):
                    problems.append(Problem('L02', name, 'the edge runs over node "%s".' % nid, reorder_fix(m, nid)))
                    break
        lb = e.get('label_box')
        if lb:
            for nid in real:
                if overlap(lb, boxes[nid], 1):
                    problems.append(Problem('L03', name, 'the edge label overlaps node "%s".' % nid,
                                            'shorten the edge label to 1-3 words, or move the detail into "items".'))
                    break
    labels = [(e, e.get('label_box') or e.get('note_box')) for e in m['edges']]
    labels = [(e, b) for e, b in labels if b]
    for i in range(len(labels)):
        for j in range(i + 1, len(labels)):
            if overlap(labels[i][1], labels[j][1], 1):
                a, b = labels[i][0], labels[j][0]
                problems.append(Problem('L03', 'edges %s->%s and %s->%s' % (a['from'], a['to'], b['from'], b['to']),
                                        'the two labels overlap.', 'shorten one label, or drop a label the reader '
                                        'does not need.'))
    if m['type'] != 'sequence':
        segs = []
        for e in m['edges']:
            pts = e['points']
            for k in range(len(pts) - 1):
                segs.append((e, pts[k], pts[k + 1]))
        seen = set()
        for i in range(len(segs)):
            for j in range(i + 1, len(segs)):
                e1, p1, q1 = segs[i]
                e2, p2, q2 = segs[j]
                if e1 is e2 or e1['from'] == e2['from'] or e1['to'] == e2['to']:
                    continue
                if shared_run(p1, q1, p2, q2) > 12 and (e1['i'], e2['i']) not in seen:
                    seen.add((e1['i'], e2['i']))
                    problems.append(Problem('L05', 'edges %s->%s and %s->%s' % (e1['from'], e1['to'], e2['from'], e2['to']),
                                            'the two edges run on the same line.', reorder_fix(m, e2['to'])))
    if m.get('crossings', 0) > 2:
        warnings.append(Problem('W01', 'layout', '%d edge crossings.' % m['crossings'],
                                'try "direction": "%s", or split the diagram.' % ('LR' if m['direction'] == 'TB' else 'TB')))
    if m['W'] > 1800 or m['H'] > 2400:
        warnings.append(Problem('W02', 'size', 'the drawing is %d x %d px; it will be small on a page.' % (m['W'], m['H']),
                                'try "direction": "%s", or split the diagram.' % ('TB' if m['W'] > 1800 else 'LR')))
    return problems, warnings


def shared_run(p1, q1, p2, q2):
    if abs(p1[0] - q1[0]) < 0.5 and abs(p2[0] - q2[0]) < 0.5 and abs(p1[0] - p2[0]) < 2:
        a = sorted((p1[1], q1[1]))
        b = sorted((p2[1], q2[1]))
    elif abs(p1[1] - q1[1]) < 0.5 and abs(p2[1] - q2[1]) < 0.5 and abs(p1[1] - p2[1]) < 2:
        a = sorted((p1[0], q1[0]))
        b = sorted((p2[0], q2[0]))
    else:
        return 0
    return min(a[1], b[1]) - max(a[0], b[0])


def build(spec):
    """(model or None, problems, warnings)."""
    m, problems = validate(spec)
    if problems:
        return None, problems, []
    for n in m['nodes']:
        size_node(n)
    if m['type'] == 'sequence':
        sequence_layout(m)
        m['dummies'] = {}
        m['groups'] = []
    else:
        layered(m)
        boxes = [(nid, node_box(m, nid)) for nid in (n['id'] for n in m['nodes'])]
        place_labels(m, boxes)
    frame(m)
    problems, warnings = check_layout(m)
    if m['type'] == 'state' and any(e['style'] == 'dashed' for e in m['edges']):
        warnings.append(Problem('W03', 'mermaid', 'Mermaid state diagrams have no dashed edge; .md / .mmd draw it solid.',
                                'none needed for .svg / .drawio.'))
    return m, problems, warnings


# ------------------------------------------------------------------------------------------------ SVG
def esc(s):
    return xml_escape(s, {'"': '&quot;'})


def svg_text(x, y, lines, size, anchor='middle', weight=None, fill=INK):
    out = []
    for k, l in enumerate(lines):
        attrs = 'x="%.1f" y="%.1f" font-size="%d" text-anchor="%s" fill="%s"' % (x, y + k * size * LH, size, anchor, fill)
        if weight:
            attrs += ' font-weight="%s"' % weight
        out.append('<text %s>%s</text>' % (attrs, esc(l)))
    return out


def node_svg(n, geo):
    cx, cy, w, h = geo
    x, y = cx - w / 2.0, cy - h / 2.0
    fill, stroke = STYLE[n['shape']]
    ink = INK
    if n.get('tone'):
        fill, stroke, ink = TONES[n['tone']]
    s = n['shape']
    out = []
    a = 'fill="%s" stroke="%s" stroke-width="1.4"' % (fill, stroke)
    if s == 'initial':
        return ['<circle cx="%.1f" cy="%.1f" r="%.1f" %s/>' % (cx, cy, w / 2.0, a)]
    if s == 'final':
        return ['<circle cx="%.1f" cy="%.1f" r="%.1f" %s/>' % (cx, cy, w / 2.0, a),
                '<circle cx="%.1f" cy="%.1f" r="%.1f" fill="%s"/>' % (cx, cy, w / 2.0 - 5, INK)]
    if s in ('decision', 'choice'):
        out.append('<polygon points="%.1f,%.1f %.1f,%.1f %.1f,%.1f %.1f,%.1f" %s/>'
                   % (cx, y, x + w, cy, cx, y + h, x, cy, a))
    elif s in ('start', 'end'):
        out.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="%.1f" %s/>' % (x, y, w, h, h / 2.0, a))
    elif s == 'io':
        k = 14
        out.append('<polygon points="%.1f,%.1f %.1f,%.1f %.1f,%.1f %.1f,%.1f" %s/>'
                   % (x + k, y, x + w, y, x + w - k, y + h, x, y + h, a))
    elif s == 'store':
        ry = 8
        out.append('<path d="M%.1f,%.1f a%.1f,%d 0 0,0 %.1f,0 v%.1f a%.1f,%d 0 0,1 %.1f,0 z" %s/>'
                   % (x, y + ry, w / 2.0, ry, w, h - 2 * ry, w / 2.0, ry, -w, a))
        out.append('<path d="M%.1f,%.1f a%.1f,%d 0 0,0 %.1f,0" fill="none" stroke="%s" stroke-width="1.4"/>'
                   % (x, y + ry, w / 2.0, ry, w, stroke))
    elif s == 'external':
        out.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="6" %s stroke-dasharray="6 4"/>' % (x, y, w, h, a))
    else:
        out.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="8" %s/>' % (x, y, w, h, a))
    if s == 'choice':
        return out
    lines, items = n['lines'], ['• ' + i for i in n['items']]
    total = len(lines) * FONT * LH + ((8 + len(items) * FONT_ITEM * LH) if items else 0)
    top = cy - total / 2.0 + (8 if s == 'store' else 0)
    out += svg_text(cx, top + FONT * 1.05, lines, FONT, weight='600' if items else None, fill=ink)
    if items:
        iy = top + len(lines) * FONT * LH + 8
        out.append('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="%s" stroke-width="0.8"/>'
                   % (x + 10, iy - 4, x + w - 10, iy - 4, stroke))
        out += svg_text(x + PAD_X, iy + FONT_ITEM * 1.05, items, FONT_ITEM, anchor='start', fill=ink)
    return out


def render_svg(m):
    W, H = m['W'], m['H']
    desc = '%s diagram: %d nodes, %d edges' % (m['type'], len(m['nodes']), len(m['edges']))
    out = ['<?xml version="1.0" encoding="UTF-8"?>',
           '<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="0 0 %d %d" role="img" '
           'aria-labelledby="dt dd" font-family="%s" xml:lang="%s">' % (W, H, W, H, FONTS[m['lang']], m['lang']),
           '<title id="dt">%s</title>' % esc(m['title'] or desc), '<desc id="dd">%s</desc>' % esc(desc),
           '<defs><marker id="ah" viewBox="0 0 10 10" refX="9.5" refY="5" markerWidth="9" markerHeight="9" '
           'orient="auto"><path d="M0,0 L10,5 L0,10 z" fill="%s"/></marker>' % LINE,
           '<marker id="ao" viewBox="0 0 10 10" refX="9.5" refY="5" markerWidth="9" markerHeight="9" orient="auto">'
           '<path d="M0,0 L10,5 L0,10" fill="none" stroke="%s" stroke-width="1.5"/></marker></defs>' % LINE,
           '<rect width="100%" height="100%" fill="#FFFFFF"/>']
    if m['title']:
        out += svg_text(MARGIN, MARGIN + FONT_TITLE, [m['title']], FONT_TITLE, anchor='start', weight='600')
    for gid, (x, y, w, h) in group_boxes(m).items():
        label = [g['label'] for g in m['groups'] if g['id'] == gid][0]
        out.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" rx="10" fill="#F7F8FA" stroke="#A0AEC0" '
                   'stroke-width="1.2" stroke-dasharray="5 4"/>' % (x, y, w, h))
        out += svg_text(x + 12, y + 18, [label], FONT_EDGE + 1, anchor='start', weight='600', fill=MUTED)
    if m['type'] == 'sequence':
        for n in m['nodes']:
            cx, cy, w, h = m['geo'][n['id']]
            out.append('<line x1="%.1f" y1="%.1f" x2="%.1f" y2="%.1f" stroke="%s" stroke-width="1" stroke-dasharray="4 4"/>'
                       % (cx, cy + h / 2.0, cx, m['seq_bottom'], MUTED))
    for e in m['edges']:
        if e.get('note_box'):
            x, y, w, h = e['note_box']
            out.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" fill="%s" stroke="%s" stroke-width="1"/>'
                       % (x, y, w, h, STYLE['note'][0], STYLE['note'][1]))
            out += svg_text(x + w / 2.0, y + 6 + FONT_EDGE, e['lines'], FONT_EDGE)
            continue
        pts = e['points']
        dash = ' stroke-dasharray="6 4"' if e['style'] == 'dashed' else ''
        marker = 'ao' if e.get('kind') == 'reply' else 'ah'
        out.append('<polyline points="%s" fill="none" stroke="%s" stroke-width="1.6" stroke-linejoin="round"%s '
                   'marker-end="url(#%s)"/>' % (' '.join('%.1f,%.1f' % p for p in pts), LINE, dash, marker))
    for n in m['nodes']:
        out += node_svg(n, m['geo'][n['id']])
    for e in m['edges']:
        b = e.get('label_box')
        if b and e['lines']:
            x, y, w, h = b
            out.append('<rect x="%.1f" y="%.1f" width="%.1f" height="%.1f" fill="#FFFFFF" fill-opacity="0.92"/>' % b)
            out += svg_text(x + w / 2.0, y + 2 + FONT_EDGE, e['lines'], FONT_EDGE, fill=INK)
    if m['note']:
        out += svg_text(MARGIN, H - MARGIN, [m['note']], FONT_EDGE, anchor='start', fill=MUTED)
    out.append('</svg>')
    return '\n'.join(out) + '\n'


# ------------------------------------------------------------------------------------------------ draw.io
DRAWIO_SHAPE = {
    'process': 'rounded=1;arcSize=12;', 'box': 'rounded=1;arcSize=12;', 'state': 'rounded=1;arcSize=20;',
    'participant': 'rounded=1;arcSize=12;', 'start': 'rounded=1;arcSize=50;', 'end': 'rounded=1;arcSize=50;',
    'decision': 'rhombus;', 'choice': 'rhombus;', 'io': 'shape=parallelogram;perimeter=parallelogramPerimeter;size=0.1;',
    'store': 'shape=cylinder3;boundedLbl=1;size=8;', 'external': 'rounded=1;arcSize=8;dashed=1;',
    'initial': 'ellipse;', 'final': 'ellipse;shape=doubleEllipse;',
}


def drawio_label(n):
    if not n['items']:
        return esc(n['label'])
    inner = '<b>%s</b><hr><div style="text-align:left">%s</div>' % (
        esc(n['label']), '<br>'.join('• ' + esc(i) for i in n['items']))
    return esc(inner)


def render_drawio(m):
    font = FONTS[m['lang']].split(',')[0]
    cells = ['<mxCell id="0"/>', '<mxCell id="1" parent="0"/>']

    def geom(x, y, w, h):
        return '<mxGeometry x="%.1f" y="%.1f" width="%.1f" height="%.1f" as="geometry"/>' % (x, y, w, h)
    if m['title']:
        cells.append('<mxCell id="title" value="%s" style="text;html=1;align=left;verticalAlign=middle;fontStyle=1;'
                     'fontSize=%d;fontFamily=%s;" vertex="1" parent="1">%s</mxCell>'
                     % (esc(m['title']), FONT_TITLE, font, geom(MARGIN, MARGIN, max(200, text_w(m['title'], FONT_TITLE) + 20), 28)))
    for gid, (x, y, w, h) in group_boxes(m).items():
        label = [g['label'] for g in m['groups'] if g['id'] == gid][0]
        cells.append('<mxCell id="g_%s" value="%s" style="rounded=1;arcSize=4;dashed=1;fillColor=#F7F8FA;strokeColor=#A0AEC0;'
                     'verticalAlign=top;align=left;spacingLeft=10;fontStyle=1;fontColor=#718096;fontSize=13;fontFamily=%s;'
                     'html=1;" vertex="1" parent="1">%s</mxCell>' % (gid, esc(label), font, geom(x, y, w, h)))
    for n in m['nodes']:
        cx, cy, w, h = m['geo'][n['id']]
        fill, stroke = STYLE[n['shape']]
        ink = INK
        if n.get('tone'):
            fill, stroke, ink = TONES[n['tone']]
        style = '%swhiteSpace=wrap;html=1;fillColor=%s;strokeColor=%s;fontFamily=%s;fontSize=%d;fontColor=%s;' % (
            DRAWIO_SHAPE[n['shape']], fill, stroke, font, FONT, ink)
        cells.append('<mxCell id="n_%s" value="%s" style="%s" vertex="1" parent="1">%s</mxCell>'
                     % (n['id'], drawio_label(n), style, geom(cx - w / 2.0, cy - h / 2.0, w, h)))
    if m['type'] == 'sequence':
        for n in m['nodes']:
            cx, cy, w, h = m['geo'][n['id']]
            cells.append('<mxCell id="life_%s" style="endArrow=none;dashed=1;html=1;strokeColor=%s;" edge="1" parent="1">'
                         '<mxGeometry relative="1" as="geometry"><mxPoint x="%.1f" y="%.1f" as="sourcePoint"/>'
                         '<mxPoint x="%.1f" y="%.1f" as="targetPoint"/></mxGeometry></mxCell>'
                         % (n['id'], MUTED, cx, cy + h / 2.0, cx, m['seq_bottom']))
    for k, e in enumerate(m['edges']):
        if e.get('note_box'):
            x, y, w, h = e['note_box']
            cells.append('<mxCell id="note_%d" value="%s" style="shape=note;size=10;whiteSpace=wrap;html=1;fillColor=%s;'
                         'strokeColor=%s;fontFamily=%s;fontSize=%d;" vertex="1" parent="1">%s</mxCell>'
                         % (k, esc(e['label']), STYLE['note'][0], STYLE['note'][1], font, FONT_EDGE, geom(x, y, w, h)))
            continue
        pts = e['points']
        style = ('edgeStyle=orthogonalEdgeStyle;rounded=0;html=1;strokeColor=%s;strokeWidth=1.6;fontFamily=%s;fontSize=%d;'
                 'labelBackgroundColor=#FFFFFF;endArrow=%s;endFill=%d;%s'
                 % (LINE, font, FONT_EDGE, 'open' if e.get('kind') == 'reply' else 'block',
                    0 if e.get('kind') == 'reply' else 1, 'dashed=1;' if e['style'] == 'dashed' else ''))
        if m['type'] == 'sequence':
            style = style.replace('edgeStyle=orthogonalEdgeStyle;', '') + 'verticalAlign=bottom;'
            inner = ''.join('<mxPoint x="%.1f" y="%.1f"/>' % p for p in pts[1:-1])
            cells.append('<mxCell id="e%d" value="%s" style="%s" edge="1" parent="1"><mxGeometry relative="1" as="geometry">'
                         '<mxPoint x="%.1f" y="%.1f" as="sourcePoint"/><mxPoint x="%.1f" y="%.1f" as="targetPoint"/>%s'
                         '</mxGeometry></mxCell>' % (k, esc(e['label']), style, pts[0][0], pts[0][1], pts[-1][0], pts[-1][1],
                                                    ('<Array as="points">%s</Array>' % inner) if inner else ''))
            continue
        sx, sy, sw, sh = node_box(m, e['from'])
        tx, ty, tw, th = node_box(m, e['to'])
        style += 'exitX=%.3f;exitY=%.3f;exitDx=0;exitDy=0;entryX=%.3f;entryY=%.3f;entryDx=0;entryDy=0;' % (
            clamp01((pts[0][0] - sx) / sw), clamp01((pts[0][1] - sy) / sh),
            clamp01((pts[-1][0] - tx) / tw), clamp01((pts[-1][1] - ty) / th))
        inner = ''.join('<mxPoint x="%.1f" y="%.1f"/>' % p for p in pts[1:-1])
        cells.append('<mxCell id="e%d" value="%s" style="%s" edge="1" parent="1" source="n_%s" target="n_%s">'
                     '<mxGeometry relative="1" as="geometry">%s</mxGeometry></mxCell>'
                     % (k, esc(e['label']), style, e['from'], e['to'],
                        ('<Array as="points">%s</Array>' % inner) if inner else ''))
    if m['note']:
        cells.append('<mxCell id="note" value="%s" style="text;html=1;align=left;fontSize=%d;fontColor=%s;fontFamily=%s;" '
                     'vertex="1" parent="1">%s</mxCell>' % (esc(m['note']), FONT_EDGE, MUTED, font,
                                                            geom(MARGIN, m['H'] - MARGIN - 18, m['W'] - 2 * MARGIN, 22)))
    name = esc(m['title'] or m['type'])
    return ('<?xml version="1.0" encoding="UTF-8"?>\n<mxfile host="ai-skills diagram.py" type="device">\n'
            '<diagram id="d1" name="%s">\n<mxGraphModel grid="1" gridSize="10" guides="1" tooltips="1" connect="1" '
            'arrows="1" fold="1" page="1" pageScale="1" pageWidth="%d" pageHeight="%d" math="0" shadow="0">\n<root>\n%s\n'
            '</root>\n</mxGraphModel>\n</diagram>\n</mxfile>\n' % (name, m['W'], m['H'], '\n'.join(cells)))


def clamp01(v):
    return max(0.0, min(1.0, v))


# ------------------------------------------------------------------------------------------------ Mermaid
MM_ENTITY = {'&': '#amp;', '"': '#quot;', ';': '#59;', '<': '#lt;', '>': '#gt;', '#': '#35;'}


def mm_text(s):
    return ''.join(MM_ENTITY.get(c, c) for c in s)      # one pass: an entity made here is never escaped again


def mm_node_label(n):
    text = mm_text(n['label'])
    if n['items']:
        text += '<br/>' + '<br/>'.join('• ' + mm_text(i) for i in n['items'])
    return '"%s"' % text


MM_SHAPE = {'process': ('[', ']'), 'box': ('[', ']'), 'start': ('([', '])'), 'end': ('([', '])'),
            'decision': ('{', '}'), 'io': ('[/', '/]'), 'store': ('[(', ')]'), 'external': ('[', ']')}


def mm_tones(m):
    """classDef / class lines for the nodes that carry a tone (flow, block, state; a sequence diagram cannot colour a
    participant, so it has none)."""
    out = []
    for tone, (fill, stroke, text) in TONES.items():
        ids = [n['id'] for n in m['nodes'] if n.get('tone') == tone]
        if ids:
            out.append('    classDef tone_%s fill:%s,stroke:%s,color:%s' % (tone, fill, stroke, text))
            out.append('    class %s tone_%s' % (','.join(ids), tone))
    return out


def render_mermaid(m):
    out = []
    if m['title']:
        out += ['---', 'title: "%s"' % m['title'].replace('"', "'"), '---']
    kind = m['type']
    if kind in ('flow', 'block'):
        out.append('flowchart %s' % ('TD' if m['direction'] == 'TB' else 'LR'))

        def node_line(n, indent):
            o, c = MM_SHAPE[n['shape']]
            return '%s%s%s%s%s' % (indent, n['id'], o, mm_node_label(n), c)
        for g in m['groups']:
            out.append('    subgraph %s ["%s"]' % (g['id'], mm_text(g['label'])))
            out += [node_line(n, '        ') for n in m['nodes'] if n['group'] == g['id']]
            out.append('    end')
        out += [node_line(n, '    ') for n in m['nodes'] if not n['group']]
        for e in m['edges']:
            arrow = '-.->' if e['style'] == 'dashed' else '-->'
            lab = ('|"%s"|' % mm_text(e['label'])) if e['label'] else ''
            out.append('    %s %s%s %s' % (e['from'], arrow, lab, e['to']))
        ext = [n['id'] for n in m['nodes'] if n['shape'] == 'external']
        if ext:
            out.append('    classDef external stroke-dasharray: 5 4')
            out.append('    class %s external' % ','.join(ext))
        out += mm_tones(m)
    elif kind == 'state':
        out.append('stateDiagram-v2')
        if m['direction'] == 'LR':
            out.append('    direction LR')
        shapes = dict((n['id'], n['shape']) for n in m['nodes'])
        for n in m['nodes']:
            if n['shape'] == 'state':
                out.append('    state "%s" as %s' % (mm_text(n['label']), n['id']))
                out += ['    %s : %s' % (n['id'], '• ' + mm_text(i)) for i in n['items']]
            elif n['shape'] == 'choice':
                out.append('    state %s <<choice>>' % n['id'])
        out += mm_tones(m)
        for e in m['edges']:
            a = '[*]' if shapes[e['from']] == 'initial' else e['from']
            b = '[*]' if shapes[e['to']] == 'final' else e['to']
            out.append('    %s --> %s%s' % (a, b, (' : ' + mm_text(e['label'])) if e['label'] else ''))
    else:
        out.append('sequenceDiagram')
        for n in m['nodes']:
            word = 'participant'
            out.append('    %s %s as %s' % (word, n['id'], mm_text(n['label'])))
        for e in m['edges']:
            if e['kind'] == 'note':
                over = e['from'] if e['from'] == e['to'] else '%s,%s' % (e['from'], e['to'])
                out.append('    Note over %s: %s' % (over, mm_text(e['label'])))
            else:
                arrow = '-->>' if e['kind'] == 'reply' or e['style'] == 'dashed' else '->>'
                out.append('    %s%s%s: %s' % (e['from'], arrow, e['to'], mm_text(e['label']) or ' '))
    return '\n'.join(out) + '\n'


def render_md(m, spec_name):
    return ('<!-- diagram made by diagram.py from %s: change the spec and build again, not this block -->\n'
            '```mermaid\n%s```\n' % (spec_name, render_mermaid(m)))


# ------------------------------------------------------------------------------------------------ main
WRITERS = {'.svg': lambda m, s: render_svg(m), '.drawio': lambda m, s: render_drawio(m),
           '.mmd': lambda m, s: render_mermaid(m), '.md': render_md}


def summary(m, spec_path, problems, warnings, written, dry):
    lines = []
    if m is not None:
        head = '%s %s: %d nodes, %d edges, %d crossing(s), %d x %d px' % (
            'FAIL' if problems else 'OK', m['type'], len(m['nodes']), len(m['edges']), m.get('crossings', 0), m['W'], m['H'])
    else:
        head = 'FAIL spec %s' % spec_path
    if problems:
        head += ' - %d problem(s), nothing written' % len(problems)
    lines.append(head)
    for p in problems[:PROBLEM_LINES]:
        lines.append(p.line())
    if len(problems) > PROBLEM_LINES:
        lines.append('... %d more problem(s): python diagram.py "%s" --dry-run --json' % (len(problems) - PROBLEM_LINES, spec_path))
    for w in warnings[:5]:
        lines.append(w.line())
    for path in written:
        lines.append(('would write ' if dry else 'wrote ') + path)
    if not problems and m is not None:
        if any(p.endswith(('.md', '.mmd')) for p in written):
            lines.append('note: Mermaid is laid out by the Markdown viewer; the layout check covers .svg / .drawio only.')
        lines.append('check: layout has no overlap (text width is estimated; open the SVG once before handing it over).')
    return '\n'.join(lines[:SUMMARY_MAX_LINES])


def as_json(m, problems, warnings, written, dry):
    data = {'ok': not problems, 'dry_run': dry, 'written': [] if dry or problems else written,
            'would_write': written if dry and not problems else [],
            'problems': [p.as_dict() for p in problems], 'warnings': [w.as_dict() for w in warnings]}
    if m is not None:
        data.update({'type': m['type'], 'nodes': len(m['nodes']), 'edges': len(m['edges']),
                     'crossings': m.get('crossings', 0), 'size_px': [m['W'], m['H']]})
    text = json.dumps(data, ensure_ascii=False, indent=1)
    while len(text) > JSON_MAX_CHARS and data['problems']:
        data['problems'] = data['problems'][:len(data['problems']) // 2]
        data['truncated'] = True
        text = json.dumps(data, ensure_ascii=False, indent=1)
    return text


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('spec', nargs='?', help='the JSON spec file')
    ap.add_argument('--out', action='append', default=[], help='output file: .svg, .drawio, .md or .mmd (repeatable)')
    ap.add_argument('--dry-run', action='store_true', help='check and show what would be written; write nothing')
    ap.add_argument('--force', action='store_true', help='overwrite an existing output file')
    ap.add_argument('--json', action='store_true', help='print one JSON object instead of the summary')
    ap.add_argument('--example', choices=sorted(TYPES), help='print a small spec of this type and stop')
    args = ap.parse_args(argv)
    if args.example:
        print(json.dumps(EXAMPLES[args.example], ensure_ascii=False, indent=1))
        return 0
    if not args.spec:
        ap.print_usage(sys.stderr)
        print('diagram.py: give a spec file, or --example flow|block|sequence|state to start one', file=sys.stderr)
        return 2
    for path in args.out:
        ext = os.path.splitext(path)[1].lower()
        if ext not in WRITERS:
            print('diagram.py: --out %s: the name must end in .svg, .drawio, .md or .mmd' % path, file=sys.stderr)
            return 2
        if os.path.exists(path) and not args.force and not args.dry_run:
            print('diagram.py: %s exists; use another name, or --force to replace it' % path, file=sys.stderr)
            return 2
    try:
        spec, problems = load_spec(args.spec)
    except OSError as exc:
        print('diagram.py: cannot read %s (%s)' % (args.spec, exc.strerror or exc), file=sys.stderr)
        return 2
    m, warnings = None, []
    if not problems:
        m, problems, warnings = build(spec)
    dry = args.dry_run or not args.out
    written = list(args.out)
    if not problems and not dry:
        for path in args.out:
            text = WRITERS[os.path.splitext(path)[1].lower()](m, os.path.basename(args.spec))
            folder = os.path.dirname(os.path.abspath(path))
            if not os.path.isdir(folder):
                print('diagram.py: folder %s does not exist; create it first' % folder, file=sys.stderr)
                return 2
            with open(path, 'w', encoding='utf-8', newline='\n') as handle:
                handle.write(text)
    if args.json:
        print(as_json(m, problems, warnings, written, dry))
    else:
        print(summary(m, args.spec, problems, warnings, written if (dry or not problems) else [], dry))
    return 1 if problems else 0


if __name__ == '__main__':
    sys.exit(main())
