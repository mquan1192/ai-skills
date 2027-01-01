//! Port of plugins/q-design/skills/print/scripts/svg_chart.py @6bd0300880ab.
//!
//! One static SVG chart for a printed report, from a CSV file. Every plotted value is a cell of the CSV; nothing is
//! filled or smoothed. Exit code: 0 = written, 1 = input error (file, column, value), 2 = usage error.
//! `chart::main` calls `run` (the Python `chart.py` called `svg_chart.main(argv)` the same way).
//!
//! 4.0 goes past the script (owner approved): Shift_JIS CSV files, numbers in the marks of `--lang`, ids that stay
//! unique in a page with several charts, long titles and notes on several lines; `pie` and `gantt` draw the two forms
//! the script had in Excel only.

pub mod gantt;
mod hbar;
mod labels;
pub mod number;
mod pie;
pub(crate) mod table;
pub(crate) mod wrap;

#[cfg(test)]
pub(crate) use labels::trouble;

use crate::diagram::text_w;
use crate::svg_id;
use number::{Marks, localize, marks};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::enc::{self, Enc};
use qlib::{num, out, text};
use std::path::Path;
use wrap::{wrap_mm, wrap_note};

const DEFAULT_TOKENS: &str = include_str!("data/report-tokens.json");

const PT_TO_MM: f64 = 25.4 / 72.0;
const DASHES: [&str; 6] = ["", "6 3", "2 3", "8 3 2 3", "1 2", "10 4"];

/// Words of the source note, by language.
struct Words {
    source: &'static str,
    columns: &'static str,
    no_data: &'static str,
    unit: &'static str,
    dropped: &'static str,
}

fn words(lang: &str) -> Words {
    match lang {
        "vi" => Words { source: "Nguồn", columns: "cột", no_data: "không có số liệu", unit: "Đơn vị", dropped: "không vẽ dòng" },
        "ja" => Words { source: "出典", columns: "列", no_data: "データなし", unit: "単位", dropped: "描画していない行" },
        _ => Words { source: "Source", columns: "columns", no_data: "no data", unit: "Unit", dropped: "row not drawn" },
    }
}

/// The parameters of one chart (the parsed options).
#[derive(Debug, Clone, Default)]
pub struct Params {
    pub data: String,
    pub ty: String,
    pub x: String,
    pub y: String,
    pub title: String,
    pub out: String,
    pub unit: String,
    /// The note on the picture: `--source` in the reader's words, and what was derived. Empty: nothing is drawn.
    pub source: String,
    /// Where the numbers come from (file, columns): kept in `<metadata>`, never drawn.
    pub trace: String,
    pub lang: String,
    pub tokens: Option<String>,
    pub width_mm: f64,
    pub height_mm: f64,
    pub decimal_comma: bool,
    pub allow_gaps: bool,
    /// `pie` only: a ring with the total in the middle.
    pub donut: bool,
    /// Bars that run to the right (`bar`, `stacked`).
    pub horizontal: bool,
    /// The one category or series that keeps its colour; the rest is grey. Empty = off.
    pub highlight: String,
    /// Leave the row out whose name says "total".
    pub drop_total: bool,
    /// The title stays in `<title>` and is not drawn: the page around the chart already says it.
    pub hide_title: bool,
    pub force: bool,
}

/// `InputError` of the script: the text printed after `svg_chart: `.
type InputError = String;

// ---------------------------------------------------------------------------------------------- shared helpers

/// `&`, `<`, `>`; control characters, which XML does not allow, are left out.
pub fn xml_escape(s: &str) -> String {
    let s: String = s.chars().filter(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r')).collect();
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Python `%g` (6 significant digits, trailing zeros removed).
pub fn fmt_g(v: f64) -> String {
    if v.is_nan() {
        return "nan".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    let sci = format!("{v:.5e}");
    let (mant, exp) = sci.split_once('e').unwrap_or((sci.as_str(), "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if !(-4..6).contains(&exp) {
        let mant = strip_zeros(mant);
        return format!("{mant}e{}{:02}", if exp < 0 { '-' } else { '+' }, exp.abs());
    }
    let decimals = usize::try_from(5 - exp).unwrap_or(0);
    strip_zeros(&format!("{v:.decimals$}"))
}

fn strip_zeros(s: &str) -> String {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_owned() } else { s.to_owned() }
}

/// `os.path.basename` of the host (`\` counts on Windows only).
pub fn basename(p: &str) -> &str {
    let cut = |c: char| c == '/' || (cfg!(windows) && c == '\\');
    p.rsplit(cut).next().unwrap_or(p)
}

/// `csv.reader(delimiter=separator)` over a whole text read with `newline=""`: `(reader.line_num, row)` per
/// record. A quoted field may hold line breaks; a bare `\r`, `\n` or `\r\n` ends a line.
pub fn csv_rows(src: &str, separator: char) -> Vec<(usize, Vec<String>)> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false; // inside "..."
    let mut was_quote = false; // a quote was just seen inside a quoted field
    let mut started = false; // the record has any content
    let mut line = 0usize;
    let mut chars = src.chars().peekable();
    while let Some(c) = chars.next() {
        let is_eol = c == '\n' || c == '\r';
        if is_eol {
            // one physical line ends here (`\r\n` counts once)
            let mut eol = String::from(c);
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
                eol.push('\n');
            }
            line += 1;
            if quoted && !was_quote {
                field.push_str(&eol);
                continue;
            }
            // end of record (a quote followed by the line break closes the field)
            if started || !field.is_empty() || !row.is_empty() {
                row.push(std::mem::take(&mut field));
            }
            rows.push((line, std::mem::take(&mut row)));
            quoted = false;
            was_quote = false;
            started = false;
            continue;
        }
        started = true;
        if quoted {
            if was_quote {
                was_quote = false;
                if c == '"' {
                    field.push('"');
                    continue;
                }
                quoted = false;
                if c == separator {
                    row.push(std::mem::take(&mut field));
                } else {
                    field.push(c);
                }
                continue;
            }
            if c == '"' {
                was_quote = true;
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            c if c == separator => row.push(std::mem::take(&mut field)),
            '"' if field.is_empty() => quoted = true,
            _ => field.push(c),
        }
    }
    if started || !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push((line + 1, row));
    }
    rows
}

/// The text of a CSV file and its encoding. Excel in Japanese saves Shift_JIS, so every encoding of `qlib::enc` is
/// read; a file that fits none is refused by name, never read with replacement characters.
pub fn read_csv_text(path: &str) -> Result<(String, Enc), InputError> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err(format!("file not found: {path}"));
    }
    match enc::read_any(p) {
        Ok(Some(found)) => Ok(found),
        Ok(None) => Err(format!(
            "{path} is not text in a known encoding (UTF-8, UTF-16 with BOM, Shift_JIS, EUC-JP): save it as \"CSV UTF-8\" and run again"
        )),
        Err(e) => Err(e.msg),
    }
}

