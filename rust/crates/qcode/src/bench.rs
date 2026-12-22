//! Port of plugins/q-code/skills/perf/scripts/bench.py @63d48b77d079 (RS-12).
//!
//! `run` times a command (dry run unless `--apply`); `compare` checks two results; `top` (new in 4.0.0) lists the
//! hottest entries of a profiler text. Also holds
//! `json_error`, the text `json.loads` gives for bad input (`golden_diff` prints it too).

use crate::go_check::{cap, float_opt, spawn_error_text, usage_error, wait_child};
use crate::shortcuts::{os_error_text, write_new};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{num, obj, out, re_static, text};
use std::process::{Command, Stdio};
use std::time::Instant;

const PROG: &str = "q code bench";
const RUN: Spec = Spec::new(
    "q code bench run",
    &[
        Opt::value("runs").int(),
        Opt::value("warmup").int(),
        Opt::value("timeout"),
        Opt::value("out"),
        Opt::flag("json"),
        Opt::flag("apply"),
    ],
    &[],
);
const COMPARE: Spec = Spec::new(
    "q code bench compare",
    &[Opt::value("threshold"), Opt::flag("json")],
    &[Pos::one("base"), Pos::one("new")],
);

fn dumps(v: &Value) -> String {
    pyjson::dumps(v, pyjson::Opts::default())
}

// ---- json.loads error text (TODO(qlib): move) ----

struct Scan<'a> {
    c: &'a [char],
}

type Bad = (&'static str, usize);

impl Scan<'_> {
    fn ws(&self, mut i: usize) -> usize {
        while matches!(self.c.get(i), Some(' ' | '\t' | '\n' | '\r')) {
            i += 1;
        }
        i
    }
    /// A string that starts at the quote `start`; the index after it.
    fn string(&self, start: usize) -> Result<usize, Bad> {
        let open = ("Unterminated string starting at", start);
        let mut i = start + 1;
        loop {
            match *self.c.get(i).ok_or(open)? {
                '"' => return Ok(i + 1),
                '\\' => match *self.c.get(i + 1).ok_or(open)? {
                    'u' => {
                        let hex = self.c.get(i + 2..i + 6).is_some_and(|h| h.iter().all(char::is_ascii_hexdigit));
                        if !hex {
                            return Err(("Invalid \\uXXXX escape", i + 1));
                        }
                        i += 6;
                    }
                    '"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't' => i += 2,
                    _ => return Err(("Invalid \\escape", i)),
                },
                x if u32::from(x) < 0x20 => return Err(("Invalid control character at", i)),
                _ => i += 1,
            }
        }
    }
    fn digits(&self, mut i: usize) -> usize {
        while self.c.get(i).is_some_and(char::is_ascii_digit) {
            i += 1;
        }
        i
    }
    /// One value at `i`; the index after it.
    fn value(&self, i: usize, depth: usize) -> Result<usize, Bad> {
        let none = ("Expecting value", i);
        if depth > 200 {
            return Err(none);
        }
        let word = |w: &str| w.chars().enumerate().all(|(k, x)| self.c.get(i + k) == Some(&x)).then(|| i + w.len());
        match self.c.get(i) {
            Some('"') => self.string(i),
            Some('{') => self.object(i + 1, depth),
            Some('[') => self.array(i + 1, depth),
            _ => {
                if let Some(end) = ["null", "true", "false", "NaN", "Infinity", "-Infinity"].iter().find_map(|w| word(w)) {
                    return Ok(end);
                }
                let mut j = if self.c.get(i) == Some(&'-') { i + 1 } else { i };
                match self.c.get(j) {
                    Some('0') => j += 1,
                    Some('1'..='9') => j = self.digits(j),
                    _ => return Err(none),
                }
                if self.c.get(j) == Some(&'.') && self.digits(j + 1) > j + 1 {
                    j = self.digits(j + 1);
                }
                if matches!(self.c.get(j), Some('e' | 'E')) {
                    let k = if matches!(self.c.get(j + 1), Some('+' | '-')) { j + 2 } else { j + 1 };
                    if self.digits(k) > k {
                        j = self.digits(k);
                    }
                }
                Ok(j)
            }
        }
    }
    fn object(&self, mut i: usize, depth: usize) -> Result<usize, Bad> {
        i = self.ws(i);
        if self.c.get(i) == Some(&'}') {
            return Ok(i + 1);
        }
        loop {
            if self.c.get(i) != Some(&'"') {
                return Err(("Expecting property name enclosed in double quotes", i));
            }
            i = self.ws(self.string(i)?);
            if self.c.get(i) != Some(&':') {
                return Err(("Expecting ':' delimiter", i));
            }
            i = self.ws(self.value(self.ws(i + 1), depth + 1)?);
            match self.c.get(i) {
                Some('}') => return Ok(i + 1),
                Some(',') => i = self.ws(i + 1),
                _ => return Err(("Expecting ',' delimiter", i)),
            }
        }
    }
    fn array(&self, mut i: usize, depth: usize) -> Result<usize, Bad> {
        i = self.ws(i);
        if self.c.get(i) == Some(&']') {
            return Ok(i + 1);
        }
        loop {
            i = self.ws(self.value(i, depth + 1)?);
            match self.c.get(i) {
                Some(']') => return Ok(i + 1),
                Some(',') => i = self.ws(i + 1),
                _ => return Err(("Expecting ',' delimiter", i)),
            }
        }
    }
}

