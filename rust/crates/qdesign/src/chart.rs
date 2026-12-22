//! Port of plugins/q-design/skills/chart/scripts/chart.py @12b54e4d3b0e (RS-14).
//!
//! One chart from a CSV file: static SVG (bar, line, stacked, compare, kpi), drawn by `svg_chart::run` (the Python
//! script loaded `svg_chart.py` of the print skill). The native Excel chart path (openpyxl) is cut (CHOICE-5 of the
//! plan, `03-commands-table.md`): an `.xlsx` request behaves as the Python script did on a machine without
//! openpyxl, with new wording (exit 3 for pie and gantt). Excel data files are not read: save the sheet as CSV.
//! Exit: 0 = written, 1 = input error, 2 = usage, 3 = this type cannot be made here (pie / gantt).

use crate::svg_chart::{self, Params};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::time::{self, Clock};
use qlib::{out, text};
use std::path::Path;

const PIE_MAX: usize = 6;
const SVG_TYPES: [&str; 5] = ["bar", "line", "stacked", "compare", "kpi"];

fn words(lang: &str) -> [&'static str; 6] {
    // source, made, gaps, days, pct, cols
    match lang {
        "ja" => ["出典", "作成", "空欄は描画なし", "日（起点", "%はデータから計算", "列"],
        "en" => ["Source", "made", "empty cells not drawn", "days from", "% computed from the data", "columns"],
        _ => ["Nguồn", "tạo", "ô trống không vẽ", "ngày từ", "% tính từ dữ liệu", "cột"],
    }
}

/// `(width, height)` in cm of `--size`.
fn size_cm(name: &str) -> (f64, f64) {
    match name {
        "ppt" => (33.87, 19.05),
        "excel" => (15.0, 9.0),
        "a4" => (17.0, 11.0),
        _ => (16.0, 9.0),
    }
}

type Row = Vec<String>;
type Series = Vec<(String, Vec<Option<f64>>)>;
type Target = Option<(String, Vec<Option<f64>>)>;

struct Table {
    header: Vec<String>,
    rows: Vec<Row>,
    /// File line of each data row (blank rows skipped).
    rowno: Vec<usize>,
}

impl Table {
    fn rowno(&self, k: usize) -> usize {
        self.rowno.get(k).copied().unwrap_or(k + 2)
    }

    /// `column()`: the cells of one column; `None` where a short row has no such cell.
    fn column(&self, name: &str) -> Result<Vec<Option<&str>>, String> {
        let Some(i) = self.header.iter().position(|h| h == name) else {
            return Err(format!("column \"{name}\" not found (columns: {})", self.header.join(", ")));
        };
        Ok(self.rows.iter().map(|r| r.get(i).map(String::as_str)).collect())
    }

    /// `numbers()`: floats of a column; `None` = a gap (only with `--allow-gaps`).
    fn numbers(&self, name: &str, allow_gaps: bool) -> Result<Vec<Option<f64>>, String> {
        let mut out = Vec::new();
        for (k, v) in self.column(name)?.into_iter().enumerate() {
            let n = self.rowno(k);
            let Some(v) = v.filter(|v| !text::strip(v).is_empty()) else {
                if allow_gaps {
                    out.push(None);
                    continue;
                }
                return Err(format!(
                    "column \"{name}\", row {n}: empty cell (the tool never fills a value; fix the file or use --allow-gaps)"
                ));
            };
            let cleaned = text::strip(v).replace(' ', "");
            match text::py_float(&cleaned) {
                None => return Err(format!("column \"{name}\", row {n}: not a number ({})", text::repr(v))),
                Some(f) if f.is_nan() || f.is_infinite() => {
                    return Err(format!("column \"{name}\", row {n}: not a finite number ({})", text::repr(v)));
                }
                Some(f) => out.push(Some(f)),
            }
        }
        Ok(out)
    }