/// Tell the user when the file was not UTF-8: a wrong guess shows in the labels.
pub fn say_encoding(path: &str, enc: Enc) {
    if !enc.is_utf8() {
        out::line(&format!("NOTE: {path} was read as {}; check the labels in the chart", enc.label()));
    }
}

/// The columns of one chart, ready to draw.
pub(crate) struct Loaded {
    pub labels: Vec<String>,
    pub ys: Vec<String>,
    pub series: Vec<Vec<Option<f64>>>,
    /// The values as plain digits with a decimal point.
    texts: Vec<Vec<String>>,
    pub gaps: usize,
    /// Names of the total rows that `--drop-total` left out.
    dropped: Vec<String>,
}

/// `2025 (MWh)` -> `2025` when the chart says the unit once above the plot and the names stay different.
fn without_unit(ys: Vec<String>, unit: &str) -> Vec<String> {
    let bare = |y: &str| -> Option<String> {
        let (name, end) = [('(', ')'), ('（', '）')]
            .iter()
            .find_map(|(a, b)| y.strip_suffix(*b).and_then(|r| r.rsplit_once(*a)))
            .map(|(n, e)| (text::strip(n), text::strip(e)))?;
        (end == unit && !name.is_empty()).then(|| name.to_owned())
    };
    let short: Vec<String> = ys.iter().map(|y| bare(y).unwrap_or_else(|| y.clone())).collect();
    let same = short.iter().enumerate().any(|(k, y)| short.iter().skip(k + 1).any(|z| z == y));
    if unit.is_empty() || ys.len() < 2 || same { ys } else { short }
}

/// Read the columns of `p`; the notes say what was assumed about the file.
pub(crate) fn load(p: &Params, notes: &mut Vec<String>) -> Result<Loaded, InputError> {
    let ys: Vec<String> = p.y.split(',').map(|c| text::strip(c).to_owned()).filter(|c| !c.is_empty()).collect();
    let wanted: Vec<&str> = std::iter::once(p.x.as_str()).chain(ys.iter().map(String::as_str)).collect();
    let mut t = table::Table::read(&p.data, &wanted, notes)?;
    if ys.iter().enumerate().any(|(k, y)| ys.iter().skip(k + 1).any(|z| z == y)) {
        return Err("a column is named twice in --y".into());
    }
    if ys.len() > 6 {
        return Err("at most 6 series; split the chart or group the rest as 'other' in the data".into());
    }
    let dropped = t.totals(&p.x, p.drop_total, notes)?;
    let labels: Vec<String> = t.column(&p.x)?.into_iter().map(|c| text::strip(c.unwrap_or("")).to_owned()).collect();
    if labels.is_empty() {
        return Err(format!("{} has no data rows", p.data));
    }
    let columns = t.numbers(&ys, p.decimal_comma, p.allow_gaps, notes)?;
    let (series, texts): (Vec<_>, Vec<_>) = columns.into_iter().map(|c| (c.values, c.texts)).unzip();
    let gaps = series.iter().flatten().filter(|v| v.is_none()).count();
    if series.iter().flatten().all(Option::is_none) {
        return Err(format!("no values to draw: every cell of {} is empty", ys.join(", ")));
    }
    if (p.ty == "bar" || p.ty == "stacked") && series.iter().flatten().any(|v| v.is_some_and(|v| v < 0.0)) {
        return Err("negative values: use a line chart, or a chart made for gains and losses".into());
    }
    let ys = without_unit(ys, &p.unit);
    Ok(Loaded { labels, ys, series, texts, gaps, dropped })
}

/// Axis ticks (`nice_ticks`).
fn nice_ticks(lo: f64, hi: f64, count: f64) -> Vec<f64> {
    let hi = if hi == lo { lo + 1.0 } else { hi };
    let mut step = (hi - lo) / count;
    let e = step.log10().floor() as i32;
    let mag = if e >= 0 { 10f64.powi(e) } else { 1.0 / 10f64.powi(-e) };
    for m in [1.0, 2.0, 2.5, 5.0, 10.0] {
        if m * mag >= step {
            step = m * mag;
            break;
        }
    }
    let start = (lo / step).floor() * step;
    let mut ticks = vec![num::round_n(start, 10)];
    let mut value = start;
    while ticks.last().is_some_and(|t| *t < hi) {
        value += step;
        ticks.push(num::round_n(value, 10));
    }
    ticks
}

