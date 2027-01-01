//! Port of plugins/q-design/skills/chart/scripts/chart.py @12b54e4d3b0e.
//!
//! One chart from a CSV file: static SVG (bar, line, stacked, compare, kpi, pie, gantt), drawn by `svg_chart` (the Python
//! script loaded `svg_chart.py` of the print skill). The native Excel chart path (openpyxl) is cut:
//! an `.xlsx` request behaves as the Python script did on a machine without
//! openpyxl. Pie, donut and Gantt are SVG here. Excel data files are not read: save the sheet as CSV.
//! Exit: 0 = written, 1 = input error, 2 = usage.

use crate::svg_chart::gantt::Task;
use crate::svg_chart::table::Table;
use crate::svg_chart::{self, Loaded, Params, number};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::time::Clock;
use qlib::{out, text};
use std::path::Path;

const PIE_MAX: usize = 6;

fn words(lang: &str) -> [&'static str; 4] {
    // source, made, pct, cols
    match lang {
        "ja" => ["出典", "作成", "%はデータから計算", "列"],
        "en" => ["Source", "made", "% computed from the data", "columns"],
        _ => ["Nguồn", "tạo", "% tính từ dữ liệu", "cột"],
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

/// The dates of one column as days since 1970-01-01; every bad cell is named.
fn dates(t: &Table, name: &str) -> Result<Vec<i64>, String> {
    let (mut days, mut bad) = (Vec::new(), Vec::new());
    for (k, v) in t.column(name)?.into_iter().enumerate() {
        let raw = v.unwrap_or("");
        match parse_date(raw) {
            Some(d) => days.push(d),
            None => bad.push(format!("column \"{name}\", row {}: not a date YYYY-MM-DD ({})", t.rowno(k), text::repr(raw))),
        }
    }
    if bad.is_empty() { Ok(days) } else { Err(bad.join("\n  ")) }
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

/// Is `path` a file this command reads?
fn check_file(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.is_file() {
        return Err(format!("file not found: {path}"));
    }
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy().to_lowercase())).unwrap_or_default();
    match ext.as_str() {
        ".csv" | ".tsv" => Ok(()),
        ".xlsx" | ".xlsm" => Err(format!(
            "{path} is an Excel file and this version of Q Kit reads CSV only: save the sheet as CSV UTF-8 and use that file"
        )),
        _ => Err(format!("unsupported file type {ext} (use .csv or .tsv)")),
    }
}

/// The rows of a plan and the text of its period.
fn read_plan(a: &args::Args, notes: &mut Vec<String>) -> Result<(Vec<Task>, Vec<String>), String> {
    let g = |n: &str| a.value(n).unwrap_or("");
    let (x, start, end) = (g("x"), g("start"), g("end"));
    if start.is_empty() || end.is_empty() {
        return Err("gantt needs --start and --end".into());
    }
    let t = Table::read(g("data"), &[x, start, end], notes)?;
    let names = t.column(x)?;
    let (s, e) = (dates(&t, start)?, dates(&t, end)?);
    let mut tasks = Vec::new();
    for (k, ((name, sx), ey)) in names.iter().zip(&s).zip(&e).enumerate() {
        if ey < sx {
            return Err(format!("row {}: {end} {} is before {start} {}", t.rowno(k), number::iso(*ey), number::iso(*sx)));
        }
        tasks.push(Task { name: text::strip(name.unwrap_or("")).to_owned(), start: *sx, end: *ey });
    }
    let period = match (s.iter().min(), e.iter().max()) {
        (Some(t0), Some(t1)) => vec![period(*t0, *t1, lang_of(a))],
        _ => Vec::new(),
    };
    Ok((tasks, period))
}

/// The numbers of every other type, after the rules of that type. `p.y` holds the target column too.
fn read_numbers(a: &args::Args, p: &Params, notes: &mut Vec<String>) -> Result<(Loaded, Vec<String>), String> {
    let (ty, ys) = (a.value("type").unwrap_or(""), a.value("y").unwrap_or(""));
    if ys.is_empty() {
        return Err(format!("--y is required for {ty}"));
    }
    let count = ys.split(',').filter(|c| !text::strip(c).is_empty()).count();
    if ty == "kpi" && a.value("target").unwrap_or("").is_empty() {
        return Err("kpi needs --target (a column with the target value)".into());
    }
    if ty == "pie" && count != 1 {
        return Err("pie takes exactly one --y column".into());
    }
    if ty == "compare" && count < 2 {
        return Err("compare needs at least two --y columns (e.g. before,after)".into());
    }
    let d = svg_chart::load(p, notes)?;
    let [_, _, w_pct, _] = words(lang_of(a));
    let mut about = Vec::new();
    if ty == "pie" {
        let cats = d.labels.len();
        if cats > PIE_MAX && !a.flag("many-slices") {
            return Err(format!("pie with {cats} slices is hard to read (max {PIE_MAX}): use --type bar, or --many-slices"));
        }
        if d.series.iter().flatten().any(|x| x.is_some_and(|x| x < 0.0)) {
            return Err("pie cannot show negative values".into());
        }
        about.push(w_pct.to_owned());
    }
    Ok((d, about))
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
        Opt::value("tokens"),
        Opt::value("width-mm"),
        Opt::value("height-mm"),
        Opt::flag("decimal-comma"),
        Opt::flag("horizontal"),
        Opt::value("highlight"),
        Opt::flag("drop-total"),
        Opt::flag("hide-title"),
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
    if a.flag("horizontal") && !matches!(ty, "bar" | "stacked" | "compare") {
        out::err_line("ERROR: --horizontal is for --type bar, stacked or compare only");
        return Ok(2);
    }
    if ty == "gantt" && (!g("highlight").is_empty() || a.flag("drop-total")) {
        out::err_line("ERROR: --highlight and --drop-total are not for --type gantt");
        return Ok(2);
    }
    if Path::new(out_path).exists() && !a.flag("force") {
        out::err_line(&format!("ERROR: {out_path} exists (use another name, or --force to overwrite)"));
        return Ok(2);
    }
    if let Err(e) = check_file(g("data")) {
        return input_error(&e);
    }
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
    let plan = ty == "gantt";
    let mut ys = g("y").to_owned();
    if !g("target").is_empty() {
        ys = format!("{ys},{}", g("target"));
    }
    let (w_cm, h_cm) = size_cm(g("size"));
    let mm = |cm: f64| text::py_float(&svg_chart::fmt_g(cm * 10.0)).unwrap_or(cm * 10.0);
    let (Some(width_mm), Some(height_mm)) =
        (svg_chart::mm_opt(&a, "width-mm", mm(w_cm)), svg_chart::mm_opt(&a, "height-mm", mm(h_cm)))
    else {
        out::err_line("ERROR: --width-mm and --height-mm take a length in mm between 10 and 2000");
        return Ok(2);
    };
    let mut p = Params {
        data: g("data").to_owned(),
        ty: match ty {
            "compare" => "bar",
            "kpi" => "line",
            other => other,
        }
        .to_owned(),
        x: g("x").to_owned(),
        y: ys,
        title: g("title").to_owned(),
        out: out_file.clone(),
        unit: g("unit").to_owned(),
        source: String::new(),
        trace: String::new(),
        lang: lang_of(&a).to_owned(),
        tokens: a.value("tokens").map(str::to_owned),
        width_mm,
        height_mm,
        decimal_comma: a.flag("decimal-comma"),
        allow_gaps: a.flag("allow-gaps"),
        donut: a.flag("donut"),
        horizontal: a.flag("horizontal"),
        highlight: g("highlight").to_owned(),
        drop_total: a.flag("drop-total"),
        hide_title: a.flag("hide-title"),
        force: a.flag("force"),
    };
    let mut notes = Vec::new();
    if plan && a.value("height-mm").is_some() {
        notes.push("--height-mm is not used: the height of a plan follows the number of its tasks".to_owned());
    }
    let read = if plan {
        read_plan(&a, &mut notes).map(|(tasks, about)| (tasks, None, about))
    } else {
        read_numbers(&a, &p, &mut notes).map(|(d, about)| (Vec::new(), Some(d), about))
    };
    for n in &notes {
        out::line(&format!("NOTE: {n}"));
    }
    let (tasks, loaded, about) = match read {
        Ok(r) => r,
        Err(e) => return input_error(&e),
    };
    let used = match &loaded {
        Some(_) => format!("{}, {}", p.x, p.y.split(',').map(text::strip).collect::<Vec<_>>().join(", ")),
        None => format!("{}, {}, {}", p.x, g("start"), g("end")),
    };
    let [w_source, w_made, _, w_cols] = words(lang_of(&a));
    let src = text::strip(a.value("source").unwrap_or("")).to_owned();
    let today = Clock::system().today_iso();
    p.trace = format!("{w_source}: {} · {w_cols}: {used} · {w_made} {today}", svg_chart::basename(g("data")));
    p.source = std::iter::once(src).filter(|s| !s.is_empty()).chain(about).collect::<Vec<_>>().join(" · ");
    if let Some(dir) = qlib::fs::abspath(Path::new(&out_file)).parent() {
        std::fs::create_dir_all(dir)?;
    }
    let rc = match &loaded {
        Some(d) => svg_chart::run_loaded(&p, d)?,
        None => svg_chart::run_gantt(&p, &tasks)?,
    };
    if rc == 0 {
        svg_chart::say_source(a.value("source").unwrap_or(""));
        let (cats, series) = loaded.map_or((tasks.len(), 0), |d| (d.labels.len(), d.ys.len()));
        out::line(&format!("OK: {out_file} ({ty}, {cats} categories, {series} series) · {}", p.trace));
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
    fn the_picture_names_no_file_of_its_own_accord() {
        let drawn = |svg: &str| svg.split("</metadata>").nth(1).unwrap().to_owned();
        let args = ["--type", "bar", "--x", "k", "--y", "v", "--lang", "ja"];
        let (out, (code, svg)) = {
            let (out, r) = { let mut r = (1, String::new()); let o = qlib::out::capture(|| { r = chart(b"k,v\na,1\nb,2\n", &args); r.0 }); (o.0, r) };
            (out, r)
        };
        assert!(code == 0 && out.contains("SOURCE: not on the picture"), "{out}");
        assert!(svg.contains("<metadata>出典: data.csv · 列: k, v · 作成 "), "{svg}");
        assert!(!drawn(&svg).contains("data.csv") && !drawn(&svg).contains("作成") && !drawn(&svg).contains("出典"), "{svg}");
        // what was derived or is missing is still said, and the words of the user stand alone
        let gap = ["--type", "line", "--x", "k", "--y", "v", "--lang", "en", "--allow-gaps"];
        assert!(drawn(&chart(b"k,v\na,0\nb,\nc,2\n", &gap).1).contains(">No data: b<"));
        let named = [&args[..], &["--source", "出典: 窓口記録 2026年11月"]].concat();
        assert!(drawn(&chart(b"k,v\na,1\n", &named).1).contains(">出典: 窓口記録 2026年11月<"));
        let pie = ["--type", "pie", "--x", "k", "--y", "v", "--lang", "en"];
        assert!(drawn(&chart(b"k,v\na,1\nb,3\n", &pie).1).contains(">% computed from the data<"));
    }

    #[test]
    fn the_unit_is_said_once_and_a_cut_scale_is_named() {
        let data = "m;2025 (MWh);2026 (MWh)\nT1;42,6;41,2\nT2;63,8;\nT3;50,2;46,8\n".as_bytes();
        let args = ["--type", "line", "--x", "m", "--y", "2025 (MWh),2026 (MWh)", "--lang", "vi", "--allow-gaps", "--decimal-comma"];
        let (code, svg) = chart(data, &[&args[..], &["--unit", "MWh", "--highlight", "2026 (MWh)"]].concat());
        assert_eq!(code, 0);
        assert!(svg.contains("m, 2025 (MWh), 2026 (MWh) · tạo") && svg.contains(">2025<") && svg.contains(">2026<") && svg.contains("Không có số liệu: T2 (2026) · Trục đứng bắt đầu từ 40"), "{svg}");
        // another unit, or names that would be the same: untouched
        assert!(chart(data, &[&args[..], &["--unit", "kWh"]].concat()).1.contains(">2025 (MWh)<"));
        let twin = b"m;a (t);a\nT1;0;2\nT2;2;3\n";
        let (_, svg) = chart(twin, &["--type", "line", "--x", "m", "--y", "a (t),a", "--unit", "t", "--lang", "en"]);
        assert!(svg.contains(">a (t)<") && !svg.contains("starts at"), "{svg}");
        // the full name of one series is never taken for the other one: the accent is the first palette colour
        let accent = |y: &str| {
            let (_, svg) = chart(twin, &["--type", "line", "--x", "m", "--y", y, "--unit", "t", "--lang", "en", "--highlight", "a (t)"]);
            svg.lines().any(|l| l.contains("#1758c7") && l.contains(">a (t)<"))
        };
        assert!(accent("a (t),a") && accent("a,a (t)"));
        // a series that stops early is tied to its name with dots, not with a line that reads as values
        let args = ["--type", "line", "--x", "m", "--y", "a,b", "--lang", "en", "--allow-gaps"];
        let (_, svg) = chart(b"m,a,b\nT1,5,8\nT2,4,9\x01\nT3,6,\n", &args);
        assert_eq!(svg, "", "a control character is no number");
        let (_, svg) = chart(b"m,a,b\nT1\x01,5,8\nT2,4,9\nT3,6,\n", &args);
        assert!(svg.contains("stroke-dasharray=\"0.01 1.4\"") && !svg.contains('\x01'), "{svg}");
        // a scale that ends below zero is cut as well
        let (_, svg) = chart(b"m,v\nT1,-50\nT2,-48\nT3,-49\n", &["--type", "line", "--x", "m", "--y", "v", "--lang", "en"]);
        assert!(svg.contains("Vertical axis from -50") && svg.contains("without 0"), "{svg}");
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

    /// Every text of the chart apart from every other and inside the picture.
    fn clean(svg: &str) {
        assert_eq!(svg_chart::trouble(svg), Vec::<String>::new());
    }

    #[test]
    fn long_names_never_lie_over_each_other() {
        let bar = ["--type", "bar", "--x", "k", "--y", "v", "--lang"];
        let vi = "k,v\nSai số liệu báo cáo,42\nMẫu in bị lệch,31\nKhông đăng nhập được,28\nLỗi đồng bộ kho,19\nMất phiên làm việc,15\nTìm kiếm chậm,12\nSai phân quyền,9\nTrùng mã hàng,7\nLỗi font tiếng Nhật,5\nKhông gửi được mail,4\nSai múi giờ,3\nKhác,11\n";
        let ja = "k,v\n外部インターフェース設計書の記載漏れ,42\n在庫引当処理のタイミング不正,31\n帳票レイアウト崩れ,28\nログイン認証エラー,19\n";
        let en = "k,v\nInternal information portal phase two,1240\nMeeting room reservation,860\nWarehouse data migration,2100\n";
        for (csv, lang) in [(vi, "vi"), (ja, "ja"), (en, "en")] {
            for extra in [&[][..], &["--horizontal"]] {
                let (code, svg) = chart(csv.as_bytes(), &[&bar[..], &[lang], extra].concat());
                assert_eq!(code, 0);
                clean(&svg);
            }
        }
        // twelve long names: bars to the right, every name on one line, the first row on top
        let (_, svg) = chart(vi.as_bytes(), &[&bar[..], &["vi"]].concat());
        let y = |name: &str| svg.split(&format!(">{name}</text>")).next().and_then(|s| s.rsplit("y=\"").next()).and_then(|s| s.split('"').next()).and_then(text::py_float).unwrap();
        assert!(y("Sai số liệu báo cáo") < y("Khác"));
        assert!(svg.contains("text-anchor=\"end\" fill=\"#162033\">Không đăng nhập được</text>"), "{svg}");
        // short names stay upright, on one line
        let (_, svg) = chart(b"k,v\nA,1\nB,2\n", &[&bar[..], &["en"]].concat());
        assert!(svg.contains("text-anchor=\"middle\" fill=\"#162033\">A</text>"), "{svg}");
        // the same bars side by side with two columns, and stacked
        for ty in ["compare", "stacked"] {
            let csv = "k,a,b\nCổng thông tin nội bộ giai đoạn 2,1240,1385\nHệ thống đặt phòng họp,860,790\nApp chấm công,640,\n";
            let (code, svg) = chart(csv.as_bytes(), &["--type", ty, "--x", "k", "--y", "a,b", "--horizontal", "--allow-gaps"]);
            assert_eq!((code, svg.matches("<title>").count()), (0, 5));
            clean(&svg);
        }
    }

    #[test]
    fn dates_are_thinned_out() {
        for (n, step) in [(6, 1), (10, 2), (12, 2), (60, 0)] {
            let rows: String = (0..n).map(|i| format!("{},{}\n", number::iso(20_605 + i), 100 + i * 7 % 13)).collect();
            for ty in ["line", "bar"] {
                let (code, svg) = chart(format!("k,v\n{rows}").as_bytes(), &["--type", ty, "--x", "k", "--y", "v"]);
                assert_eq!(code, 0);
                clean(&svg);
                let names = svg.matches(">2026-").count();
                match step {
                    0 => assert!((5..=8).contains(&names), "{ty} {n}: {names}"),
                    _ => assert_eq!(names, (n as usize).div_ceil(step), "{ty} {n}"),
                }
                // every point is drawn, with or without a name
                assert_eq!(svg.matches("</title></").count(), n as usize, "{ty} {n}");
            }
        }
    }

    #[test]
    fn names_of_lines_that_end_together() {
        let csv = "m,Miền Bắc,Miền Trung,Miền Nam,Tây Nguyên,Xuất khẩu\nT1,40,38,42,35,90\nT2,47,46,48,45,95\n";
        let ys = "Miền Bắc,Miền Trung,Miền Nam,Tây Nguyên,Xuất khẩu";
        let (code, svg) = chart(csv.as_bytes(), &["--type", "line", "--x", "m", "--y", ys]);
        assert_eq!(code, 0);
        clean(&svg);
        assert!(ys.split(',').all(|y| svg.contains(&format!(">{y}</text>"))));
    }

    #[test]
    fn separators_and_marks_of_the_file() {
        let run = |csv: &str, extra: &[&str]| {
            let mut out = (0, String::new());
            let (said, _, _) = qlib::out::capture(|| {
                out = chart(csv.as_bytes(), &[&["--type", "bar", "--x", "k", "--y", "v"][..], extra].concat());
                out.0
            });
            (out.0, out.1.split("<desc").nth(1).unwrap_or("").split(['>', '<']).nth(1).unwrap_or("").to_owned(), said)
        };
        for (csv, want, note) in [
            ("k;v\nA;1.240,5\nB;980\n", "v: A 1240.5, B 980", "separated by semicolons"),
            ("k\tv\nA\t1,240.5\nB\t980\n", "v: A 1240.5, B 980", "separated by tabs"),
            ("\u{feff}k,v\nA,\"1,240\"\nB,\"2,100\"\n", "v: A 1240, B 2100", "\"1,240\" was read as 1240 (assumed"),
            // whatever the other cells say: 1.240 beside 2.5 may still be a thousand
            ("k,v\nA,1.240\nB,2.5\n", "v: A 1.240, B 2.5", "if the point separates thousands, remove it in a copy"),
            ("k;v\nA;1.240\nB;2.5\n", "v: A 1.240, B 2.5", "\"1.240\" was read as 1.240 (assumed"),
            ("k,v\nA,\"1,240\"\nB,2.5\n", "v: A 1240, B 2.5", "is the decimal mark, write a point there"),
            // the extra cell is empty, the number is still cut in two
            ("k,v,n\nA,1,240,\n", "v: A 1", "row 2: more cells than the header has (3)"),
            ("k,v,n\nA,1,240,\nB,2,380,\n", "v: A 1, B 2", "row 2, 3: more cells"),
            ("k,v,n\nA,1,x\nB,2,x,\n", "v: A 1, B 2", "row 3: more cells"),
            ("k,v\nA,1.240\nB,2.100\n", "v: A 1.240, B 2.100", "\"1.240\" was read as 1.240 (assumed"),
            ("k;v\nA;1.240\nB;2.100\n", "v: A 1240, B 2100", "\"1.240\" was read as 1240 (assumed"),
            ("k;v\nA;1.240\nB;2.100\n", "v: A 1240, B 2100", "is the decimal mark, write a comma there"),
            ("k;v\nA;1,240\nB;2,100\n", "v: A 1.240, B 2.100", "separates thousands, remove it in a copy"),
            ("k,v\nA,\"0,5\"\nB,\"1,25\"\n", "v: A 0.5, B 1.25", "\"0,5\" were read as 0.5"),
        ] {
            let (code, desc, said) = run(csv, &[]);
            assert_eq!((code, desc.as_str()), (0, want), "{csv}");
            assert!(said.contains(note), "{said}");
            assert_eq!(note.is_empty(), !said.contains("NOTE"), "{said}");
        }
        assert_eq!(run("k,v\nA,1.240\nB,2.100\n", &["--decimal-comma"]).1, "v: A 1240, B 2100");
        // plain files say nothing
        assert!(!run("k,v\nA,1240\nB,12.5\n", &[]).2.contains("NOTE"));
    }

    #[test]
    fn every_bad_cell_in_one_run() {
        let csv = b"k,v\nA,n/a\nB,2\nC,\nD,12%\n";
        let (_, err, code) = qlib::out::capture(|| chart(csv, &["--type", "bar", "--x", "k", "--y", "v"]).0);
        assert_eq!(code, 1);
        for part in ["3 cells cannot be drawn", "row 2: not a number ('n/a')", "row 4: empty cell", "row 5: not a number ('12%')"] {
            assert!(err.contains(part), "{err}");
        }
        // `1,240` without quotes makes a cell too many; it is never read as 1
        let (_, err, code) = qlib::out::capture(|| chart(b"k,v\nA,1,240\n", &["--type", "bar", "--x", "k", "--y", "v"]).0);
        assert!(code == 1 && err.contains("row 2: more cells than the header"), "{err}");
    }

    #[test]
    fn total_row_and_highlight() {
        let csv = "k,v\nA,1\nB,2\nTổng cộng,3\n".as_bytes();
        let args = ["--type", "bar", "--x", "k", "--y", "v"];
        let (said, _, _) = qlib::out::capture(|| chart(csv, &args).0);
        assert!(said.contains("NOTE: row 4 \"Tổng cộng\" looks like a total"), "{said}");
        let (code, svg) = chart(csv, &[&args[..], &["--drop-total"]].concat());
        assert!(code == 0 && svg.contains("v: A 1, B 2</desc>") && svg.contains("không vẽ dòng: Tổng cộng"), "{svg}");
        // asked for a total row that is not found: said, whatever the row is called
        for (csv, note) in [("k,v\nA,1\nB,2\nTổng cộng (A+B),3\n", true), ("k,v\nA,1\n合計,1\n", false)] {
            let (said, _, _) = qlib::out::capture(|| chart(csv.as_bytes(), &[&args[..], &["--drop-total"]].concat()).0);
            assert_eq!(said.contains("NOTE: --drop-total found no total row in column \"k\""), note, "{said}");
        }
        assert!(!qlib::out::capture(|| chart(b"k,v\nA,1\n", &args).0).0.contains("NOTE"));
        let (code, svg) = chart(b"k,v\nA,1\nB,2\nC,3\n", &[&args[..], &["--highlight", "B"]].concat());
        let bars = |c: &str| svg.matches(&format!("fill=\"{c}\"><title>")).count();
        assert_eq!((code, bars("#1758c7"), bars("#77849b")), (0, 1, 2));
        assert_eq!(chart(b"k,v\nA,1\n", &[&args[..], &["--highlight", "Z"]].concat()), (1, String::new()));
    }

    #[test]
    fn title_and_size_options() {
        let args = ["--type", "bar", "--x", "k", "--y", "v", "--width-mm", "120", "--height-mm", "70"];
        let (code, svg) = chart(b"k,v\nA,1\n", &args);
        assert!(code == 0 && svg.contains("viewBox=\"0 0 120 70\"") && svg.contains(">T</text>"));
        let (_, svg) = chart(b"k,v\nA,1\n", &[&args[..], &["--hide-title"]].concat());
        assert!(!svg.contains(">T</text>") && svg.contains(">T</title>"));
        assert_eq!(chart(b"k,v\nA,1\n", &[&args[..6], &["--width-mm", "0"]].concat()).0, 2);
        assert_eq!(chart(b"k,v\nA,1\n", &["--type", "line", "--x", "k", "--y", "v", "--horizontal"]).0, 2);
        // one thickness, also beside a name of two lines; a height that is not enough is said
        let csv = "k,v\nHải Phòng,12\nTrung tâm phân phối khu vực miền Trung và Tây Nguyên (kho lạnh),30\n倉庫,22\n";
        for (height, note) in [("30", true), ("90", false)] {
            let mut svg = String::new();
            let (said, _, code) = qlib::out::capture(|| {
                let r = chart(csv.as_bytes(), &["--type", "bar", "--x", "k", "--y", "v", "--horizontal", "--height-mm", height]);
                svg = r.1;
                r.0
            });
            let mut thick: Vec<&str> = svg.split("<rect ").filter(|r| r.contains("<title>")).filter_map(|r| r.split("height=\"").nth(1)?.split('"').next()).collect();
            assert_eq!((code, thick.len()), (0, 3));
            thick.dedup();
            assert_eq!(thick.len(), 1, "{thick:?}");
            assert_eq!(said.contains("mm of height, more than the 30 mm"), note, "{said}");
        }
    }

    #[test]
    fn a_missing_value_is_said_on_its_row() {
        let csv = "k,v\nA,1\nB,\nC,3\n".as_bytes();
        let args = ["--type", "bar", "--x", "k", "--y", "v", "--horizontal", "--allow-gaps"];
        for (lang, said) in [("vi", "không có số liệu"), ("ja", "データなし"), ("en", "no data")] {
            let (code, svg) = chart(csv, &[&args[..], &["--lang", lang]].concat());
            assert_eq!((code, svg.matches(&format!(">{said}</text>")).count()), (0, 1), "{svg}");
            // the row says it, so the note does not; each bar has its value, so there is no scale
            assert!(!svg.contains("(1)") && svg.matches("<line ").count() == 1 && !svg.contains("text-anchor=\"middle\""), "{svg}");
        }
        // upright bars name it in the note
        let (_, svg) = chart(csv, &["--type", "bar", "--x", "k", "--y", "v", "--allow-gaps", "--lang", "en"]);
        assert!(svg.contains("No data: B") && !svg.contains(">no data<"), "{svg}");
        // several series and stacks keep their scale; a stack cannot show the gap
        let two = b"k,a,b\nA,1,2\nB,2,\n";
        let (_, svg) = chart(two, &["--type", "bar", "--x", "k", "--y", "a,b", "--horizontal", "--allow-gaps", "--lang", "en"]);
        assert!(svg.contains(">no data</text>") && svg.contains("text-anchor=\"middle\"") && !svg.contains("No data"), "{svg}");
        let (_, svg) = chart(two, &["--type", "stacked", "--x", "k", "--y", "a,b", "--horizontal", "--allow-gaps", "--lang", "en"]);
        assert!(svg.contains("No data: B (b)"), "{svg}");
        let many = b"k,v\nA,\nB,\nC,\nD,\nE,3\n";
        let (_, svg) = chart(many, &["--type", "bar", "--x", "k", "--y", "v", "--allow-gaps", "--lang", "en"]);
        assert!(svg.contains("No data: 4 of 5 values"), "{svg}");
    }

    #[test]
    fn sizes_and_words() {
        assert_eq!(size_cm("ppt"), (33.87, 19.05));
        assert_eq!(words("en")[1], "made");
        assert_eq!(svg_chart::fmt_g(33.87 * 10.0), "338.7");
    }
}