/// `str(JSONDecodeError)` for `s`; `None` when Python's decoder accepts the text.
pub(crate) fn json_error(s: &str) -> Option<String> {
    let c: Vec<char> = s.chars().collect();
    let scan = Scan { c: &c };
    let bad = if c.first() == Some(&'\u{feff}') {
        Some(("Unexpected UTF-8 BOM (decode using utf-8-sig)", 0))
    } else {
        match scan.value(scan.ws(0), 0) {
            Ok(end) => Some(("Extra data", scan.ws(end))).filter(|(_, p)| *p != c.len()),
            Err(e) => Some(e),
        }
    };
    bad.map(|(msg, pos)| {
        let before = c.get(..pos).unwrap_or(&c);
        let line = before.iter().filter(|&&x| x == '\n').count() + 1;
        let col = before.iter().rev().take_while(|&&x| x != '\n').count() + 1;
        format!("{msg}: line {line} column {col} (char {pos})")
    })
}

// ---- bench ----

/// `(times in ms, failure text)`.
fn measure(command: &[String], runs: i64, warmup: i64, timeout: f64) -> std::io::Result<(Vec<f64>, Option<String>)> {
    let mut times = Vec::new();
    for index in 0..warmup.saturating_add(runs) {
        let start = Instant::now();
        let mut c = Command::new(command.first().map_or("", String::as_str));
        c.args(command.iter().skip(1)).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = c.spawn()?;
        let Some(code) = wait_child(&mut child, timeout, || true)? else {
            return Ok((times, Some("timeout".to_owned())));
        };
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        if code != 0 {
            return Ok((times, Some(code.to_string())));
        }
        if index >= warmup {
            times.push(elapsed);
        }
    }
    Ok((times, None))
}

fn median(times: &[f64]) -> f64 {
    let mut v = times.to_vec();
    v.sort_by(f64::total_cmp);
    let mid = v.len() / 2;
    let at = |i: usize| v.get(i).copied().unwrap_or(0.0);
    if v.len() % 2 == 1 { at(mid) } else { (at(mid.saturating_sub(1)) + at(mid)) / 2.0 }
}

