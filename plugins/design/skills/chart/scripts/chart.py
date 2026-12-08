# -*- coding: utf-8 -*-
"""chart.py - one chart from a CSV / Excel file: static SVG (default, standard library only) or a native Excel chart.

  python -I chart.py --data <file.csv|file.xlsx> [--sheet NAME] --type <bar|line|stacked|pie|kpi|gantt|compare>
                     --x COL --y COL[,COL...] [--target COL] [--start COL --end COL] --title "..."
                     --out <file.svg|file.xlsx> [--lang vi|ja|en] [--size word|ppt|excel|a4]
                     [--source "..."] [--unit h] [--horizontal] [--allow-gaps] [--many-slices] [--force]

Rules:
  - Every number comes from the given file. The tool never fills, smooths or invents a value: an empty or
    non-numeric cell stops it with the row number (--allow-gaps: an empty cell is left as a gap and the note says so).
  - Each chart carries a source note (file, sheet, columns, date made). --source replaces the default text.
  - .svg (default) -> drawn by svg_chart.py of the sibling report skill (report/ or design-report/). Types: bar, line, stacked, compare (clustered
    bars, two or more --y columns), kpi (line plus a dashed target line from the --target column). Standard library
    only; a .xlsx data file needs openpyxl to be read (without it: save the sheet as CSV UTF-8).
  - .xlsx -> native Excel chart, only when openpyxl is installed: sheet "Data" (the used columns, copied) + sheet
    "Chart" (chart + source note); every text part has an explicit font. All seven types, pie and gantt included.
    Without openpyxl the tool says so on its first line and writes the SVG instead (same name, .svg); pie and
    gantt have no SVG form: it stops with exit 3.
  - Fonts present on every Windows 10 / 11: Segoe UI (Latin, Vietnamese), Yu Gothic UI (Japanese).
  - Nothing is installed and nothing leaves the machine. PNG is not made (use the SVG, or print the report to PDF).
Exit 0 = written (a FALLBACK line says when the file is not the one asked for), 1 = input error (file, column,
value), 2 = usage, 3 = this type cannot be made on this machine (pie / gantt without openpyxl).
"""
import argparse
import csv
import datetime as dt
import importlib.util
import math
import os
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SKILLS = os.path.dirname(os.path.dirname(HERE))
# the sibling report skill: "report" in a plugin install, "design-report" in a folder install (.claude/skills/design-*)
SVG_CHART_CANDIDATES = [os.path.join(SKILLS, d, 'scripts', 'svg_chart.py') for d in ('report', 'design-report')]
LATIN, EAST = 'Segoe UI', 'Yu Gothic UI'
PALETTE = ['2A78D6', 'EB6834', '1C9E77', '7A5AC8', 'D4A017', '6E7471', 'C2185B', '0E6B66']
SIZES = {'word': (16.0, 9.0), 'ppt': (33.87, 19.05), 'excel': (15.0, 9.0), 'a4': (17.0, 11.0)}   # cm
SVG_TYPES = ('bar', 'line', 'stacked', 'compare', 'kpi')
WORDS = {
    'vi': {'source': 'Nguồn', 'made': 'tạo', 'gaps': 'ô trống không vẽ', 'days': 'ngày từ', 'pct': '% tính từ dữ liệu', 'cols': 'cột'},
    'ja': {'source': '出典', 'made': '作成', 'gaps': '空欄は描画なし', 'days': '日（起点', 'pct': '%はデータから計算', 'cols': '列'},
    'en': {'source': 'Source', 'made': 'made', 'gaps': 'empty cells not drawn', 'days': 'days from', 'pct': '% computed from the data', 'cols': 'columns'},
}
PIE_MAX = 6


class InputError(Exception):
    pass


# ------------------------------------------------------------------------------------------------ reading
ROWNO = []        # file row / line number of each data row (blank rows skipped), for error messages


def rowno(k):
    return ROWNO[k] if k < len(ROWNO) else k + 2


