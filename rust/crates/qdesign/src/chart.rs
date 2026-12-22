//! Port of plugins/q-design/skills/chart/scripts/chart.py @12b54e4d3b0e (RS-14).
//!
//! One chart from a CSV file: static SVG (bar, line, stacked, compare, kpi, pie, gantt), drawn by `svg_chart` (the Python
//! script loaded `svg_chart.py` of the print skill). The native Excel chart path (openpyxl) is cut (CHOICE-5 of the
//! plan, `03-commands-table.md`): an `.xlsx` request behaves as the Python script did on a machine without
//! openpyxl. Pie, donut and Gantt are SVG here (DE-12). Excel data files are not read: save the sheet as CSV.
//! Exit: 0 = written, 1 = input error, 2 = usage.

use crate::svg_chart::gantt::Task;
use crate::svg_chart::{self, Params, number};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::time::Clock;
use qlib::{out, text};
use std::path::Path;

const PIE_MAX: usize = 6;

fn words(lang: &str) -> [&'static str; 5] {
    // source, made, gaps, pct, cols
    match lang {
        "ja" => ["出典", "作成", "空欄は描画なし", "%はデータから計算", "列"],
        "en" => ["Source", "made", "empty cells not drawn", "% computed from the data", "columns"],
        _ => ["Nguồn", "tạo", "ô trống không vẽ", "% tính từ dữ liệu", "cột"],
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

    /// `dates()` as days since 1970-01-01.
    fn dates(&self, name: &str) -> Result<Vec<i64>, String> {
        let cells = self.column(name)?.into_iter().enumerate();
        cells
            .map(|(k, v)| {
                let raw = v.unwrap_or("");
                parse_date(raw).ok_or_else(|| {
                    format!("column \"{name}\", row {}: not a date YYYY-MM-DD ({})", self.rowno(k), text::repr(raw))
                })
            })
            .collect()
    }
}

/// Period of a plan for the note.
fn period(t0: i64, t1: i64, lang: &str) -> String {
    let (a, b) = (number::iso(t0), number::iso(t1));
    match lang {
        "ja" => format!("期間 {a}〜{b}（終了日を含む）"),
        "en" => format!("{a} to {b}, end dates included"),
        _ => format!("từ {a} đến {b}, tính cả ngày cuối"),
    }
}

/// A date that reads one way only: `2026-06-01`, `20260601`, `2026/6/1` (Excel in Japanese), `2026年6月1日`; a time
/// after it is ignored. `01/06/2026` is refused: day and month cannot be told apart.
fn parse_date(raw: &str) -> Option<i64> {
    let head = text::strip(raw).split([' ', 'T']).next()?;
    let plain = head.replace(['年', '月'], "-").replace('日', "").replace('/', "-");
    let parts: Vec<&str> = plain.split('-').collect();
    let (y, m, d) = match parts.as_slice() {
        [all] if all.len() == 8 => (all.get(..4)?, all.get(4..6)?, all.get(6..)?),
        [y, m, d] if y.len() == 4 && matches!(m.len(), 1 | 2) && matches!(d.len(), 1 | 2) => (*y, *m, *d),
        _ => return None,
    };
    let num = |s: &str| s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse::<i64>().ok()).flatten();
    let (y, m, d) = (num(y)?, num(m)?, num(d)?);
    let day = number::days_from_civil(y, m, d);
    // 30 February comes back as another date
    (number::civil(day) == (y, m, d)).then_some(day)
}

fn read_table(path: &str) -> Result<Table, String> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err(format!("file not found: {path}"));
    }
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
    match ext.as_str() {
        ".csv" => {
            let (src, enc) = svg_chart::read_csv_text(path)?;
            svg_chart::say_encoding(path, enc);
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
    /// The rows of a plan (`gantt` only).
    tasks: Vec<Task>,
}

fn build_model(a: &args::Args) -> Result<Model, String> {
    let g = |n: &str| a.value(n).unwrap_or("");
    let (data, ty, lang) = (g("data"), g("type"), lang_of(a));
    let t = read_table(data)?;
    let [w_source, w_made, w_gaps, w_pct, w_cols] = words(lang);
    let mut tasks = Vec::new();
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
        for (k, ((name, sx), ey)) in names.iter().zip(&s).zip(&e).enumerate() {
            if ey < sx {
                return Err(format!(
                    "row {}: {end} {} is before {start} {}",
                    t.rowno(k),
                    number::iso(*ey),
                    number::iso(*sx)
                ));
            }
            tasks.push(Task { name: text::strip(name.unwrap_or("")).to_owned(), start: *sx, end: *ey });
        }
        if let (Some(t0), Some(t1)) = (s.iter().min(), e.iter().max()) {
            notes.push(period(*t0, *t1, lang));
        }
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
        tasks,
    })
}