/// Axis tick text: plain digits, no exponent, in the marks of the language.
fn fmt(value: f64, m: Marks) -> String {
    let t = if value != value.trunc() {
        let s = format!("{value:.10}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else if value == 0.0 {
        "0".to_owned()
    } else {
        format!("{value:.0}")
    };
    localize(&t, m)
}

/// Rough width in mm of text at size (mm): wide characters count double.
fn text_width(s: &str, size: f64) -> f64 {
    s.chars().map(|c| if u32::from(c) > 0x2E80 { 1.0 } else { 0.56 }).sum::<f64>() * size
}

struct Tokens {
    color: Value,
    latin: String,
    ja: String,
    chart_text: String,
}

fn key<'a>(v: &'a Value, k: &str) -> Result<&'a Value, InputError> {
    v.get(k).ok_or_else(|| format!("'{k}'"))
}

fn key_str(v: &Value, k: &str) -> Result<String, InputError> {
    match key(v, k)? {
        Value::String(s) => Ok(s.clone()),
        _ => Err(format!("'{k}' is not text")),
    }
}

fn parse_tokens(v: &Value) -> Result<Tokens, InputError> {
    let color = key(v, "color")?.clone();
    let font = key(v, "font")?;
    let latin = key_str(font, "latin")?;
    let ja = key_str(font, "ja")?;
    let chart_text = key_str(key(v, "size")?, "chart-text")?;
    Ok(Tokens { color, latin, ja, chart_text })
}

fn polyline(points: &[(f64, f64)], stroke: &str, dash: &str) -> String {
    let extra = if dash.is_empty() { String::new() } else { format!(" stroke-dasharray=\"{dash}\"") };
    let pts: Vec<String> = points.iter().map(|(x, y)| format!("{x:.2},{y:.2}")).collect();
    format!("<polyline fill=\"none\" stroke=\"{stroke}\" stroke-width=\"0.6\"{extra} points=\"{}\"/>", pts.join(" "))
}

/// Characters that never begin a line of Japanese text (closing marks, small kana, the long vowel mark).
/// What every form shares: page, colours, title, unit line and source note.
struct Frame {
    width: f64,
    height: f64,
    /// Text size in mm.
    size: f64,
    title_h: f64,
    /// Below the title and the unit line.
    top: f64,
    unit_y: f64,
    /// Height of the note lines at the foot.
    note_h: f64,
    palette: [String; 6],
    paper: String,
    ink: String,
    muted: String,
    rule: String,
    rule_strong: String,
    family: String,
    plain_title: String,
    title: Vec<String>,
    unit: String,
    note: Vec<String>,
}

impl Frame {
    fn new(p: &Params, tokens: &Tokens, note: &str) -> Result<Frame, InputError> {
        let col = |k: &str| key_str(&tokens.color, k);
        let digits = tokens.chart_text.trim_end_matches(['p', 't']);
        let pt = text::py_float(digits).ok_or_else(|| format!("could not convert string to float: {}", text::repr(digits)))?;
        let size = pt * PT_TO_MM;
        let title = if p.hide_title { Vec::new() } else { wrap_mm(&p.title, size * 1.25, p.width_mm) };
        let note = wrap_note(note, size, p.width_mm);
        let title_h = if title.is_empty() { size * 0.4 } else { size * 2.2 + (title.len() - 1) as f64 * size * 1.55 };
        let top = title_h + if p.unit.is_empty() { size * 1.0 } else { size * 2.4 };
        Ok(Frame {
            width: p.width_mm,
            height: p.height_mm,
            size,
            title_h,
            top,
            unit_y: top - size * 1.3,
            note_h: note.len() as f64 * size * 1.25,
            palette: [col("chart-1")?, col("chart-2")?, col("chart-3")?, col("chart-4")?, col("chart-other")?, col("text-muted")?],
            paper: col("paper")?,
            ink: col("text")?,
            muted: col("text-muted")?,
            rule: col("rule")?,
            rule_strong: col("rule-strong")?,
            family: if p.lang == "ja" { tokens.ja.clone() } else { tokens.latin.clone() },
            plain_title: p.title.clone(),
            title,
            unit: if p.unit.is_empty() { String::new() } else { format!("{}: {}", words(&p.lang).unit, p.unit) },
            note,
        })
    }

    /// The whole SVG around `body` (complete lines). The ids end with a hash of the drawing: see `svg_id`.
    fn finish(&self, desc: &str, body: &str) -> String {
        let (size, w, h) = (self.size, fmt_g(self.width), fmt_g(self.height));
        let mut o = format!("<rect width=\"{w}\" height=\"{h}\" fill=\"{}\"/>\n", self.paper);
        for (i, line) in self.title.iter().enumerate() {
            o.push_str(&format!(
                "<text x=\"0\" y=\"{:.2}\" font-size=\"{:.3}\" font-weight=\"600\" fill=\"{}\">{}</text>\n",
                size * 1.3 + i as f64 * size * 1.55,
                size * 1.25,
                self.ink,
                xml_escape(line)
            ));
        }
        if !self.unit.is_empty() {
            o.push_str(&format!(
                "<text x=\"0\" y=\"{:.2}\" fill=\"{}\">{}</text>\n",
                self.unit_y,
                self.muted,
                xml_escape(&self.unit)
            ));
        }
        o.push_str(body);
        for (i, line) in self.note.iter().enumerate() {
            let up = (self.note.len() - 1 - i) as f64 * size * 1.25;
            o.push_str(&format!(
                "<text x=\"0\" y=\"{:.2}\" fill=\"{}\">{}</text>\n",
                self.height - size * 0.5 - up,
                self.muted,
                xml_escape(line)
            ));
        }
        let id = svg_id::suffix(&format!("{}\n{desc}\n{o}", self.plain_title));
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-labelledby=\"t-{id} d-{id}\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\" font-family='{}' font-size=\"{size:.3}\">\n<title id=\"t-{id}\">{}</title>\n<desc id=\"d-{id}\">{}</desc>\n{o}</svg>\n",
            self.family,
            xml_escape(&self.plain_title),
            xml_escape(desc)
        )
    }
}