fn cmd_run(argv: &[String]) -> Result<i32, QErr> {
    // `nargs=argparse.REMAINDER`: the command starts at the first word that is no option of `run`.
    let mut at = 0;
    while let Some(w) = argv.get(at) {
        if w == "--" || w.len() < 2 || !w.starts_with('-') {
            break;
        }
        let takes = w.strip_prefix("--").is_some_and(|n| {
            !n.contains('=') && ["runs", "warmup", "timeout", "out"].iter().any(|o| o.starts_with(n))
        });
        at += if takes { 2 } else { 1 };
    }
    let (opts, rest) = argv.split_at(at.min(argv.len()));
    let Some(a) = args::parse(&RUN, opts)? else { return Ok(0) };
    let timeout = float_opt(&a, "q code bench run", "timeout", 300.0)?;
    let runs = a.int("runs").unwrap_or(5);
    let warmup = a.int("warmup").unwrap_or(1);
    let command = match rest.split_first() {
        Some((first, tail)) if first == "--" => tail,
        _ => rest,
    };
    if command.is_empty() {
        return Ok(usage_error("no command given", "put the command after --, e.g. q code bench run --runs 5 -- python app.py"));
    }
    if runs < 1 || warmup < 0 || timeout <= 0.0 {
        return Ok(usage_error(
            "runs must be >= 1, warmup >= 0, timeout > 0",
            "pass sane numbers, e.g. --runs 5 --warmup 1",
        ));
    }
    let out_file = a.value("out").filter(|o| !o.is_empty());
    if let Some(o) = out_file.filter(|o| std::path::Path::new(o).exists()) {
        return Ok(usage_error(
            &format!("{o} already exists"),
            "choose a new --out file name; results are never overwritten",
        ));
    }
    let command_json = Value::from(command.to_vec());
    if !a.flag("apply") {
        out::line(&format!("DRY RUN: would run {}  ({warmup} warm-up + {runs} timed)", dumps(&command_json)));
        out::line("Next: add --apply to run it.");
        return Ok(0);
    }
    let (times, bad) = match measure(command, runs, warmup, timeout) {
        Ok(r) => r,
        Err(e) => {
            let program = command.first().map_or("", String::as_str);
            return Ok(usage_error(
                &format!("cannot start the command: {}", spawn_error_text(&e, program)),
                "check the program name or path",
            ));
        }
    };
    if let Some(bad) = bad {
        out::line(&format!(
            "FAIL: the command did not finish cleanly ({bad}) after {} timed runs\nFix: make the command exit 0 before timing it; a failing command gives meaningless numbers.",
            times.len()
        ));
        return Ok(1);
    }
    let r3 = |x: f64| pyjson::f64_value(num::round_n(x, 3));
    let (med, min, max) = (
        median(&times),
        times.iter().copied().fold(f64::INFINITY, f64::min),
        times.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    );
    let result = obj! {
        "tool" => "bench.py", // value of the JSON format, not a command
        "command" => command_json,
        "warmup" => warmup,
        "median_ms" => r3(med),
        "min_ms" => r3(min),
        "max_ms" => r3(max),
        "runs" => times.len(),
        "times_ms" => Value::Array(times.iter().map(|&t| r3(t)).collect())
    };
    if let Some(path) = out_file {
        // A file that cannot be created ended the script with a traceback (exit 1).
        let body = pyjson::dumps(&result, pyjson::Opts::default().indent(2)) + "\n";
        write_new(path, &body).map_err(|e| QErr::failed(os_error_text(&e, path)))?;
    }
    if a.flag("json") {
        out::line(&cap(&dumps(&result), "--out FILE for the full result"));
    } else {
        out::line(&format!(
            "PASS: median {:.1} ms, min {:.1} ms, max {:.1} ms over {} runs",
            num::round_n(med, 3),
            num::round_n(min, 3),
            num::round_n(max, 3),
            times.len()
        ));
        if let Some(path) = out_file {
            out::line(&format!("Result file: {path}"));
        }
    }
    Ok(0)
}

/// `(median_ms as written, its value)`; `Err` = the reason `load` printed.
fn load(path: &str) -> Result<(Value, f64), String> {
    let bytes = std::fs::read(path).map_err(|e| os_error_text(&e, path))?;
    let s = String::from_utf8(bytes).map_err(|e| format!("'utf-8' codec can't decode: {}", e.utf8_error()))?;
    let s = qlib::fs::universal_newlines(&s);
    let data = pyjson::loads(&s).map_err(|e| json_error(&s).unwrap_or(e.msg))?;
    let v = data.get("median_ms").cloned().unwrap_or(Value::Null);
    let x = v.as_f64().or_else(|| v.as_bool().map(|b| f64::from(u8::from(b))));
    x.map(|x| (v, x)).ok_or_else(|| "no median_ms".to_owned())
}