    /// `dates()` as days since 1970-01-01 plus the ISO text.
    fn dates(&self, name: &str) -> Result<Vec<(i64, String)>, String> {
        let mut out = Vec::new();
        for (k, v) in self.column(name)?.into_iter().enumerate() {
            let n = self.rowno(k);
            let raw = v.unwrap_or("None");
            let head: String = text::strip(raw).chars().take(10).collect();
            let shape_ok = {
                let b: Vec<char> = head.chars().collect();
                (b.len() == 10 && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == '-' } else { c.is_ascii_digit() }))
                    || (b.len() == 8 && b.iter().all(char::is_ascii_digit))
            };
            match shape_ok.then(|| time::parse_at(&head)).flatten() {
                Some(_) => {
                    let digits: String = head.chars().filter(char::is_ascii_digit).collect();
                    let num = |r: std::ops::Range<usize>| digits.get(r).and_then(|d| d.parse::<i64>().ok()).unwrap_or(0);
                    let (y, mo, d) = (num(0..4), num(4..6), num(6..8));
                    out.push((days_from_civil(y, mo, d), format!("{y:04}-{mo:02}-{d:02}")));
                }
                None => {
                    return Err(format!("column \"{name}\", row {n}: not a date YYYY-MM-DD ({})", text::repr(raw)));
                }
            }
        }
        Ok(out)
    }
}

/// Days since 1970-01-01 of a calendar date (proleptic Gregorian).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn read_table(path: &str) -> Result<Table, String> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err(format!("file not found: {path}"));
    }
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
    match ext.as_str() {
        ".csv" => {
            let src = match svg_chart::read_csv_text(path) {
                Ok(s) => s,
                Err(svg_chart::Decode::NotFound) => return Err(format!("file not found: {path}")),
                Err(svg_chart::Decode::BadEncoding) => {
                    return Err(format!(
                        "{path} is not UTF-8 text (Shift-JIS is not read by this version): save it as \"CSV UTF-8\" and run again"
                    ));
                }
                Err(svg_chart::Decode::Io(m)) => return Err(m),
            };
            let rows: Vec<(usize, Row)> = svg_chart::csv_rows(&src)
                .into_iter()
                .filter(|(_, r)| r.iter().any(|c| !text::strip(c).is_empty()))
                .collect();
            if rows.is_empty() {
                return Err(format!("{path} is empty"));
            }
            let mut it = rows.into_iter();
            let header: Vec<String> =
                it.next().map(|(_, h)| h.iter().map(|c| text::strip(c).to_owned()).collect()).unwrap_or_default();
            let (rowno, rows): (Vec<usize>, Vec<Row>) = it.unzip();
            Ok(Table { header, rows, rowno })
        }
        ".xlsx" | ".xlsm" => Err(format!(
            "{path} is an Excel file and this version of Q Kit reads CSV only: save the sheet as CSV UTF-8 and use that file"
        )),
        _ => Err(format!("unsupported file type {ext} (use .csv or .xlsx)")),
    }
}

struct Model {
    ty: String,
    cats: usize,
    series: usize,
    ys: Vec<String>,
    target: Option<String>,
    source: String,
}