/// The values that are missing, as a sentence for the note: by name when there are few.
fn missing_text(p: &Params, d: &Loaded) -> String {
    let w = words(&p.lang);
    let first: String = w.no_data.chars().take(1).flat_map(char::to_uppercase).chain(w.no_data.chars().skip(1)).collect();
    if d.gaps > 3 {
        let all = d.labels.len() * d.ys.len();
        return match p.lang.as_str() {
            "vi" => format!("{first}: {} trên {all} giá trị", d.gaps),
            "ja" => format!("{first}: {all}件中{}件", d.gaps),
            _ => format!("{first}: {} of {all} values", d.gaps),
        };
    }
    let mut names = Vec::new();
    for (c, column) in d.ys.iter().zip(&d.series) {
        for (l, _) in d.labels.iter().zip(column).filter(|(_, v)| v.is_none()) {
            names.push(if d.ys.len() > 1 { format!("{l} ({c})") } else { l.clone() });
        }
    }
    format!("{first}: {}", names.join(", "))
}

/// The note: `--source`, plus the values that are missing, unless the drawing says it. No file name of its own accord:
/// a reader of the report does not know the file.
fn note_text(p: &Params, d: &Loaded, drawn: bool) -> String {
    let mut parts = vec![p.source.clone()];
    if d.gaps > 0 && !drawn {
        parts.push(missing_text(p, d));
    }
    if !d.dropped.is_empty() {
        parts.push(format!("{}: {}", words(&p.lang).dropped, d.dropped.join(", ")));
    }
    parts.retain(|s| !s.is_empty());
    parts.join(" · ")
}

/// `Source: orders.csv · columns: month, total`, in the language of the chart.
fn trace_text(lang: &str, data: &str, cols: &str) -> String {
    let w = words(lang);
    format!("{}: {} · {}: {cols}", w.source, basename(data), w.columns)
}

/// Said when a chart has no `--source`, so that a report does not lose its source by accident.
pub(crate) fn say_source(given: &str) {
    if text::strip(given).is_empty() {
        out::line("SOURCE: not on the picture (file and columns are in its metadata); when the reader needs it, add --source with the name the reader knows");
    }
}

/// The colour of each bar, line and slice.
struct Paint {
    palette: [String; 6],
    /// The category or the series that keeps the first colour.
    one: Option<(Option<usize>, Option<usize>)>,
}

impl Paint {
    fn new(p: &Params, d: &Loaded, palette: &[String; 6]) -> Result<Paint, InputError> {
        let paint = |one| Ok(Paint { palette: palette.clone(), one });
        let name = text::strip(&p.highlight);
        if name.is_empty() {
            return paint(None);
        }
        let by_row = p.ty == "pie" || (p.ty == "bar" && d.ys.len() == 1);
        if !by_row && p.ty != "line" && d.ys.len() > 2 {
            return Err("--highlight leaves the other series in one grey, and more than two cannot be told apart then: use it on a line chart or on one or two series".into());
        }
        let names = if by_row { &d.labels } else { &d.ys };
        let full = |l: &str| !by_row && without_unit(vec![name.to_owned(), String::new()], &p.unit).first().is_some_and(|n| n == l);
        // the name as it stands wins over the name without its unit
        match names.iter().position(|l| l == name).or_else(|| names.iter().position(|l| full(l))) {
            Some(i) if by_row => paint(Some((Some(i), None))),
            Some(k) => paint(Some((None, Some(k)))),
            None => Err(format!("--highlight \"{name}\" is none of: {}", names.join(", "))),
        }
    }

    fn highlights(&self) -> bool {
        self.one.is_some()
    }

    /// Series `k`, category `i`.
    fn fill(&self, k: usize, i: usize) -> &str {
        let grey = self.palette.get(4).map_or("", String::as_str);
        let c = match self.one {
            Some((Some(row), _)) if row != i => return grey,
            Some((_, Some(series))) if series != k => return grey,
            Some(_) => 0,
            None => k,
        };
        self.palette.get(c).map_or("", String::as_str)
    }

    /// Text in the colour of series `k`; the grey of the palette is too light for words.
    fn ink(&self, k: usize) -> &str {
        let c = self.fill(k, usize::MAX);
        if self.palette.get(4).is_some_and(|g| g == c) { self.palette.get(5).map_or("", String::as_str) } else { c }
    }
}

/// The names of the series with their colours, on as many rows as they need; and the height of these rows.
fn legend(f: &Frame, ys: &[String], paint: &Paint, top: f64) -> (String, f64) {
    let size = f.size;
    if ys.len() < 2 {
        return (String::new(), 0.0);
    }
    let (mut x, mut row, mut o) = (0.0f64, 0usize, String::new());
    for (k, c) in ys.iter().enumerate() {
        let w = size * 1.4 + text_w(c, size);
        if x > 0.0 && x + w > f.width {
            x = 0.0;
            row += 1;
        }
        let y = top + row as f64 * size * 1.5;
        o.push_str(&format!(
            "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{size:.2}\" height=\"{size:.2}\" fill=\"{}\"/>\n<text x=\"{:.2}\" y=\"{:.2}\" fill=\"{}\">{}</text>\n",
            paint.fill(k, usize::MAX),
            x + size * 1.4,
            y + size * 0.85,
            f.ink,
            xml_escape(c)
        ));
        x += w + size * 1.6;
    }
    (o, size * 2.0 + row as f64 * size * 1.5)
}