fn cmd_compare(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&COMPARE, argv)? else { return Ok(0) };
    let threshold = float_opt(&a, "q code bench compare", "threshold", 10.0)?;
    let mut both = Vec::new();
    for name in ["base", "new"] {
        let path = a.pos(name).unwrap_or_default();
        match load(path) {
            Ok(v) => both.push(v),
            Err(why) => {
                return Ok(usage_error(
                    &format!("cannot read {path} as a q code bench result ({why})"),
                    "pass files written by `q code bench run --out`",
                ));
            }
        }
    }
    let Ok([(base_v, base), (new_v, new)]) = <[(Value, f64); 2]>::try_from(both) else { return Ok(2) };
    if threshold < 0.0 {
        return Ok(usage_error("threshold must be >= 0", "use e.g. --threshold 10"));
    }
    if base <= 0.0 {
        return Ok(usage_error("base median is 0", "re-measure with a command that takes measurable time"));
    }
    let change = (new - base) / base * 100.0;
    let regressed = change > threshold;
    let verdict = if regressed { "FAIL" } else { "PASS" };
    if a.flag("json") {
        let result = obj! {
            "base_median_ms" => base_v,
            "new_median_ms" => new_v,
            "change_percent" => pyjson::f64_value(num::round_n(change, 2)),
            "threshold_percent" => pyjson::f64_value(threshold),
            "result" => verdict
        };
        out::line(&cap(&dumps(&result), "--out FILE for the full result"));
    } else {
        out::line(&format!(
            "{verdict}: median {base:.1} ms -> {new:.1} ms ({change:+.1}%, threshold {threshold:.1}%)"
        ));
        if regressed {
            out::line("Fix: find what slowed it down (one change at a time), or raise --threshold only with a reason.");
        }
    }
    Ok(i32::from(regressed))
}

// ---- top ----

const TOP: Spec = Spec::new(
    "q code bench top",
    &[
        Opt::value("input").help("text of `go tool pprof -top` or `cargo bench`"),
        Opt::value("kind").choices(&["pprof", "cargo-bench"]).help("default: read from the text"),
        Opt::value("n").int().help("entries to print (default 10)"),
        Opt::flag("json").help("machine output"),
    ],
    &[],
);

// flat flat% sum% cum cum% name
re_static!(PPROF_ROW, r"^\s*(\S+)\s+([\d.]+)%\s+([\d.]+)%\s+(\S+)\s+([\d.]+)%\s+(\S.*?)\s*$");
// libtest: `test name ... bench:   1,234.56 ns/iter (+/- 5)`
re_static!(LIBTEST_ROW, r"^test (\S.*?)\s+\.\.\. bench:\s+([\d,.]+) ns/iter");
// criterion: `name   time:   [1.1 ms 1.2 ms 1.3 ms]`; a long name stands on the line before
re_static!(CRITERION_ROW, r"^(.*?)\s*time:\s+\[\S+ \S+ ([\d.]+) (ps|ns|us|µs|μs|ms|s) \S+ \S+\]");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static qlib::re::StaticRe> {
    vec![&PPROF_ROW, &LIBTEST_ROW, &CRITERION_ROW]
}