fn build_model(a: &args::Args) -> Result<Model, String> {
    let g = |n: &str| a.value(n).unwrap_or("");
    let (data, ty, lang) = (g("data"), g("type"), g("lang"));
    let t = read_table(data)?;
    let w = words(lang);
    let (w_source, w_made, w_gaps, w_days, w_pct, w_cols) = (w[0], w[1], w[2], w[3], w[4], w[5]);
    let allow_gaps = a.flag("allow-gaps");
    let mut notes: Vec<String> = Vec::new();
    let (used, cats, series, target): (Vec<String>, usize, Series, Target);
    let x = g("x");
    if ty == "gantt" {
        let (start, end) = (g("start"), g("end"));
        if start.is_empty() || end.is_empty() {
            return Err("gantt needs --start and --end".into());
        }
        let names = t.column(x)?;
        let s = t.dates(start)?;
        let e = t.dates(end)?;
        for (k, (sx, ey)) in s.iter().zip(e.iter()).enumerate() {
            if ey.0 < sx.0 {
                return Err(format!("row {}: {end} {} is before {start} {}", t.rowno(k), ey.1, sx.1));
            }
        }
        let t0 = s.iter().min_by_key(|d| d.0).map(|d| d.1.clone()).unwrap_or_default();
        notes.push(format!("{w_days} {t0}{}", if lang == "ja" { ")" } else { "" }));
        used = vec![x.to_owned(), start.to_owned(), end.to_owned()];
        cats = names.len();
        series = Vec::new();
        target = None;
    } else {
        if g("y").is_empty() {
            return Err(format!("--y is required for {ty}"));
        }
        let ys: Vec<String> = g("y").split(',').map(|c| text::strip(c).to_owned()).filter(|c| !c.is_empty()).collect();
        cats = t.column(x)?.len();
        let mut ser = Vec::new();
        for c in &ys {
            ser.push((c.clone(), t.numbers(c, allow_gaps)?));
        }
        let tg = g("target");
        target = if tg.is_empty() { None } else { Some((tg.to_owned(), t.numbers(tg, allow_gaps)?)) };
        if ty == "kpi" && tg.is_empty() {
            return Err("kpi needs --target (a column with the target value)".into());
        }
        if ty == "pie" {
            if ys.len() != 1 {
                return Err("pie takes exactly one --y column".into());
            }
            if cats > PIE_MAX && !a.flag("many-slices") {
                return Err(format!(
                    "pie with {cats} slices is hard to read (max {PIE_MAX}): use --type bar, or --many-slices"
                ));
            }
            if ser.first().is_some_and(|(_, v)| v.iter().any(|x| x.is_some_and(|x| x < 0.0))) {
                return Err("pie cannot show negative values".into());
            }
            notes.push(w_pct.to_owned());
        }
        if ty == "compare" && ys.len() < 2 {
            return Err("compare needs at least two --y columns (e.g. before,after)".into());
        }
        if ser.iter().any(|(_, v)| v.iter().any(Option::is_none)) {
            notes.push(w_gaps.to_owned());
        }
        let mut u = vec![x.to_owned()];
        u.extend(ys.iter().cloned());
        if !tg.is_empty() {
            u.push(tg.to_owned());
        }
        used = u;
        series = ser;
    }
    let src = match a.value("source").filter(|s| !s.is_empty()) {
        Some(s) => s.to_owned(),
        None => format!("{w_source}: {}{} · {w_cols}: {}", svg_chart::basename(data), "", used.join(", ")),
    };
    let mut source = format!("{src} · {w_made} {}", Clock::system().today_iso());
    if !notes.is_empty() {
        source.push_str(&format!(" · {}", notes.join(" · ")));
    }
    Ok(Model {
        ty: ty.to_owned(),
        cats,
        series: series.len(),
        ys: series.iter().map(|(n, _)| n.clone()).collect(),
        target: target.map(|(n, _)| n),
        source,
    })
}

const SPEC: Spec = Spec::new(
    "chart.py",
    &[
        Opt::value("data"),
        Opt::value("sheet"),
        Opt::value("type").choices(&["bar", "line", "stacked", "pie", "kpi", "gantt", "compare"]),
        Opt::value("x"),
        Opt::value("y"),
        Opt::value("target"),
        Opt::value("start"),
        Opt::value("end"),
        Opt::value("title"),
        Opt::value("out"),
        Opt::value("lang").choices(&["vi", "ja", "en"]),
        Opt::value("size").choices(&["a4", "excel", "ppt", "word"]),
        Opt::value("source"),
        Opt::value("unit"),
        Opt::flag("horizontal"),
        Opt::flag("allow-gaps"),
        Opt::flag("many-slices"),
        Opt::flag("force"),
    ],
    &[],
);

fn input_error(msg: &str) -> Result<i32, QErr> {
    out::err_line(&format!("ERROR: {msg}"));
    Ok(1)
}