const SPEC: Spec = Spec::new(
    "q design chart",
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
        Opt::flag("donut"),
        Opt::flag("force"),
    ],
    &[],
);

fn lang_of(a: &args::Args) -> &str {
    a.value("lang").unwrap_or("vi")
}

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
        return Err(QErr::usage(format!("q design chart: the following arguments are required: {}", missing.join(", "))));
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
    if a.flag("donut") && ty != "pie" {
        out::err_line("ERROR: --donut is for --type pie only");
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
        out_file = format!("{}.svg", &out_path[..out_path.len() - 5]);
        out::line(&format!(
            "FALLBACK: this version makes no Excel chart, so the chart is written as SVG instead: {out_file}"
        ));
        if Path::new(&out_file).exists() && !a.flag("force") {
            out::err_line(&format!("ERROR: {out_file} exists (use another name, or --force to overwrite)"));
            return Ok(2);
        }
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
        lang: lang_of(&a).to_owned(),
        tokens: None,
        width_mm: mm(w_cm),
        height_mm: mm(h_cm),
        decimal_comma: false,
        allow_gaps: a.flag("allow-gaps"),
        donut: a.flag("donut"),
        force: a.flag("force"),
    };
    if let Some(dir) = qlib::fs::abspath(Path::new(&out_file)).parent() {
        std::fs::create_dir_all(dir)?;
    }
    let plan = m.ty == "gantt";
    let rc = if plan { svg_chart::run_gantt(&p, &m.tasks)? } else { svg_chart::run(&p)? };
    if rc == 0 {
        out::line(&format!("OK: {out_file} ({}, {} categories, {} series) · {}", m.ty, m.cats, m.series, m.source));
    }
    Ok(rc)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Run `q design chart` on a CSV file; returns the exit code and the SVG.
    fn chart(csv: &[u8], args: &[&str]) -> (i32, String) {
        let dir = qlib::fs::temp_dir("q-chart-test-").unwrap();
        let (data, svg) = (dir.join("data.csv"), dir.join("out.svg"));
        std::fs::write(&data, csv).unwrap();
        let mut argv: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
        argv.extend(["--title".into(), "T".into(), "--data".into(), data.display().to_string()]);
        argv.extend(["--out".into(), svg.display().to_string()]);
        let code = main(&argv).unwrap();
        let made = std::fs::read_to_string(&svg).unwrap_or_default();
        std::fs::remove_dir_all(&dir).unwrap();
        (code, made)
    }

    const PLAN: [&str; 8] = ["--type", "gantt", "--x", "task", "--start", "from", "--end", "to"];

    #[test]
    fn numbers_in_the_marks_of_the_language() {
        let csv = b"k,v\na,1234567\nb,2500000\nc,120.5\n";
        let (code, svg) = chart(csv, &["--type", "bar", "--x", "k", "--y", "v", "--unit", "kg"]);
        assert_eq!(code, 0);
        for text in [">1.234.567<", ">2.500.000<", ">120,5<", ">Đơn vị: kg<", "v: a 1234567, b 2500000, c 120.5</desc>"] {
            assert!(svg.contains(text), "{text} not in {svg}");
        }
        let (_, svg) = chart(csv, &["--type", "bar", "--x", "k", "--y", "v", "--lang", "ja"]);
        assert!(svg.contains(">1,234,567<") && svg.contains(">120.5<") && svg.contains("IPAexGothic"), "{svg}");
    }

    #[test]
    fn ids_of_two_charts_differ() {
        let args = ["--type", "bar", "--x", "k", "--y", "v"];
        let (one, two) = (chart(b"k,v\na,1\n", &args).1, chart(b"k,v\na,2\n", &args).1);
        let ids = |s: &str| -> Vec<String> {
            s.split(" id=\"").skip(1).map(|t| t.split('"').next().unwrap_or("").to_owned()).collect()
        };
        assert_eq!(ids(&one).len(), 2);
        assert!(ids(&one).iter().all(|i| !ids(&two).contains(i)));
        assert!(one.contains(&format!("aria-labelledby=\"{}\"", ids(&one).join(" "))));
    }

    #[test]
    fn japanese_encodings() {
        // 部署,件数 / 営業,1200 / 開発,800 in Shift_JIS, as Excel in Japanese saves it
        let sjis = b"\x95\x94\x8f\x90,\x8c\x8f\x90\x94\r\n\x89\x63\x8b\xc6,1200\r\n\x8a\x4a\x94\xad,800\r\n";
        let (code, svg) = chart(sjis, &["--type", "bar", "--x", "部署", "--y", "件数", "--lang", "ja"]);
        assert_eq!(code, 0);
        assert!(svg.contains("件数: 営業 1200, 開発 800</desc>") && svg.contains(">1,200<"), "{svg}");
        assert!(!svg.contains('\u{fffd}'));
        // binary, and a Latin-1 file: refused, nothing written
        for bad in [&b"k,v\n\0\x01,1\n"[..], b"k,v\ncaf\xe9,1\n"] {
            assert_eq!(chart(bad, &["--type", "bar", "--x", "k", "--y", "v"]), (1, String::new()));
        }
    }

    #[test]
    fn pie_and_donut() {
        let args = ["--type", "pie", "--x", "k", "--y", "v"];
        let (code, svg) = chart(b"k,v\na,3000\nb,1000\n", &args);
        assert_eq!(code, 0);
        assert!(svg.contains("<desc") && svg.contains("v: a 3000 (75,0%), b 1000 (25,0%)"), "{svg}");
        assert!(svg.contains(">3.000 · 75,0%<") && svg.contains("% tính từ dữ liệu") && svg.contains("<title id="));
        assert_eq!(svg.matches("<path ").count(), 2);
        let (_, ring) = chart(b"k,v\na,3000.5\nb,1000\n", &[&args[..], &["--donut"]].concat());
        assert!(ring.contains(">Tổng<") && ring.contains(">4.000,5<"), "{ring}");
        // one slice is a full circle: an arc from a point to itself draws nothing
        assert!(chart(b"k,v\na,3\nb,0\n", &args).1.contains("<circle "));
        for bad in [&b"k,v\na,-1\nb,2\n"[..], b"k,v\na,0\n", b"k,v\na,1\nb,1\nc,1\nd,1\ne,1\nf,1\ng,1\n"] {
            assert_eq!(chart(bad, &args), (1, String::new()));
        }
        assert_eq!(chart(b"k,v\na,1\n", &["--type", "bar", "--x", "k", "--y", "v", "--donut"]).0, 2);
    }

    #[test]
    fn gantt() {
        let csv = b"task,from,to\nplan,2026-06-01,2026-06-12\ngo live,2026/6/15,20260615\n";
        let (code, svg) = chart(csv, &PLAN);
        assert_eq!(code, 0);
        for text in [
            "plan: 2026-06-01 – 2026-06-12; go live: 2026-06-15 – 2026-06-15</desc>",
            ">01/06 – 12/06<",
            ">15/06<",
            "từ 2026-06-01 đến 2026-06-15",
        ] {
            assert!(svg.contains(text), "{text} not in {svg}");
        }
        let (_, long) = chart(b"task,from,to\nplan,2026-11-01,2027-12-15\n", &PLAN);
        assert!(long.contains(">01/11/2026 – 15/12/2027<"), "{long}");
        // end before start, a day that does not exist, day and month in an unknown order, no rows
        for row in ["2026-06-02,2026-06-01\n", "2026-02-30,2026-03-01\n", "01/06/2026,2026-06-03\n"] {
            assert_eq!(chart(format!("task,from,to\nplan,{row}").as_bytes(), &PLAN), (1, String::new()));
        }
        assert_eq!(chart(b"task,from,to\n", &PLAN).0, 1);
    }

    #[test]
    fn sizes_and_words() {
        assert_eq!(size_cm("ppt"), (33.87, 19.05));
        assert_eq!(words("en")[1], "made");
        assert_eq!(svg_chart::fmt_g(33.87 * 10.0), "338.7");
    }
}