/// One entry: its name, the sort key, and the cells to print.
struct Hot {
    name: String,
    size: f64,
    cells: Vec<(&'static str, String)>,
}

fn pprof_rows(body: &str) -> Vec<Hot> {
    let Some(re) = PPROF_ROW.get() else { return vec![] };
    let row = |l: &str| {
        let m = re.search(l)?;
        let pct = |i| m.group_str(i).parse::<f64>().ok();
        let cells = vec![
            ("flat", m.group_str(1).to_owned()),
            ("flat_percent", m.group_str(2).to_owned()),
            ("cum", m.group_str(4).to_owned()),
            ("cum_percent", m.group_str(5).to_owned()),
        ];
        Some(Hot { name: m.group_str(6).to_owned(), size: pct(2)?, cells })
    };
    body.lines().filter_map(row).collect()
}

fn time_text(ns: f64) -> String {
    match ns {
        n if n >= 1e9 => format!("{:.3} s", n / 1e9),
        n if n >= 1e6 => format!("{:.3} ms", n / 1e6),
        n if n >= 1e3 => format!("{:.3} us", n / 1e3),
        n => format!("{n:.2} ns"),
    }
}

fn cargo_rows(body: &str) -> Vec<Hot> {
    let (Some(libtest), Some(criterion)) = (LIBTEST_ROW.get(), CRITERION_ROW.get()) else { return vec![] };
    let mut rows = Vec::new();
    let mut before = "";
    for l in body.lines() {
        let found = if let Some(m) = libtest.search(l) {
            m.group_str(2).replace(',', "").parse::<f64>().ok().map(|ns| (m.group_str(1).to_owned(), ns))
        } else if let Some(m) = criterion.search(l) {
            let unit = match m.group_str(3) {
                "ps" => 1e-3,
                "ns" => 1.0,
                "ms" => 1e6,
                "s" => 1e9,
                _ => 1e3,
            };
            let name = if m.group_str(1).is_empty() { before.trim() } else { m.group_str(1) };
            m.group_str(2).parse::<f64>().ok().map(|x| (name.to_owned(), x * unit))
        } else {
            None
        };
        if let Some((name, ns)) = found {
            rows.push(Hot { name, size: ns, cells: vec![("time", time_text(ns))] });
        }
        if !l.trim().is_empty() {
            before = l;
        }
    }
    rows
}

fn cmd_top(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&TOP, argv)? else { return Ok(0) };
    let Some(path) = a.value("input") else {
        return Ok(usage_error("no --input", "pass the text of `go tool pprof -top` or `cargo bench`"));
    };
    let n = a.int("n").unwrap_or(10);
    let Some(n) = usize::try_from(n).ok().filter(|n| *n > 0) else {
        return Ok(usage_error("--n must be >= 1", "e.g. --n 10"));
    };
    let body = match std::fs::read(path) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(e) => return Ok(usage_error(&os_error_text(&e, path), "pass the file with --input")),
    };
    let (kind, mut rows) = match a.value("kind") {
        Some("pprof") => ("pprof", pprof_rows(&body)),
        Some(_) => ("cargo-bench", cargo_rows(&body)),
        None => {
            let rows = pprof_rows(&body);
            if rows.is_empty() { ("cargo-bench", cargo_rows(&body)) } else { ("pprof", rows) }
        }
    };
    if rows.is_empty() {
        return Ok(usage_error(
            &format!("no profiler row in {path}"),
            "pass the text of `go tool pprof -top <profile>` or of `cargo bench`",
        ));
    }
    rows.sort_by(|x, y| y.size.total_cmp(&x.size));
    let total = rows.len();
    rows.truncate(n);
    if a.flag("json") {
        let row = |h: &Hot| {
            let mut m = pyjson::Map::new();
            m.insert("name".into(), Value::from(h.name.clone()));
            m.extend(h.cells.iter().map(|(k, v)| ((*k).to_owned(), Value::from(v.clone()))));
            Value::Object(m)
        };
        let v = obj! {"kind" => kind, "total" => total, "entries" => Value::Array(rows.iter().map(row).collect())};
        out::line(&dumps(&v));
        return Ok(0);
    }
    out::line(&format!("bench top: {} of {total} entries ({kind})", rows.len()));
    for (i, h) in rows.iter().enumerate() {
        let cell = |k: &str| h.cells.iter().find(|(n, _)| *n == k).map_or("", |(_, v)| v.as_str());
        let cells = if kind == "pprof" {
            format!("{:>9} {:>6}%  cum {:>9} {:>6}%", cell("flat"), cell("flat_percent"), cell("cum"), cell("cum_percent"))
        } else {
            format!("{:>12}", cell("time"))
        };
        out::line(&format!("{:>3}  {cells}  {}", i + 1, h.name));
    }
    Ok(0)
}