def read_table(path, sheet=None):
    """-> (header list, rows as lists of raw values, sheet name or None). Values as stored in the file.
    Completely blank rows are skipped (CSV and Excel alike); ROWNO keeps each data row's number in the file."""
    if not os.path.isfile(path):
        raise InputError('file not found: %s' % path)
    ext = os.path.splitext(path)[1].lower()
    if ext == '.csv':
        rows = None
        for enc in ('utf-8-sig', 'cp932'):              # UTF-8 (with / without BOM), then Japanese Excel's "CSV" (Shift-JIS)
            try:
                with open(path, encoding=enc, newline='') as f:
                    rd = csv.reader(f)
                    rows = [(rd.line_num, r) for r in rd]
                break
            except UnicodeDecodeError:
                continue
        if rows is None:
            raise InputError('%s is neither UTF-8 nor Shift-JIS (cp932): save it as "CSV UTF-8" and run again' % path)
        rows = [(n, r) for n, r in rows if any(c.strip() for c in r)]
        if not rows:
            raise InputError('%s is empty' % path)
        ROWNO[:] = [n for n, _ in rows[1:]]
        return [h.strip() for h in rows[0][1]], [r for _, r in rows[1:]], None
    if ext in ('.xlsx', '.xlsm'):
        try:
            import openpyxl
        except ImportError:
            raise InputError('%s is an Excel file and openpyxl is not installed here: save the sheet as CSV UTF-8 and use that file' % path)
        wb = openpyxl.load_workbook(path, read_only=True, data_only=True)
        name = sheet or wb.sheetnames[0]
        if name not in wb.sheetnames:
            raise InputError('sheet "%s" not in %s (sheets: %s)' % (name, path, ', '.join(wb.sheetnames)))
        rows = [(n, list(r)) for n, r in enumerate(wb[name].iter_rows(values_only=True), start=1)]
        rows = [(n, r) for n, r in rows if any(v not in (None, '') for v in r)]
        if not rows:
            raise InputError('sheet "%s" is empty' % name)
        ROWNO[:] = [n for n, _ in rows[1:]]
        return [str(h).strip() if h is not None else '' for h in rows[0][1]], [r for _, r in rows[1:]], name
    raise InputError('unsupported file type %s (use .csv or .xlsx)' % ext)


def column(header, rows, name):
    if name not in header:
        raise InputError('column "%s" not found (columns: %s)' % (name, ', '.join(header)))
    i = header.index(name)
    return [r[i] if i < len(r) else None for r in rows]


def numbers(values, name, allow_gaps):
    out = []
    for k, v in enumerate(values):
        n = rowno(k)                                   # row number in the file (blank rows skipped)
        if v is None or (isinstance(v, str) and not v.strip()):
            if allow_gaps:
                out.append(None)
                continue
            raise InputError('column "%s", row %d: empty cell (the tool never fills a value; fix the file or use --allow-gaps)' % (name, n))
        if isinstance(v, bool):
            raise InputError('column "%s", row %d: not a number (%r)' % (name, n, v))
        try:
            f = v if isinstance(v, (int, float)) else float(str(v).strip().replace(' ', ''))
        except ValueError:
            raise InputError('column "%s", row %d: not a number (%r)' % (name, n, v))
        if not math.isfinite(f):                       # "nan" / "inf" would be drawn as a silent gap or break the axis
            raise InputError('column "%s", row %d: not a finite number (%r)' % (name, n, v))
        out.append(f)
    return out


def dates(values, name):
    out = []
    for k, v in enumerate(values):
        n = rowno(k)
        if isinstance(v, dt.datetime):
            out.append(v.date())
        elif isinstance(v, dt.date):
            out.append(v)
        else:
            try:
                out.append(dt.date.fromisoformat(str(v).strip()[:10]))
            except ValueError:
                raise InputError('column "%s", row %d: not a date YYYY-MM-DD (%r)' % (name, n, v))
    return out


def label(v):
    if isinstance(v, dt.datetime):
        return v.date().isoformat()
    return '' if v is None else str(v)