/// The name of a line at its end.
struct EndName {
    series: usize,
    lines: Vec<String>,
    from: (f64, f64),
    y: f64,
    h: f64,
}

impl pie::Block for EndName {
    fn y(&self) -> f64 {
        self.y
    }
    fn h(&self) -> f64 {
        self.h
    }
    fn move_to(&mut self, y: f64) {
        self.y = y;
    }
}

/// The SVG and its height in mm; a chart with long names grows beyond the height that was asked for.
fn build(p: &Params, d: &Loaded, tokens: &Tokens, notes: &mut Vec<String>) -> Result<(String, f64), InputError> {
    let mut f = Frame::new(p, tokens, &note_text(p, d, false))?;
    let paint = Paint::new(p, d, &f.palette)?;
    let (size, lh) = (f.size, f.size * 1.25);
    let m = marks(&p.lang);
    if p.ty == "pie" {
        return Ok((pie::build(p, d, tokens, &paint)?, f.height));
    }
    let stacked = p.ty == "stacked";
    let bars = p.ty == "bar" || stacked;
    let n = d.labels.len();
    let raw = |k: usize, i: usize| d.texts.get(k).and_then(|t| t.get(i)).map_or("", String::as_str);
    let label = |i: usize| d.labels.get(i).map_or("", String::as_str);
    let desc: Vec<String> = d
        .ys
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let items: Vec<String> = (0..n).map(|i| format!("{} {}", label(i), raw(k, i))).collect();
            format!("{c}: {}", items.join(", "))
        })
        .collect();
    let desc = desc.join("; ");
    let sideways = || hbar::build(p, d, Frame::new(p, tokens, &note_text(p, d, !stacked))?, &paint, m, &desc);
    if bars && p.horizontal {
        return sideways();
    }
    let val = |k: usize, i: usize| d.series.get(k).and_then(|s| s.get(i)).copied().flatten();
    let mut values: Vec<f64> = d.series.iter().flat_map(|s| s.iter().flatten().copied()).collect();
    if stacked {
        values = (0..n).map(|i| (0..d.ys.len()).map(|k| val(k, i).unwrap_or(0.0)).sum::<f64>()).collect();
    }
    let lo = if bars { 0.0 } else { values.iter().copied().fold(f64::INFINITY, f64::min) };
    let hi = if values.is_empty() { 1.0 } else { values.iter().copied().fold(f64::NEG_INFINITY, f64::max) };
    let ticks = nice_ticks(lo, hi, 5.0);
    let vmin = ticks.first().copied().unwrap_or(0.0);
    let vmax = ticks.last().copied().unwrap_or(1.0);
    if !bars && (vmin > 0.0 || vmax < 0.0) {
        // a cut scale makes differences look larger: said on the picture, not only in the reply
        let (from, to) = (fmt(vmin, m), fmt(vmax, m));
        let said = match (p.lang.as_str(), vmin > 0.0) {
            ("vi", true) => format!("Trục đứng bắt đầu từ {from}"),
            ("ja", true) => format!("縦軸は{from}から"),
            (_, true) => format!("Vertical axis starts at {from}"),
            ("vi", false) => format!("Trục đứng từ {from} đến {to}, không có số 0"),
            ("ja", false) => format!("縦軸は{from}から{to}まで、0を含まない"),
            (_, false) => format!("Vertical axis from {from} to {to}, without 0"),
        };
        let all = [note_text(p, d, false), said].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        f.note = wrap_note(&all, size, f.width);
        f.note_h = f.note.len() as f64 * lh;
    }
    let (keys, legend_h) = if bars { legend(&f, &d.ys, &paint, f.title_h) } else { (String::new(), 0.0) };
    let left = ticks.iter().map(|t| text_width(&fmt(*t, m), size)).fold(f64::NEG_INFINITY, f64::max) + size * 1.2;
    let mut right = size * 1.5;
    let nys = d.ys.len();
    let ends: Vec<Vec<String>> =
        if bars || nys < 2 { Vec::new() } else { d.ys.iter().map(|c| wrap_mm(c, size, f.width * 0.25)).collect() };
    if !ends.is_empty() {
        right = size * 2.4 + ends.iter().flatten().map(|l| text_w(l, size)).fold(0.0, f64::max);
    }
    let top = f.title_h + legend_h + if p.unit.is_empty() { size * 1.0 } else { size * 2.4 };
    f.unit_y = top - size * 1.3;
    let plot_w = f.width - left - right;
    let small = || "the chart is too small for its labels: raise --width-mm / --height-mm, or use a larger --size".to_owned();
    if plot_w < 20.0 {
        return Err(small());
    }
    let band = plot_w / n as f64;
    let shown = |k: usize, i: usize| localize(raw(k, i), m);
    let time = labels::is_time(&d.labels);
    let widest_value = (0..n).filter(|i| val(0, *i).is_some()).map(|i| text_w(&shown(0, i), size)).fold(0.0, f64::max);
    let values_fit = widest_value + size * 0.3 <= band;
    let axis = match labels::axis(&d.labels, size, band, time || !bars) {
        Some(a) if !bars || nys > 1 || values_fit || time => a,
        _ if bars => {
            notes.push("the names or the values do not fit side by side, so the bars run to the right (--horizontal); for upright bars shorten the names in a copy of the file".into());
            return sideways();
        }
        _ => return Err(small()),
    };
    if axis.step > 1 {
        notes.push(format!("{n} names do not fit under the axis: every {} is written, all points are drawn", ordinal(axis.step)));
    }
    // the names, then the note (its first line is part of the 4.2)
    let bottom = size * if f.note.is_empty() { 2.8 } else { 4.2 } + (axis.rows() - 1) as f64 * lh + f.note.len().saturating_sub(1) as f64 * lh;
    let plot_h = f.height - top - bottom;
    if plot_h < 15.0 {
        return Err(small());
    }
    let y_of = |value: f64| top + plot_h - (value - vmin) / (vmax - vmin) * plot_h;
    let (ink, paper) = (f.ink.as_str(), f.paper.as_str());
    let mut o: Vec<String> = Vec::new();
    for t in &ticks {
        let y = y_of(*t);
        let (stroke, sw) = if *t == 0.0 { (&f.rule_strong, "0.3") } else { (&f.rule, "0.2") };
        o.push(format!(
            "<line x1=\"{left:.2}\" x2=\"{:.2}\" y1=\"{y:.2}\" y2=\"{y:.2}\" stroke=\"{stroke}\" stroke-width=\"{sw}\"/>",
            left + plot_w
        ));
        o.push(format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" fill=\"{}\">{}</text>",
            left - size * 0.5,
            y + size * 0.35,
            f.muted,
            fmt(*t, m)
        ));
    }
    for (i, lines) in axis.lines.iter().enumerate().step_by(axis.step) {
        let half = lines.iter().map(|l| text_w(l, size)).fold(0.0, f64::max) / 2.0;
        // the first and the last name stay inside the picture
        let x = (left + band * (i as f64 + 0.5)).min(f.width - half).max(half);
        for (l, line) in lines.iter().enumerate() {
            o.push(format!(
                "<text x=\"{x:.2}\" y=\"{:.2}\" text-anchor=\"middle\" fill=\"{ink}\">{}</text>",
                top + plot_h + size * 1.4 + l as f64 * lh,
                xml_escape(line)
            ));
        }
    }
    if p.ty == "bar" {
        let group = band * 0.7;
        let bar_w = group / nys as f64;
        if nys == 1 && !values_fit {
            notes.push("the values do not fit above the bars and are left out; read them on the scale".into());
        }
        for (k, c) in d.ys.iter().enumerate() {
            for i in 0..n {
                let Some(v) = val(k, i) else { continue };
                let x = left + band * i as f64 + (band - group) / 2.0 + bar_w * k as f64;
                o.push(format!(
                    "<rect x=\"{x:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"><title>{} {}: {}</title></rect>",
                    y_of(v),
                    bar_w * 0.92,
                    y_of(0.0) - y_of(v),
                    paint.fill(k, i),
                    xml_escape(c),
                    xml_escape(label(i)),
                    xml_escape(&shown(k, i))
                ));
                if nys == 1 && values_fit {
                    o.push(format!(
                        "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" fill=\"{ink}\">{}</text>",
                        x + bar_w * 0.46,
                        y_of(v) - size * 0.4,
                        xml_escape(&shown(k, i))
                    ));
                }
            }
        }
    } else if stacked {
        let bar_w = band * 0.6;
        let mut base = vec![0.0f64; n];
        for (k, c) in d.ys.iter().enumerate() {
            for (i, b) in base.iter_mut().enumerate() {
                let v = match val(k, i) {
                    Some(v) if v != 0.0 => v,
                    _ => continue,
                };
                let x = left + band * i as f64 + (band - bar_w) / 2.0;
                o.push(format!(
                    "<rect x=\"{x:.2}\" y=\"{:.2}\" width=\"{bar_w:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{paper}\" stroke-width=\"0.3\"><title>{} {}: {}</title></rect>",
                    y_of(*b + v),
                    y_of(*b) - y_of(*b + v),
                    paint.fill(k, i),
                    xml_escape(c),
                    xml_escape(label(i)),
                    xml_escape(&shown(k, i))
                ));
                *b += v;
            }
        }
    }
    if !keys.is_empty() {
        o.push(keys.trim_end().to_owned());
    }
    if p.ty == "line" {
        let mut names: Vec<EndName> = Vec::new();
        for (k, c) in d.ys.iter().enumerate() {
            let dash = DASHES.get(k).copied().unwrap_or("");
            let mut points: Vec<(f64, f64)> = Vec::new();
            let mut last: Option<(f64, f64)> = None;
            for i in 0..n {
                let Some(v) = val(k, i) else {
                    if points.len() > 1 {
                        o.push(polyline(&points, paint.fill(k, i), dash));
                    }
                    points.clear();
                    continue;
                };
                let pt = (left + band * (i as f64 + 0.5), y_of(v));
                points.push(pt);
                last = Some(pt);
                o.push(format!(
                    "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{}\"><title>{} {}: {}</title></circle>",
                    pt.0,
                    pt.1,
                    (size * 0.22).min(band * 0.4),
                    paint.fill(k, i),
                    xml_escape(c),
                    xml_escape(label(i)),
                    xml_escape(&shown(k, i))
                ));
            }
            if points.len() > 1 {
                o.push(polyline(&points, paint.fill(k, 0), dash));
            }
            if let (Some(from), Some(lines)) = (last, ends.get(k)) {
                let h = lines.len() as f64 * lh;
                names.push(EndName { series: k, lines: lines.clone(), from, y: from.1 - h / 2.0, h });
            }
        }
        if !pie::spread(&mut names, top - size, top + plot_h + size * 0.5, 0.0) {
            return Err(small());
        }
        // one column behind the last point; a name that had to move is tied to the end of its line
        let last = left + band * (n as f64 - 0.5);
        let moved = |e: &EndName| (e.y + e.h / 2.0 - e.from.1).abs() > size * 0.25 || e.from.0 < last - 0.01;
        let x = last + if names.iter().any(moved) { size * 2.2 } else { size * 0.7 };
        for e in &names {
            let mid = e.y + e.h / 2.0;
            if moved(e) {
                // dotted where the series stops early: a full line would read as values
                let dots = if e.from.0 < last - 0.01 { " stroke-linecap=\"round\" stroke-dasharray=\"0.01 1.4\"" } else { "" };
                o.push(format!(
                    "<polyline fill=\"none\" stroke=\"{}\" stroke-width=\"0.25\"{dots} points=\"{:.2},{:.2} {:.2},{mid:.2} {:.2},{mid:.2}\"/>",
                    paint.fill(e.series, 0),
                    e.from.0 + size * 0.35,
                    e.from.1,
                    x - size * 0.7,
                    x - size * 0.2
                ));
            }
            for (l, line) in e.lines.iter().enumerate() {
                o.push(format!(
                    "<text x=\"{x:.2}\" y=\"{:.2}\" fill=\"{}\">{}</text>",
                    e.y + l as f64 * lh + size * 0.95,
                    paint.ink(e.series),
                    xml_escape(line)
                ));
            }
        }
    }
    let body: String = o.iter().map(|l| format!("{l}\n")).collect();
    Ok((f.finish(&desc, &body), f.height))
}

