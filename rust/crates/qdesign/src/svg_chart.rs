//! Port of plugins/q-design/skills/print/scripts/svg_chart.py @6bd0300880ab (RS-14).
//!
//! One static SVG chart for a printed report, from a CSV file. Every plotted value is a cell of the CSV; nothing is
//! filled or smoothed. Exit code: 0 = written, 1 = input error (file, column, value), 2 = usage error.
//! `chart::main` calls `run` (the Python `chart.py` called `svg_chart.main(argv)` the same way).

use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{num, out, re_static, text};
use std::path::Path;

const DEFAULT_TOKENS: &str = include_str!("data/report-tokens.json");

re_static!(PLAIN_NUMBER, r"[+-]?(\d+(\.\d*)?|\.\d+)([eE][+-]?\d+)?");

const PT_TO_MM: f64 = 25.4 / 72.0;
const DASHES: [&str; 6] = ["", "6 3", "2 3", "8 3 2 3", "1 2", "10 4"];

/// Words of the source note, by language.
struct Words {
    source: &'static str,
    columns: &'static str,
    gaps: &'static str,
    unit: &'static str,
}

fn words(lang: &str) -> Words {
    match lang {
        "vi" => Words { source: "Nguồn", columns: "cột", gaps: "ô trống không vẽ", unit: "Đơn vị" },
        "ja" => Words { source: "出典", columns: "列", gaps: "空欄は描画なし", unit: "単位" },
        _ => Words { source: "Source", columns: "columns", gaps: "empty cells not drawn", unit: "Unit" },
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
    pub source: String,
    pub lang: String,
    pub tokens: Option<String>,
    pub width_mm: f64,
    pub height_mm: f64,
    pub decimal_comma: bool,
    pub allow_gaps: bool,
    pub force: bool,
}

/// `InputError` of the script: the text printed after `svg_chart: `.
type InputError = String;

// ---------------------------------------------------------------------------------------------- shared helpers

/// `xml.sax.saxutils.escape` (`&`, `<`, `>` only).
pub fn xml_escape(s: &str) -> String {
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

/// `csv.reader` with the default dialect over a whole text read with `newline=""`: `(reader.line_num, row)` per
/// record. A quoted field may hold line breaks; a bare `\r`, `\n` or `\r\n` ends a line.
pub fn csv_rows(src: &str) -> Vec<(usize, Vec<String>)> {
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
                if c == ',' {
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
            ',' => row.push(std::mem::take(&mut field)),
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

/// Why a CSV file could not be read as text.
pub enum Decode {
    NotFound,
    BadEncoding,
    Io(String),
}

/// `open(path, encoding="utf-8-sig", newline="")` for the whole file. Shift-JIS (`cp932`) is not built here
/// (RS-14 CHOICE-1): such a file is reported as `BadEncoding`.
pub fn read_csv_text(path: &str) -> Result<String, Decode> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err(Decode::NotFound);
    }
    let bytes = std::fs::read(p).map_err(|e| Decode::Io(e.to_string()))?;
    let s = String::from_utf8(bytes).map_err(|_| Decode::BadEncoding)?;
    Ok(s.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(s))
}

/// A CSV record with its line number.
pub type CsvRow = (usize, Vec<String>);

fn read_csv(path: &str) -> Result<(Vec<String>, Vec<CsvRow>), InputError> {
    let src = match read_csv_text(path) {
        Ok(s) => s,
        Err(Decode::NotFound) => return Err(format!("file not found: {path}")),
        Err(Decode::BadEncoding) => {
            return Err(format!("{path} is not UTF-8 text (Shift-JIS is not read by this version): save it as CSV UTF-8"));
        }
        Err(Decode::Io(m)) => return Err(m),
    };
    let rows: Vec<(usize, Vec<String>)> =
        csv_rows(&src).into_iter().filter(|(_, r)| r.iter().any(|c| !text::strip(c).is_empty())).collect();
    if rows.len() < 2 {
        return Err(format!("{path} has no data rows"));
    }
    let mut it = rows.into_iter();
    let header = it.next().map(|(_, h)| h.iter().map(|c| text::strip(c).to_owned()).collect()).unwrap_or_default();
    Ok((header, it.collect()))
}

/// `number()`: one cell to a float, or `None` (the caller words the error).
fn number(cell: &str, decimal_comma: bool) -> Option<f64> {
    let mut raw = text::strip(cell).replace('−', "-");
    if decimal_comma {
        if raw.contains('.') {
            return None;
        }
        raw = raw.replace(',', ".");
    } else if raw.contains(',') {
        return None;
    }
    PLAIN_NUMBER.get()?.fullmatch(&raw)?;
    let v = text::py_float(&raw)?;
    if v.is_nan() || v.is_infinite() { None } else { Some(v) }
}

struct Loaded {
    labels: Vec<String>,
    ys: Vec<String>,
    series: Vec<Vec<Option<f64>>>,
    texts: Vec<Vec<String>>,
    gaps: usize,
}

fn load(p: &Params) -> Result<Loaded, InputError> {
    let (header, rows) = read_csv(&p.data)?;
    let ys: Vec<String> = p.y.split(',').map(|c| text::strip(c).to_owned()).filter(|c| !c.is_empty()).collect();
    let mut wanted = vec![p.x.clone()];
    wanted.extend(ys.iter().cloned());
    for col in &wanted {
        if !header.contains(col) {
            return Err(format!("column {} not in {} (columns: {})", text::repr(col), p.data, header.join(", ")));
        }
        let n = header.iter().filter(|h| *h == col).count();
        if n > 1 {
            return Err(format!(
                "column {} appears {n} times in the header of {}: rename one",
                text::repr(col),
                p.data
            ));
        }
    }
    let mut seen: Vec<&String> = Vec::new();
    for y in &ys {
        if seen.contains(&y) {
            return Err("a column is named twice in --y".into());
        }
        seen.push(y);
    }
    if ys.len() > 6 {
        return Err("at most 6 series; split the chart or group the rest as 'other' in the data".into());
    }
    let xi = header.iter().position(|h| *h == p.x).unwrap_or(0);
    let cols: Vec<usize> = ys.iter().map(|c| header.iter().position(|h| h == c).unwrap_or(0)).collect();
    let mut labels = Vec::new();
    let mut series: Vec<Vec<Option<f64>>> = ys.iter().map(|_| Vec::new()).collect();
    let mut texts: Vec<Vec<String>> = ys.iter().map(|_| Vec::new()).collect();
    let mut gaps = 0usize;
    for (line, row) in &rows {
        let mut row = row.clone();
        while row.len() < header.len() {
            row.push(String::new());
        }
        labels.push(text::strip(row.get(xi).map_or("", String::as_str)).to_owned());
        for (k, col) in ys.iter().enumerate() {
            let cell = row.get(cols.get(k).copied().unwrap_or(0)).map_or("", String::as_str);
            let (s, t) = (series.get_mut(k), texts.get_mut(k));
            let (Some(s), Some(t)) = (s, t) else { continue };
            if text::strip(cell).is_empty() {
                if !p.allow_gaps {
                    return Err(format!(
                        "line {line}, column {}: empty cell (fill it in the file, or use --allow-gaps)",
                        text::repr(col)
                    ));
                }
                s.push(None);
                t.push("-".into());
                gaps += 1;
                continue;
            }
            match number(cell, p.decimal_comma) {
                Some(v) => s.push(Some(v)),
                None => {
                    return Err(format!(
                        "line {line}, column {}: {} is not a number{}",
                        text::repr(col),
                        text::repr(cell),
                        if p.decimal_comma { "" } else { " (decimal mark '.', no thousands separator)" }
                    ));
                }
            }
            t.push(text::strip(cell).to_owned());
        }
    }
    if series.iter().all(|s| s.iter().all(Option::is_none)) {
        return Err(format!("no values to draw: every cell of {} is empty", ys.join(", ")));
    }
    if (p.ty == "bar" || p.ty == "stacked") && series.iter().any(|s| s.iter().any(|v| v.is_some_and(|v| v < 0.0))) {
        return Err("negative values: use a line chart, or a chart made for gains and losses".into());
    }
    Ok(Loaded { labels, ys, series, texts, gaps })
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

/// Axis tick text (`fmt`): plain digits, no exponent.
fn fmt(value: f64, decimal_comma: bool) -> String {
    let t = if value != value.trunc() {
        let s = format!("{value:.10}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else if value == 0.0 {
        "0".to_owned()
    } else {
        format!("{value:.0}")
    };
    if decimal_comma { t.replace('.', ",") } else { t }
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

fn build(p: &Params, d: &Loaded, tokens: &Tokens) -> Result<String, InputError> {
    let col = |k: &str| key_str(&tokens.color, k);
    let family = if p.lang == "ja" { &tokens.ja } else { &tokens.latin };
    let pt = text::py_float(tokens.chart_text.trim_end_matches(['p', 't']))
        .ok_or_else(|| format!("could not convert string to float: {}", text::repr(tokens.chart_text.trim_end_matches(['p', 't']))))?;
    let size = pt * PT_TO_MM;
    let (width, height) = (p.width_mm, p.height_mm);
    let palette = [col("chart-1")?, col("chart-2")?, col("chart-3")?, col("chart-4")?, col("chart-other")?, col("text-muted")?];
    let (paper, ink, muted) = (col("paper")?, col("text")?, col("text-muted")?);
    let (rule, rule_strong) = (col("rule")?, col("rule-strong")?);
    let w = words(&p.lang);
    let stacked = p.ty == "stacked";
    let n = d.labels.len();
    let val = |k: usize, i: usize| d.series.get(k).and_then(|s| s.get(i)).copied().flatten();
    let mut values: Vec<f64> = d.series.iter().flat_map(|s| s.iter().flatten().copied()).collect();
    if stacked {
        values = (0..n).map(|i| (0..d.ys.len()).map(|k| val(k, i).unwrap_or(0.0)).sum::<f64>()).collect();
    }
    let lo = if p.ty == "bar" || p.ty == "stacked" { 0.0 } else { values.iter().copied().fold(f64::INFINITY, f64::min) };
    let hi = if values.is_empty() { 1.0 } else { values.iter().copied().fold(f64::NEG_INFINITY, f64::max) };
    let ticks = nice_ticks(if p.ty != "line" { lo.min(0.0) } else { lo }, hi, 5.0);
    let vmin = ticks.first().copied().unwrap_or(0.0);
    let vmax = ticks.last().copied().unwrap_or(1.0);
    let title_h = size * 2.2;
    let legend = (p.ty == "bar" || p.ty == "stacked") && d.ys.len() > 1;
    let legend_h = if legend { size * 2.0 } else { 0.0 };
    let left = ticks.iter().map(|t| text_width(&fmt(*t, p.decimal_comma), size)).fold(f64::NEG_INFINITY, f64::max) + size * 1.2;
    let mut right = size * 1.5;
    if p.ty == "line" && d.ys.len() > 1 {
        right += d.ys.iter().map(|c| text_width(c, size)).fold(f64::NEG_INFINITY, f64::max) + size;
    }
    let top = title_h + legend_h + if p.unit.is_empty() { size * 1.0 } else { size * 2.4 };
    let bottom = size * 4.2;
    let (plot_w, plot_h) = (width - left - right, height - top - bottom);
    if plot_w < 20.0 || plot_h < 15.0 {
        return Err("the chart is too small for its labels: raise --width-mm / --height-mm".into());
    }
    let y_of = |value: f64| top + plot_h - (value - vmin) / (vmax - vmin) * plot_h;
    let shown = |k: usize, i: usize| d.texts.get(k).and_then(|t| t.get(i)).map_or("", String::as_str);
    let label = |i: usize| d.labels.get(i).map_or("", String::as_str);
    let pal = |k: usize| palette.get(k).map_or("", String::as_str);

    let mut o: Vec<String> = Vec::new();
    o.push(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-labelledby=\"t d\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {} {}\" font-family='{family}' font-size=\"{size:.3}\">",
        fmt_g(width),
        fmt_g(height),
        fmt_g(width),
        fmt_g(height)
    ));
    o.push(format!("<title id=\"t\">{}</title>", xml_escape(&p.title)));
    let desc: Vec<String> = d
        .ys
        .iter()
        .enumerate()
        .map(|(k, c)| {
            let items: Vec<String> = (0..n).map(|i| format!("{} {}", label(i), shown(k, i))).collect();
            format!("{c}: {}", items.join(", "))
        })
        .collect();
    o.push(format!("<desc id=\"d\">{}</desc>", xml_escape(&desc.join("; "))));
    o.push(format!("<rect width=\"{}\" height=\"{}\" fill=\"{paper}\"/>", fmt_g(width), fmt_g(height)));
    o.push(format!(
        "<text x=\"0\" y=\"{:.2}\" font-size=\"{:.3}\" font-weight=\"600\" fill=\"{ink}\">{}</text>",
        size * 1.3,
        size * 1.25,
        xml_escape(&p.title)
    ));
    if !p.unit.is_empty() {
        o.push(format!("<text x=\"0\" y=\"{:.2}\" fill=\"{muted}\">{}: {}</text>", top - size * 1.3, w.unit, xml_escape(&p.unit)));
    }
    for t in &ticks {
        let y = y_of(*t);
        let (stroke, sw) = if *t == 0.0 { (&rule_strong, "0.3") } else { (&rule, "0.2") };
        o.push(format!(
            "<line x1=\"{left:.2}\" x2=\"{:.2}\" y1=\"{y:.2}\" y2=\"{y:.2}\" stroke=\"{stroke}\" stroke-width=\"{sw}\"/>",
            left + plot_w
        ));
        o.push(format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"end\" fill=\"{muted}\">{}</text>",
            left - size * 0.5,
            y + size * 0.35,
            fmt(*t, p.decimal_comma)
        ));
    }
    let band = plot_w / n as f64;
    for i in 0..n {
        o.push(format!(
            "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" fill=\"{ink}\">{}</text>",
            left + band * (i as f64 + 0.5),
            top + plot_h + size * 1.4,
            xml_escape(label(i))
        ));
    }
    let nys = d.ys.len();
    if p.ty == "bar" {
        let group = band * 0.7;
        let bar_w = group / nys as f64;
        for (k, c) in d.ys.iter().enumerate() {
            for i in 0..n {
                let Some(v) = val(k, i) else { continue };
                let x = left + band * i as f64 + (band - group) / 2.0 + bar_w * k as f64;
                o.push(format!(
                    "<rect x=\"{x:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"><title>{} {}: {}</title></rect>",
                    y_of(v),
                    bar_w * 0.92,
                    y_of(0.0) - y_of(v),
                    pal(k),
                    xml_escape(c),
                    xml_escape(label(i)),
                    xml_escape(shown(k, i))
                ));
                if nys == 1 {
                    o.push(format!(
                        "<text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\" fill=\"{ink}\">{}</text>",
                        x + bar_w * 0.46,
                        y_of(v) - size * 0.4,
                        xml_escape(shown(k, i))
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
                    pal(k),
                    xml_escape(c),
                    xml_escape(label(i)),
                    xml_escape(shown(k, i))
                ));
                *b += v;
            }
        }
    }
    if legend {
        let mut lx = 0.0f64;
        for (k, c) in d.ys.iter().enumerate() {
            o.push(format!(
                "<rect x=\"{lx:.2}\" y=\"{title_h:.2}\" width=\"{size:.2}\" height=\"{size:.2}\" fill=\"{}\"/>",
                pal(k)
            ));
            o.push(format!(
                "<text x=\"{:.2}\" y=\"{:.2}\" fill=\"{ink}\">{}</text>",
                lx + size * 1.4,
                title_h + size * 0.85,
                xml_escape(c)
            ));
            lx += text_width(c, size) + size * 3.0;
        }
    }
    if p.ty == "line" {
        for (k, c) in d.ys.iter().enumerate() {
            let dash = DASHES.get(k).copied().unwrap_or("");
            let mut points: Vec<(f64, f64)> = Vec::new();
            let mut last: Option<(f64, f64)> = None;
            for i in 0..n {
                let Some(v) = val(k, i) else {
                    if points.len() > 1 {
                        o.push(polyline(&points, pal(k), dash));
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
                    size * 0.22,
                    pal(k),
                    xml_escape(c),
                    xml_escape(label(i)),
                    xml_escape(shown(k, i))
                ));
            }
            if points.len() > 1 {
                o.push(polyline(&points, pal(k), dash));
            }
            if let (Some(l), true) = (last, nys > 1) {
                o.push(format!(
                    "<text x=\"{:.2}\" y=\"{:.2}\" fill=\"{}\">{}</text>",
                    l.0 + size * 0.6,
                    l.1 + size * 0.35,
                    pal(k),
                    xml_escape(c)
                ));
            }
        }
    }
    let mut note = if p.source.is_empty() {
        let mut cols = vec![p.x.clone()];
        cols.extend(d.ys.iter().cloned());
        format!("{}: {} · {}: {}", w.source, basename(&p.data), w.columns, cols.join(", "))
    } else {
        p.source.clone()
    };
    if d.gaps > 0 {
        note.push_str(&format!(" · {} ({})", w.gaps, d.gaps));
    }
    o.push(format!("<text x=\"0\" y=\"{:.2}\" fill=\"{muted}\">{}</text>", height - size * 0.5, xml_escape(&note)));
    o.push("</svg>".into());
    Ok(o.join("\n") + "\n")
}

/// What `run` made: the SVG text and the counts of the final line.
pub struct Made {
    pub svg: String,
    pub points: usize,
    pub series: usize,
    pub gaps: usize,
}

/// Everything after option parsing: `print` lines on stdout, return the exit code (the Python `main` body).
pub fn run(p: &Params) -> Result<i32, QErr> {
    if !p.out.to_lowercase().ends_with(".svg") {
        out::line("svg_chart: --out must end with .svg");
        return Ok(2);
    }
    if Path::new(&p.out).exists() && !p.force {
        out::line(&format!("svg_chart: {} exists; use another name or --force", p.out));
        return Ok(2);
    }
    let made = match prepare(p) {
        Ok(m) => m,
        Err(m) => {
            out::line(&format!("svg_chart: {m}"));
            return Ok(1);
        }
    };
    let folder = qlib::fs::abspath(Path::new(&p.out));
    if let Some(dir) = folder.parent() {
        std::fs::create_dir_all(dir)?;
    }
    qlib::fs::write_text_lf(Path::new(&p.out), &made.svg)?;
    let gap_note = if made.gaps > 0 { format!(", {} gap(s)", made.gaps) } else { String::new() };
    out::line(&format!(
        "svg_chart: wrote {} ({}, {} point(s), {} series{gap_note})",
        p.out, p.ty, made.points, made.series
    ));
    Ok(0)
}

fn prepare(p: &Params) -> Result<Made, InputError> {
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
    let tokens = parse_tokens(&tokens_value)?;
    let d = load(p)?;
    let svg = build(p, &d, &tokens)?;
    Ok(Made { svg, points: d.labels.len(), series: d.ys.len(), gaps: d.gaps })
}

// ---------------------------------------------------------------------------------------------- command line

const USAGE_TAIL: &str = "usage: svg_chart.py [-h] --data DATA --type {bar,line,stacked} --x X --y Y --title TITLE --out OUT [--unit UNIT] [--source SOURCE] [--lang {en,ja,vi}] [--tokens TOKENS] [--width-mm WIDTH_MM] [--height-mm HEIGHT_MM] [--decimal-comma] [--allow-gaps] [--force]";

/// The script's own `ArgParser.error`: the text goes to stdout as well as stderr, exit 2 (4.0.0, L4).
fn arg_error(msg: &str) -> QErr {
    let text = match msg.split_once("required:") {
        Some((_, rest)) => format!("svg_chart.py: missing parameter(s): {}", text::strip(rest)),
        None => format!("svg_chart.py: {msg}"),
    };
    let line = format!("{text}; {USAGE_TAIL} (--help for all)");
    out::line(&line);
    QErr::usage(line)
}

const SPEC: Spec = Spec::new(
    "svg_chart.py",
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
        Opt::flag("force"),
    ],
    &[],
)
.on_error(arg_error);

fn float_opt(a: &args::Args, name: &str, default: f64) -> Result<f64, QErr> {
    match a.value(name) {
        None => Ok(default),
        Some(s) => text::py_float(s).ok_or_else(|| arg_error(&format!("argument --{name}: invalid float value: {}", text::repr(s)))),
    }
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
        source: g("source"),
        lang: a.value("lang").unwrap_or("en").to_owned(),
        tokens: a.value("tokens").map(str::to_owned),
        width_mm: float_opt(&a, "width-mm", 160.0)?,
        height_mm: float_opt(&a, "height-mm", 90.0)?,
        decimal_comma: a.flag("decimal-comma"),
        allow_gaps: a.flag("allow-gaps"),
        force: a.flag("force"),
    };
    run(&p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert!(qlib::re::force_all(&[&PLAIN_NUMBER]).is_empty());
    }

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
        let r = csv_rows("a,b\r\n\"x, y\",2\n\n\"m\nn\",3");
        assert_eq!(r.first(), Some(&(1, vec!["a".to_owned(), "b".to_owned()])));
        assert_eq!(r.get(1), Some(&(2, vec!["x, y".to_owned(), "2".to_owned()])));
        assert_eq!(r.get(2), Some(&(3, vec![])));
        assert_eq!(r.get(3), Some(&(5, vec!["m\nn".to_owned(), "3".to_owned()])));
    }

    #[test]
    fn ticks_and_numbers() {
        assert_eq!(nice_ticks(0.0, 37.0, 5.0), vec![0.0, 10.0, 20.0, 30.0, 40.0]);
        assert_eq!(number("1234.5", false), Some(1234.5));
        assert_eq!(number("1,5", true), Some(1.5));
        assert_eq!(number("1,000", false), None);
    }
}