# ------------------------------------------------------------------------------------------------ model
def build_model(a):
    header, rows, sheet = read_table(a.data, a.sheet)
    W = WORDS[a.lang]
    m = {'type': a.type, 'title': a.title, 'unit': a.unit or '', 'notes': []}
    used = []
    if a.type == 'gantt':
        if not (a.start and a.end):
            raise InputError('gantt needs --start and --end')
        names = [label(v) for v in column(header, rows, a.x)]
        s, e = dates(column(header, rows, a.start), a.start), dates(column(header, rows, a.end), a.end)
        for k, (x, y) in enumerate(zip(s, e)):
            if y < x:
                raise InputError('row %d: %s %s is before %s %s' % (rowno(k), a.end, y, a.start, x))
        t0 = min(s)
        m.update(cats=names, start=s, end=e, t0=t0,
                 series=[('_offset', [(x - t0).days for x in s]), (a.y or 'days', [(y - x).days + 1 for x, y in zip(s, e)])])
        m['notes'].append('%s %s' % (W['days'], t0.isoformat()) + (')' if a.lang == 'ja' else ''))
        used = [a.x, a.start, a.end]
    else:
        if not a.y:
            raise InputError('--y is required for %s' % a.type)
        ys = [c.strip() for c in a.y.split(',') if c.strip()]
        m['cats'] = [label(v) for v in column(header, rows, a.x)]
        m['series'] = [(c, numbers(column(header, rows, c), c, a.allow_gaps)) for c in ys]
        if a.target:
            m['target'] = (a.target, numbers(column(header, rows, a.target), a.target, a.allow_gaps))
        if a.type == 'kpi' and not a.target:
            raise InputError('kpi needs --target (a column with the target value)')
        if a.type == 'pie':
            if len(ys) != 1:
                raise InputError('pie takes exactly one --y column')
            if len(m['cats']) > PIE_MAX and not a.many_slices:
                raise InputError('pie with %d slices is hard to read (max %d): use --type bar, or --many-slices' % (len(m['cats']), PIE_MAX))
            if any(v is not None and v < 0 for v in m['series'][0][1]):
                raise InputError('pie cannot show negative values')
            m['notes'].append(W['pct'])
        if a.type == 'compare' and len(ys) < 2:
            raise InputError('compare needs at least two --y columns (e.g. before,after)')
        if any(v is None for _, vals in m['series'] for v in vals):
            m['notes'].append(W['gaps'])
        used = [a.x] + ys + ([a.target] if a.target else [])
    m['used'] = used
    src = a.source or '%s: %s%s · %s: %s' % (W['source'], os.path.basename(a.data), (' › ' + sheet) if sheet else '',
                                             W['cols'], ', '.join(used))
    m['source'] = '%s · %s %s' % (src, W['made'], dt.date.today().isoformat())
    if m['notes']:
        m['source'] += ' · ' + ' · '.join(m['notes'])
    m['header'], m['rows'] = header, rows
    return m


# ------------------------------------------------------------------------------------------------ Excel (openpyxl)
def rich(size_pt, bold=False, color='222222'):
    from openpyxl.chart.text import RichText
    from openpyxl.drawing.text import CharacterProperties, Font, Paragraph, ParagraphProperties
    cp = CharacterProperties(sz=int(size_pt * 100), b=bold, solidFill=color, latin=Font(typeface=LATIN), ea=Font(typeface=EAST), cs=Font(typeface=LATIN))
    return RichText(p=[Paragraph(pPr=ParagraphProperties(defRPr=cp), endParaRPr=cp)])


def title_obj(text, size_pt):
    from openpyxl.chart.text import RichText, Text
    from openpyxl.chart.title import Title
    from openpyxl.drawing.text import CharacterProperties, Font, Paragraph, ParagraphProperties, RegularTextRun
    cp = CharacterProperties(sz=int(size_pt * 100), b=True, solidFill='222222', latin=Font(typeface=LATIN), ea=Font(typeface=EAST), cs=Font(typeface=LATIN))
    para = Paragraph(pPr=ParagraphProperties(defRPr=cp), r=[RegularTextRun(rPr=cp, t=text)])
    return Title(tx=Text(rich=RichText(p=[para])), overlay=False)