fn ordinal(n: usize) -> String {
    match n {
        2 => "second one".into(),
        3 => "third one".into(),
        _ => format!("{n}th one"),
    }
}

/// Everything after option parsing: `print` lines on stdout, return the exit code (the Python `main` body).
pub fn run(p: &Params) -> Result<i32, QErr> {
    let mut notes = Vec::new();
    let d = load(p, &mut notes);
    labels::say_notes(&notes);
    match d {
        Ok(d) => run_loaded(p, &d),
        Err(m) => {
            out::line(&format!("svg_chart: {m}"));
            Ok(1)
        }
    }
}

/// `run` for columns that are already read.
pub(crate) fn run_loaded(p: &Params, d: &Loaded) -> Result<i32, QErr> {
    write(p, |tokens| {
        let mut notes = Vec::new();
        let (svg, height) = build(p, d, tokens, &mut notes)?;
        if height > p.height_mm + 0.5 {
            notes.push(format!("the rows need {height:.0} mm of height, more than the {} mm of the size", fmt_g(p.height_mm)));
        }
        labels::say_notes(&notes);
        let gap_note = if d.gaps > 0 { format!(", {} gap(s)", d.gaps) } else { String::new() };
        let grown = if height > p.height_mm + 0.05 { format!(", {} x {height:.0} mm", fmt_g(p.width_mm)) } else { String::new() };
        Ok((svg, format!("{}, {} point(s), {} series{gap_note}{grown}", p.ty, d.labels.len(), d.ys.len())))
    })
}