/// `q design chart …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let missing: Vec<String> =
        ["data", "type", "x", "title", "out"].iter().filter(|n| a.value(n).is_none()).map(|n| format!("--{n}")).collect();
    if !missing.is_empty() {
        return Err(QErr::usage(format!("chart.py: the following arguments are required: {}", missing.join(", "))));
    }
    let g = |n: &str| a.value(n).unwrap_or("");
    let ty = g("type");
    let out_path = g("out");
    let lower = out_path.to_lowercase();
    let ext = if lower.ends_with(".xlsx") {
        ".xlsx"
    } else if lower.ends_with(".svg") {
        ".svg"
    } else {
        out::err_line("ERROR: --out must end in .svg (default) or .xlsx (native Excel chart, not built in this version); PNG is not made");
        return Ok(2);
    };
    if !g("target").is_empty() && ty != "kpi" && ty != "line" {
        out::err_line("ERROR: --target is for --type kpi (or line) only");
        return Ok(2);
    }
    if Path::new(out_path).exists() && !a.flag("force") {
        out::err_line(&format!("ERROR: {out_path} exists (use another name, or --force to overwrite)"));
        return Ok(2);
    }
    let m = match build_model(&a) {
        Ok(m) => m,
        Err(e) => return input_error(&e),
    };
    let mut out_file = out_path.to_owned();
    if ext == ".xlsx" {
        if !SVG_TYPES.contains(&ty) {
            out::err_line(&format!(
                "ERROR: a {ty} chart needs a native Excel chart, and this version of Q Kit does not make Excel charts. It has no SVG form here. Use --type bar."
            ));
            return Ok(3);
        }
        out_file = format!("{}.svg", &out_path[..out_path.len() - 5]);
        out::line(&format!(
            "FALLBACK: this version makes no Excel chart, so the chart is written as SVG instead: {out_file}"
        ));
        if Path::new(&out_file).exists() && !a.flag("force") {
            out::err_line(&format!("ERROR: {out_file} exists (use another name, or --force to overwrite)"));
            return Ok(2);
        }
    } else if !SVG_TYPES.contains(&ty) {
        out::err_line(&format!(
            "ERROR: a {ty} chart has no SVG form in this version. This version of Q Kit makes no Excel chart: use --type bar."
        ));
        return Ok(3);
    }
    if ext == ".svg" && a.flag("horizontal") {
        out::line("NOTE: --horizontal applies to the Excel chart only; the SVG keeps vertical bars");
    }
    // write_svg
    let mut ys = m.ys.clone();
    if m.ty == "kpi"
        && let Some(t) = &m.target
    {
        ys.push(t.clone());
    }
    let stype = match m.ty.as_str() {
        "compare" => "bar",
        "kpi" => "line",
        other => other,
    };
    let (w_cm, h_cm) = size_cm(g("size"));
    let mm = |cm: f64| text::py_float(&svg_chart::fmt_g(cm * 10.0)).unwrap_or(cm * 10.0);
    let p = Params {
        data: g("data").to_owned(),
        ty: stype.to_owned(),
        x: g("x").to_owned(),
        y: ys.join(","),
        title: g("title").to_owned(),
        out: out_file.clone(),
        unit: g("unit").to_owned(),
        source: m.source.clone(),
        lang: g("lang").to_owned(),
        tokens: None,
        width_mm: mm(w_cm),
        height_mm: mm(h_cm),
        decimal_comma: false,
        allow_gaps: a.flag("allow-gaps"),
        force: a.flag("force"),
    };
    if let Some(dir) = qlib::fs::abspath(Path::new(&out_file)).parent() {
        std::fs::create_dir_all(dir)?;
    }
    let rc = svg_chart::run(&p)?;
    if rc == 0 {
        out::line(&format!("OK: {out_file} ({}, {} categories, {} series) · {}", m.ty, m.cats, m.series, m.source));
    }
    Ok(rc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_words() {
        assert_eq!(size_cm("ppt"), (33.87, 19.05));
        assert_eq!(words("en")[1], "made");
        assert_eq!(svg_chart::fmt_g(33.87 * 10.0), "338.7");
    }
}