def write_xlsx(m, out, size):
    import openpyxl
    from openpyxl.chart import BarChart, LineChart, PieChart, Reference
    from openpyxl.chart.label import DataLabelList
    from openpyxl.chart.shapes import GraphicalProperties
    from openpyxl.drawing.line import LineProperties
    from openpyxl.styles import Font as CellFont
    wb = openpyxl.Workbook()
    ws = wb.active
    ws.title = 'Data'
    t = m['type']
    if t == 'gantt':
        ws.append([m['used'][0], m['used'][1], m['used'][2], '_offset', m['series'][1][0]])
        for c, s, e, o, d in zip(m['cats'], m['start'], m['end'], m['series'][0][1], m['series'][1][1]):
            ws.append([c, s, e, o, d])
        first_val_col, nser = 4, 2
    else:
        names = [n for n, _ in m['series']] + ([m['target'][0]] if 'target' in m else [])
        cols = [vals for _, vals in m['series']] + ([m['target'][1]] if 'target' in m else [])
        ws.append([m['used'][0]] + names)
        for i, c in enumerate(m['cats']):
            ws.append([c] + [v[i] for v in cols])
        first_val_col, nser = 2, len(names)
    n = len(m['cats'])
    for cell in ws[1]:
        cell.font = CellFont(name=m['cellfont'], bold=True)
    cats = Reference(ws, min_col=1, min_row=2, max_row=n + 1)
    data = Reference(ws, min_col=first_val_col, max_col=first_val_col + nser - 1, min_row=1, max_row=n + 1)
    if t in ('line', 'kpi'):
        ch = LineChart()
    elif t == 'pie':
        ch = PieChart()
    else:
        ch = BarChart()
        ch.type = 'bar' if (t in ('gantt', 'compare') or m.get('horizontal')) else 'col'
        if t in ('stacked', 'gantt'):
            ch.grouping, ch.overlap = 'stacked', 100
        ch.gapWidth = 60
    ch.add_data(data, titles_from_data=True)
    ch.set_categories(cats)
    ch.title = title_obj(m['title'], 13)
    ch.width, ch.height = size[0], size[1]
    for i, s in enumerate(ch.series):
        col = PALETTE[i % len(PALETTE)]
        if t == 'pie':
            from openpyxl.chart.series import DataPoint
            for k in range(n):
                pt = DataPoint(idx=k)
                pt.graphicalProperties.solidFill = PALETTE[k % len(PALETTE)]
                s.dPt.append(pt)
        elif t in ('line', 'kpi'):
            s.graphicalProperties.line = LineProperties(solidFill=col, w=28575)
            s.smooth = False
            if t == 'kpi' and i == len(ch.series) - 1:          # target line: dashed grey
                s.graphicalProperties.line = LineProperties(solidFill='6E7471', w=19050, prstDash='dash')
        else:
            s.graphicalProperties = GraphicalProperties(solidFill=col)
            if t == 'gantt' and i == 0:                          # offset bar: invisible
                s.graphicalProperties = GraphicalProperties(noFill=True)
                s.graphicalProperties.line = LineProperties(noFill=True)
    if t == 'pie':
        ch.dataLabels = DataLabelList(showPercent=True, showVal=False, showCatName=True)
        ch.dataLabels.txPr = rich(10)
    else:
        for ax in (ch.x_axis, ch.y_axis):
            ax.delete = False                                    # openpyxl 3.1 hides axes unless told
            ax.txPr = rich(10)
        from openpyxl.chart.axis import ChartLines
        ch.y_axis.majorGridlines = ChartLines(spPr=GraphicalProperties(ln=LineProperties(solidFill='DFE3E1', w=9525)))
        if m['unit']:
            ch.y_axis.title = title_obj(m['unit'], 10)
        if getattr(ch, 'type', None) == 'bar':
            ch.x_axis.scaling.orientation = 'maxMin'            # horizontal bars: file order top-down (Excel draws row 1 at the bottom)
    if ch.legend is not None:
        if t == 'gantt' or (nser == 1 and t != 'pie'):
            ch.legend = None
        else:
            ch.legend.position = 'b'
            ch.legend.overlay = False                            # keep the legend outside the plot (no overlap with axis labels)
            ch.legend.txPr = rich(10)
    cs = wb.create_sheet('Chart', 0)
    cs['A1'] = m['title']
    cs['A1'].font = CellFont(name=m['cellfont'], bold=True, size=13)
    cs.add_chart(ch, 'A3')
    note_row = 3 + int(size[1] / 0.5) + 1                         # ~0.5 cm per default row
    cs['A%d' % note_row] = m['source']
    cs['A%d' % note_row].font = CellFont(name=m['cellfont'], size=9, color='5C625F')
    wb.save(out)


# ------------------------------------------------------------------------------------------------ SVG (svg_chart.py)
def load_svg_chart():
    found = [p for p in SVG_CHART_CANDIDATES if os.path.isfile(p)]
    if not found:
        raise InputError('svg_chart.py not found in the report skill next to this one (looked in %s): the design plugin is incomplete'
                         % ', '.join(os.path.dirname(os.path.dirname(p)) for p in SVG_CHART_CANDIDATES))
    spec = importlib.util.spec_from_file_location('svg_chart_lib', found[0])
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def write_svg(m, a, out):
    """Draw with svg_chart.py. The data file is passed as it is (CSV) or as a temporary CSV of the sheet (Excel input)."""
    lib = load_svg_chart()
    ys = [n for n, _ in m['series']]
    if m['type'] == 'kpi':
        ys.append(m['target'][0])                               # the target is one more line, dashed by its own pattern
    stype = {'compare': 'bar', 'kpi': 'line'}.get(m['type'], m['type'])
    w_cm, h_cm = SIZES[a.size]
    with tempfile.TemporaryDirectory() as tmp:
        data = a.data
        if not data.lower().endswith('.csv'):
            data = os.path.join(tmp, 'sheet.csv')
            with open(data, 'w', encoding='utf-8', newline='') as fh:
                wr = csv.writer(fh)
                wr.writerow(m['header'])
                for r in m['rows']:
                    wr.writerow(['' if v is None else (v.date().isoformat() if isinstance(v, dt.datetime) else str(v)) for v in r])
        argv = ['--data', data, '--type', stype, '--x', a.x, '--y', ','.join(ys), '--title', a.title, '--out', out,
                '--lang', a.lang, '--source', m['source'], '--width-mm', '%g' % (w_cm * 10), '--height-mm', '%g' % (h_cm * 10)]
        if a.unit:
            argv += ['--unit', a.unit]
        if a.allow_gaps:
            argv.append('--allow-gaps')
        if a.force:
            argv.append('--force')
        return lib.main(argv)