/// `run` for a plan. `p.height_mm` is not used: the height follows the number of tasks.
pub fn run_gantt(p: &Params, tasks: &[gantt::Task]) -> Result<i32, QErr> {
    write(p, |tokens| {
        let (svg, height) = gantt::build(p, tasks, tokens)?;
        Ok((svg, format!("gantt, {} task(s), {} x {height:.0} mm", tasks.len(), fmt_g(p.width_mm))))
    })
}

/// Check `--out`, draw, write the file and say what was made.
fn write(p: &Params, draw: impl FnOnce(&Tokens) -> Result<(String, String), InputError>) -> Result<i32, QErr> {
    if !p.out.to_lowercase().ends_with(".svg") {
        out::line("svg_chart: --out must end with .svg");
        return Ok(2);
    }
    if Path::new(&p.out).exists() && !p.force {
        out::line(&format!("svg_chart: {} exists; use another name or --force", p.out));
        return Ok(2);
    }
    let (svg, made) = match read_tokens(p).and_then(|t| draw(&t)) {
        Ok(m) => m,
        Err(m) => {
            out::line(&format!("svg_chart: {m}"));
            return Ok(1);
        }
    };
    let svg = match p.trace.as_str() {
        "" => svg,
        t => svg.replacen("</desc>\n", &format!("</desc>\n<metadata>{}</metadata>\n", xml_escape(t)), 1),
    };
    let folder = qlib::fs::abspath(Path::new(&p.out));
    if let Some(dir) = folder.parent() {
        std::fs::create_dir_all(dir)?;
    }
    qlib::fs::write_text_lf(Path::new(&p.out), &svg)?;
    out::line(&format!("svg_chart: wrote {} ({made})", p.out));
    labels::say_trouble(&svg);
    Ok(0)
}

fn read_tokens(p: &Params) -> Result<Tokens, InputError> {
    let tokens_value = match &p.tokens {
        None => pyjson::loads(DEFAULT_TOKENS).map_err(|e| e.msg)?,
        Some(path) => {
            let s = std::fs::read(path).map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => format!("[Errno 2] No such file or directory: {}", text::repr(path)),
                _ => e.to_string(),
            })?;
            let s = String::from_utf8(s).map_err(|e| format!("'utf-8' codec can't decode: {e}"))?;
            pyjson::loads(&s).map_err(|e| e.msg)?
        }
    };
    parse_tokens(&tokens_value)
}