/// `q code bench run|compare|top …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let rest = argv.get(1..).unwrap_or(&[]);
    match argv.first().map(String::as_str) {
        Some("run") => cmd_run(rest),
        Some("compare") => cmd_compare(rest),
        Some("top") => cmd_top(rest),
        Some("-h" | "--help") => {
            out::line("usage: q code bench [-h] {run,compare,top} ...\n\ntiming harness");
            Ok(0)
        }
        Some(w) => Err(QErr::usage(format!(
            "{PROG}: argument cmd: invalid choice: {} (choose from 'run', 'compare', 'top')",
            text::repr(w)
        ))),
        None => {
            out::err_line("usage: q code bench [-h] {run,compare,top} ...");
            Ok(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_errors_like_python() {
        let e = |s: &str| json_error(s).unwrap_or_default();
        assert_eq!(e("junk"), "Expecting value: line 1 column 1 (char 0)");
        assert_eq!(e("[not json"), "Expecting value: line 1 column 2 (char 1)");
        assert_eq!(e("{\"a\":1}\n x"), "Extra data: line 2 column 2 (char 9)");
        assert_eq!(json_error(" {\"a\": [1.5e3, NaN, \"\\u00e9\"]} "), None);
    }

    #[test]
    fn median_of_even_and_odd() {
        assert!((median(&[3.0, 1.0, 2.0]) - 2.0).abs() < 1e-9);
        assert!((median(&[4.0, 1.0, 2.0, 3.0]) - 2.5).abs() < 1e-9);
    }

    fn top(body: &str, extra: &[&str]) -> (String, String, i32) {
        let lab = crate::testing::Lab::new(&[("p.txt", body)]);
        let file = lab.path().join("p.txt").to_string_lossy().into_owned();
        let argv: Vec<String> = ["top", "--input", &file].iter().chain(extra).map(|s| (*s).to_owned()).collect();
        crate::testing::capture(|| qlib::err::finish(main(&argv)))
    }

    #[test]
    fn top_of_pprof_text() {
        let body = "File: app\nType: cpu\nShowing nodes accounting for 1.2s, 90% of 1.3s total\n      flat  flat%   sum%        cum   cum%\n     \
            0.10s  7.69%  7.69%      0.90s 69.23%  main.run\n     0.80s 61.54% 69.23%      0.80s 61.54%  main.(*T).hash (inline)\n         \
            0     0% 69.23%      1.20s 92.31%  main.main\n";
        let (o, _, c) = top(body, &["--n", "2"]);
        let l: Vec<&str> = o.lines().collect();
        assert_eq!((c, l.len(), l[0]), (0, 3, "bench top: 2 of 3 entries (pprof)"));
        assert!(l[1].contains("0.80s  61.54%") && l[1].ends_with("main.(*T).hash (inline)"), "{o}");
        assert!(l[2].ends_with("main.run"));
        let v = pyjson::loads(&top(body, &["--json", "--kind", "pprof"]).0).unwrap();
        assert_eq!(v["entries"][0]["cum_percent"], "61.54");
    }

    #[test]
    fn top_of_cargo_bench_text() {
        let body = "running 2 tests\ntest sort_small ... bench:       1,234.50 ns/iter (+/- 56)\n\
            fast                    time:   [10.1 ns 10.2 ns 10.3 ns]\n\
            a very long criterion name\n                        time:   [1.9 ms 2.0 ms 2.1 ms]\n\
            micro                   time:   [1.9 µs 3.0 µs 4.1 µs]\n";
        let (o, _, c) = top(body, &[]);
        let names: Vec<&str> = o.lines().skip(1).map(|l| l.split("s  ").last().unwrap()).collect();
        assert_eq!((c, names.as_slice()), (0, &["a very long criterion name", "micro", "sort_small", "fast"][..]), "{o}");
        assert!(o.contains("2.000 ms") && o.contains("1.234 us") || o.contains("1.235 us"), "{o}");
    }

    #[test]
    fn top_bad_input() {
        assert_eq!(top("hello\n", &[]).2, 2);
        assert_eq!(top("hello\n", &["--n", "0"]).2, 2);
        assert_eq!(top("hello\n", &["--kind", "x"]).2, 2);
        assert_eq!(crate::testing::capture(|| qlib::err::finish(main(&["top".to_owned()]))).2, 2);
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }
}