# ------------------------------------------------------------------------------------------------ main
def main(argv=None):
    if hasattr(sys.stdout, 'reconfigure'):
        sys.stdout.reconfigure(encoding='utf-8', errors='replace')
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--data', required=True)
    ap.add_argument('--sheet')
    ap.add_argument('--type', required=True, choices=['bar', 'line', 'stacked', 'pie', 'kpi', 'gantt', 'compare'])
    ap.add_argument('--x', required=True, help='category / label column (gantt: task column)')
    ap.add_argument('--y', help='value column(s), comma separated (gantt: optional name of the duration series)')
    ap.add_argument('--target', help='target column (kpi; optional for line)')
    ap.add_argument('--start')
    ap.add_argument('--end')
    ap.add_argument('--title', required=True)
    ap.add_argument('--out', required=True)
    ap.add_argument('--lang', default='vi', choices=['vi', 'ja', 'en'])
    ap.add_argument('--size', default='word', choices=sorted(SIZES))
    ap.add_argument('--source')
    ap.add_argument('--unit')
    ap.add_argument('--horizontal', action='store_true', help='horizontal bars (Excel output only)')
    ap.add_argument('--allow-gaps', action='store_true')
    ap.add_argument('--many-slices', action='store_true', help='allow a pie with more than 6 slices')
    ap.add_argument('--force', action='store_true', help='overwrite --out')
    a = ap.parse_args(argv)
    ext = os.path.splitext(a.out)[1].lower()
    if ext not in ('.xlsx', '.svg'):
        print('ERROR: --out must end in .svg (default) or .xlsx (native Excel chart, needs openpyxl); PNG is not made', file=sys.stderr)
        return 2
    if a.target and a.type not in ('kpi', 'line'):
        print('ERROR: --target is for --type kpi (or line) only', file=sys.stderr)
        return 2
    if os.path.exists(a.out) and not a.force:
        print('ERROR: %s exists (use another name, or --force to overwrite)' % a.out, file=sys.stderr)
        return 2
    try:
        m = build_model(a)
    except InputError as e:
        print('ERROR: %s' % e, file=sys.stderr)
        return 1
    m['horizontal'] = a.horizontal
    m['cellfont'] = EAST if a.lang == 'ja' else LATIN
    has_openpyxl = importlib.util.find_spec('openpyxl') is not None
    out = a.out
    if ext == '.xlsx' and not has_openpyxl:
        if a.type not in SVG_TYPES:
            print('ERROR: a %s chart needs a native Excel chart, and openpyxl is not installed on this machine. '
                  'It has no SVG form here. Use --type bar, or ask the owner of the project to install openpyxl.' % a.type, file=sys.stderr)
            return 3
        out, ext = os.path.splitext(a.out)[0] + '.svg', '.svg'
        print('FALLBACK: openpyxl is not installed, so no Excel chart was made; the chart is written as SVG instead: %s' % out)
        if os.path.exists(out) and not a.force:
            print('ERROR: %s exists (use another name, or --force to overwrite)' % out, file=sys.stderr)
            return 2
    if ext == '.svg' and a.type not in SVG_TYPES:
        hint = ' Use --out <name>.xlsx (needs openpyxl), or --type bar.' if has_openpyxl else ' openpyxl is not installed here: use --type bar.'
        print('ERROR: a %s chart has no SVG form in this version.%s' % (a.type, hint), file=sys.stderr)
        return 3
    if ext == '.svg' and a.horizontal:
        print('NOTE: --horizontal applies to the Excel chart only; the SVG keeps vertical bars')
    os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
    if ext == '.xlsx':
        write_xlsx(m, out, SIZES[a.size] + (150,))
        rc = 0
    else:
        try:
            rc = write_svg(m, a, out)
        except InputError as e:
            print('ERROR: %s' % e, file=sys.stderr)
            return 1
    if rc == 0:
        print('OK: %s (%s, %d categories, %d series) · %s' % (out, a.type, len(m['cats']), len(m['series']), m['source']))
    return rc


if __name__ == '__main__':
    sys.exit(main())