// ---------------------------------------------------------------------------------------------- command line

const USAGE_TAIL: &str = "usage: q design svg-chart [-h] --data DATA --type {bar,line,stacked} --x X --y Y --title TITLE --out OUT [--unit UNIT] [--source SOURCE] [--lang {en,ja,vi}] [--tokens TOKENS] [--width-mm WIDTH_MM] [--height-mm HEIGHT_MM] [--decimal-comma] [--allow-gaps] [--horizontal] [--highlight HIGHLIGHT] [--drop-total] [--hide-title] [--force]";

/// The script's own `ArgParser.error`: the text goes to stdout as well as stderr, exit 2 (4.0.0, L4).
fn arg_error(msg: &str) -> QErr {
    let text = match msg.split_once("required:") {
        Some((_, rest)) => format!("q design svg-chart: missing parameter(s): {}", text::strip(rest)),
        None => format!("q design svg-chart: {msg}"),
    };
    let line = format!("{text}; {USAGE_TAIL} (--help for all)");
    out::line(&line);
    QErr::usage(line)
}

const SPEC: Spec = Spec::new(
    "q design svg-chart",
    &[
        Opt::value("data"),
        Opt::value("type").choices(&["bar", "line", "stacked"]),
        Opt::value("x"),
        Opt::value("y"),
        Opt::value("title"),
        Opt::value("out"),
        Opt::value("unit"),
        Opt::value("source"),
        Opt::value("lang").choices(&["en", "ja", "vi"]),
        Opt::value("tokens"),
        Opt::value("width-mm"),
        Opt::value("height-mm"),
        Opt::flag("decimal-comma"),
        Opt::flag("allow-gaps"),
        Opt::flag("horizontal"),
        Opt::value("highlight"),
        Opt::flag("drop-total"),
        Opt::flag("hide-title"),
        Opt::flag("force"),
    ],
    &[],
)
.on_error(arg_error);

/// A length in mm; `None` = no usable number.
pub(crate) fn mm_opt(a: &args::Args, name: &str, default: f64) -> Option<f64> {
    match a.value(name) {
        None => Some(default),
        Some(s) => text::py_float(s).filter(|v| (10.0..=2000.0).contains(v)),
    }
}

fn float_opt(a: &args::Args, name: &str, default: f64) -> Result<f64, QErr> {
    let bad = || arg_error(&format!("argument --{name}: not a length in mm: {}", text::repr(a.value(name).unwrap_or(""))));
    mm_opt(a, name, default).ok_or_else(bad)
}

/// `q design svg-chart …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let missing: Vec<String> = ["data", "type", "x", "y", "title", "out"]
        .iter()
        .filter(|n| a.value(n).is_none())
        .map(|n| format!("--{n}"))
        .collect();
    if !missing.is_empty() {
        return Err(arg_error(&format!("the following arguments are required: {}", missing.join(", "))));
    }
    let g = |n: &str| a.value(n).unwrap_or("").to_owned();
    let p = Params {
        data: g("data"),
        ty: g("type"),
        x: g("x"),
        y: g("y"),
        title: g("title"),
        out: g("out"),
        unit: g("unit"),
        source: text::strip(&g("source")).to_owned(),
        trace: trace_text(a.value("lang").unwrap_or("en"), &g("data"), &format!("{}, {}", g("x"), g("y"))),
        lang: a.value("lang").unwrap_or("en").to_owned(),
        tokens: a.value("tokens").map(str::to_owned),
        width_mm: float_opt(&a, "width-mm", 160.0)?,
        height_mm: float_opt(&a, "height-mm", 90.0)?,
        decimal_comma: a.flag("decimal-comma"),
        allow_gaps: a.flag("allow-gaps"),
        donut: false,
        horizontal: a.flag("horizontal"),
        highlight: g("highlight"),
        drop_total: a.flag("drop-total"),
        hide_title: a.flag("hide-title"),
        force: a.flag("force"),
    };
    let rc = run(&p)?;
    if rc == 0 {
        say_source(&p.source);
    }
    Ok(rc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g_format_like_python() {
        // Python: '%g' % 160.0 -> '160'; 338.7 -> '338.7'; 0.0001 -> '0.0001'; 1e-5 -> '1e-05'; 1234567.0 -> '1.23457e+06'
        assert_eq!(fmt_g(160.0), "160");
        assert_eq!(fmt_g(338.7), "338.7");
        assert_eq!(fmt_g(0.0001), "0.0001");
        assert_eq!(fmt_g(1e-5), "1e-05");
        assert_eq!(fmt_g(1234567.0), "1.23457e+06");
        assert_eq!(fmt_g(100000.0), "100000");
    }

    #[test]
    fn csv_like_python() {
        // csv.reader(io.StringIO('a,b\r\n"x, y",2\n\n"m\nn",3'))
        let r = csv_rows("a,b\r\n\"x, y\",2\n\n\"m\nn\",3", ',');
        assert_eq!(r.first(), Some(&(1, vec!["a".to_owned(), "b".to_owned()])));
        assert_eq!(r.get(1), Some(&(2, vec!["x, y".to_owned(), "2".to_owned()])));
        assert_eq!(r.get(2), Some(&(3, vec![])));
        assert_eq!(r.get(3), Some(&(5, vec!["m\nn".to_owned(), "3".to_owned()])));
    }

    #[test]
    fn ticks() {
        assert_eq!(nice_ticks(0.0, 37.0, 5.0), vec![0.0, 10.0, 20.0, 30.0, 40.0]);
    }
}
