//! `qdev baseline`: which skills are written for a version that nobody maintains any more, or soon will not.
//!
//! ```yaml
//! metadata:
//!   baseline: "postgresql 15, mysql 8.4"
//!   upstream-docs: "https://www.postgresql.org/docs/release/ https://dev.mysql.com/doc/relnotes/mysql/8.4/en/"
//! ```
//!
//! - `baseline`: the oldest version a skill is written for, as endoflife.date names product and version; `none` when it
//!   has no calendar there. Several are separated by commas.
//! - `upstream-docs`: where the makers write what changed. Printed next to a finding, never opened by a program.
//!
//! `qdev skill-table` checks both keys without a network (`check`). This command asks endoflife.date through `curl`. It
//! runs once a week in CI (`.github/workflows/baseline.yml`) and by hand, never in a hook and never in `qdev check`.

use crate::repo_lib;
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use qlib::proc;
use qlib::pyjson::{self, Map, Opts, Value};
use qlib::time::{Clock, parse_at};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

const API: &str = "https://endoflife.date/api/v1/products/";
/// Every skill of these plugins has both keys.
const PLUGINS: [&str; 2] = ["q-lang", "q-stack"];
const DAYS: i64 = 90;

static OPTS: &[Opt] = &[
    Opt::value("root").help("repository root"),
    Opt::value("days").help("report a version that ends within so many days (default 90)"),
    Opt::value("from").help("read <product>.json from this folder instead of asking endoflife.date"),
    Opt::value("now").help("take this date as today (tests)"),
    Opt::flag("json").help("the result as JSON"),
];
static SPEC: Spec = Spec::new("qdev baseline", OPTS, &[]);

/// `(product, version)` of `metadata.baseline`; empty for `none`.
fn parse(text: &str) -> Result<Vec<(String, String)>, String> {
    if text.trim() == "none" {
        return Ok(Vec::new());
    }
    let pair = |item: &str| {
        let words: Vec<&str> = item.split_whitespace().collect();
        // the words go into an address and a file name
        let plain = |w: &str| {
            w.starts_with(|c: char| c.is_ascii_alphanumeric())
                && w.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '.'))
        };
        match words.as_slice() {
            [product, version] if plain(product) && plain(version) => Ok(((*product).to_owned(), (*version).to_owned())),
            _ => Err(format!("metadata.baseline: \"{}\" is not \"<product> <version>\" of endoflife.date", item.trim())),
        }
    };
    text.split(',').map(pair).collect()
}

/// What is wrong with the two keys of one skill. Needs no network.
pub fn check(plugin: &str, meta: &[(String, String)]) -> Vec<String> {
    let get = |key: &str| meta.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
    let mut wrong = Vec::new();
    match get("baseline") {
        Some(b) => wrong.extend(parse(b).err()),
        None if PLUGINS.contains(&plugin) => {
            wrong.push("metadata.baseline is missing: \"<product> <version>\" of endoflife.date, or none".to_owned());
        }
        None => {}
    }
    match get("upstream-docs") {
        Some(docs) => {
            let bad = docs.split_whitespace().filter(|d| !d.starts_with("https://"));
            wrong.extend(bad.map(|d| format!("metadata.upstream-docs: {d} is not an https address")));
        }
        None if get("baseline").is_some() || PLUGINS.contains(&plugin) => {
            wrong.push("metadata.upstream-docs is missing: where the makers write what changed".to_owned());
        }
        None => {}
    }
    wrong
}

/// One base version of one skill.
struct Base {
    skill: String,
    product: String,
    version: String,
    docs: String,
}

fn bases(root: &Path) -> Result<Vec<Base>, QErr> {
    let mut out = Vec::new();
    for (plugin, folder) in repo_lib::plugin_dirs(root) {
        for (name, dir) in repo_lib::skill_dirs(&folder) {
            let skill = format!("{plugin}:{name}");
            let bad = |why: String| QErr::usage(format!("{skill}: {why}"));
            let meta = repo_lib::metadata(&repo_lib::read_text(&dir.join("SKILL.md"))?).map_err(bad)?;
            if let Some(why) = check(&plugin, &meta).into_iter().next() {
                return Err(bad(why));
            }
            let get = |key: &str| meta.iter().find(|(k, _)| k == key).map_or("", |(_, v)| v.as_str());
            if get("baseline").is_empty() {
                continue;
            }
            for (product, version) in parse(get("baseline")).map_err(bad)? {
                out.push(Base { skill: skill.clone(), product, version, docs: get("upstream-docs").to_owned() });
            }
        }
    }
    Ok(out)
}

/// The answer of endoflife.date about one product, or the file of that name.
fn ask(product: &str, from: Option<&Path>) -> Result<Value, String> {
    let text = if let Some(folder) = from {
        repo_lib::read_text(&folder.join(format!("{product}.json"))).map_err(|e| e.msg)?
    } else {
        let curl = proc::which("curl").unwrap_or_else(|| PathBuf::from("curl"));
        let url = format!("{API}{product}/");
        let args = [
            "--silent", "--show-error", "--fail", "--location", "--proto", "=https", "--max-time", "30", "--retry", "2",
            "--max-filesize", "4000000",
            "--user-agent", "qdev-baseline", &url,
        ];
        // --max-time counts for each of the three tries
        let limit = proc::Opts { timeout: Some(Duration::from_secs(120)), ..proc::Opts::default() };
        let done = proc::run(&curl, &args, &limit).map_err(|e| e.msg)?;
        if done.code != Some(0) {
            let why = String::from_utf8_lossy(&done.stderr);
            return Err(why.lines().next().unwrap_or("no answer in time").to_owned());
        }
        String::from_utf8_lossy(&done.stdout).into_owned()
    };
    pyjson::loads(&text).map_err(|e| e.msg)
}

/// Days from `today` to a date, both `YYYY-MM-DD`.
fn days_to(date: &str, today: &str) -> Option<i64> {
    Some((parse_at(date)?.naive.date() - parse_at(today)?.naive.date()).num_days())
}

/// A name from the answer, fit for a public issue: no markup, no line break, short.
fn plain(name: &str) -> String {
    name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ' ')).take(30).collect()
}

enum State {
    Fine,
    /// Ends soon, or has ended: the words for it.
    Old(String),
}

/// How one version stands. `Err` = the answer does not say.
fn judge(answer: &Value, version: &str, today: &str, days: i64) -> Result<State, String> {
    let releases = answer.get("result").and_then(|r| r.get("releases")).and_then(Value::as_array);
    let releases = releases.ok_or("the answer has no list of releases")?;
    let name = |r: &Value| r.get("name").and_then(Value::as_str).unwrap_or("").to_owned();
    let row = releases.iter().find(|r| name(r) == version).ok_or_else(|| format!("no version {version} there"))?;
    let ended = row.get("isEol").and_then(Value::as_bool).ok_or("the answer has no isEol")?;
    // null = the makers name no date. Anything else that is not a date means that the format has changed.
    let (date, left) = match row.get("eolFrom") {
        Some(Value::Null) => (None, None),
        Some(Value::String(d)) => (Some(d), Some(days_to(d, today).ok_or("eolFrom is not a date")?)),
        _ => return Err("the answer has no eolFrom".to_owned()),
    };
    let words = match (date, left) {
        (Some(d), Some(n)) if n < 0 => format!("ended on {d}"),
        (Some(d), Some(n)) if n <= days => format!("ends on {d}, in {n} day(s)"),
        _ if ended => "has ended, date not known".to_owned(),
        _ => return Ok(State::Fine),
    };
    Ok(State::Old(words + &releases.first().map(|r| format!("; newest: {}", plain(&name(r)))).unwrap_or_default()))
}

/// Exit code 0: no version ends within the limit; 1: at least one does; 2: a product could not be read.
pub fn run(root: &Path, from: Option<&Path>, today: &str, days: i64, json: bool) -> Result<i32, QErr> {
    let bases = bases(root)?;
    let mut answers: BTreeMap<&str, Result<Value, String>> = BTreeMap::new();
    let (mut old, mut unread) = (Vec::new(), Vec::new());
    for b in &bases {
        let answer = answers.entry(&b.product).or_insert_with(|| ask(&b.product, from));
        let row = |words: String| {
            let cells = [("skill", &b.skill), ("product", &b.product), ("version", &b.version), ("state", &words), ("docs", &b.docs)];
            Value::Object(cells.into_iter().map(|(k, v)| (k.to_owned(), Value::from(v.as_str()))).collect())
        };
        match answer.as_ref().map_err(Clone::clone).and_then(|a| judge(a, &b.version, today, days)) {
            Ok(State::Fine) => {}
            Ok(State::Old(words)) => old.push(row(words)),
            Err(why) => unread.push(row(why)),
        }
    }
    let code = if unread.is_empty() { i32::from(!old.is_empty()) } else { 2 };
    let (count, skills) = (bases.len(), bases.iter().map(|b| &b.skill).collect::<std::collections::BTreeSet<_>>().len());
    if json {
        let mut all = Map::new();
        all.insert("today".into(), Value::from(today));
        all.insert("days".into(), Value::from(days));
        all.insert("versions".into(), Value::from(count));
        all.insert("old".into(), Value::Array(old));
        all.insert("unread".into(), Value::Array(unread));
        qlib::out::line(&pyjson::dumps(&Value::Object(all), Opts::utf8().indent(2)));
        return Ok(code);
    }
    let cell = |row: &Value, key: &str| row.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
    for (i, row) in old.iter().enumerate() {
        qlib::out::line(&format!("- {}: {} {} {}", cell(row, "skill"), cell(row, "product"), cell(row, "version"), cell(row, "state")));
        // the pages once for each skill
        if old.get(i + 1).is_none_or(|next| cell(next, "skill") != cell(row, "skill")) {
            qlib::out::line(&format!("  - what changed: {}", cell(row, "docs")));
        }
    }
    for row in &unread {
        let [skill, product, version, why] = ["skill", "product", "version", "state"].map(|k| cell(row, k));
        qlib::out::line(&format!("- {skill}: {product} {version} not checked: {why}"));
    }
    if !old.is_empty() {
        qlib::out::line("");
        qlib::out::line("Read what changed, bring the text of the skill up to date, then set metadata.baseline to the next version.");
    }
    let verdict = ["OK", "OLD", "NOT DONE"].get(usize::try_from(code).unwrap_or(2)).copied().unwrap_or_default();
    qlib::out::line(&format!(
        "baseline: {verdict} - {count} version(s) of {skills} skill(s), {} end within {days} days or ended, {} not checked ({today})",
        old.len(),
        unread.len()
    ));
    Ok(code)
}

/// `qdev baseline [--root <repo>] [--days <n>] [--from <folder>] [--json]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    let days = match a.value("days") {
        None => DAYS,
        Some(d) => d.parse().ok().filter(|n| *n >= 0).ok_or_else(|| QErr::usage(format!("bad --days value: {d}")))?,
    };
    let today = Clock::from_arg(a.value("now"))?.today_iso();
    run(&repo_lib::repo_root(a.value("root")), a.value("from").map(Path::new), &today, days, a.flag("json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_keys() {
        assert_eq!(parse("none"), Ok(vec![]));
        let two = parse("postgresql 15, mssqlserver 14.0").expect("two");
        assert_eq!(two[1], ("mssqlserver".to_owned(), "14.0".to_owned()));
        for bad in ["", "python", "python 3.11,", "Python 3.11", "python 3.11 3.12", "../a 1", "a/b 1", "python ..", "--x 1"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        let meta = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
            pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
        };
        assert_eq!(check("q-lang", &meta(&[])).len(), 2, "both are needed there");
        assert_eq!(check("q-code", &meta(&[])).len(), 0, "free elsewhere");
        assert_eq!(check("q-code", &meta(&[("baseline", "go 1.26")])).len(), 1, "a base version needs its pages");
        assert_eq!(check("q-lang", &meta(&[("baseline", "none"), ("upstream-docs", "https://a.example/")])).len(), 0);
        assert_eq!(check("q-lang", &meta(&[("baseline", "none"), ("upstream-docs", "http://a.example/")])).len(), 1);
    }

    #[test]
    fn how_a_version_stands() {
        let answer = pyjson::loads(
            r#"{"result": {"releases": [
                {"name": "4", "isEol": false, "eolFrom": null}, {"name": "3", "isEol": false, "eolFrom": "2026-06-30"},
                {"name": "2", "isEol": false, "eolFrom": "2026-03-31"}, {"name": "1", "isEol": true, "eolFrom": "2025-12-31"},
                {"name": "0", "isEol": true, "eolFrom": null}, {"name": "bad", "isEol": false, "eolFrom": "30 Apr 2027"},
                {"name": "none", "isEol": false}]}}"#,
        )
        .expect("json");
        let of = |v: &str| match judge(&answer, v, "2026-01-01", 90) {
            Ok(State::Fine) => "fine".to_owned(),
            Ok(State::Old(w)) => w,
            Err(e) => format!("! {e}"),
        };
        assert_eq!(of("4"), "fine");
        assert_eq!(of("3"), "fine");
        assert_eq!(of("2"), "ends on 2026-03-31, in 89 day(s); newest: 4");
        assert_eq!(of("1"), "ended on 2025-12-31; newest: 4");
        assert_eq!(of("0"), "has ended, date not known; newest: 4");
        assert_eq!(of("9"), "! no version 9 there");
        assert_eq!(of("bad"), "! eolFrom is not a date");
        assert_eq!(of("none"), "! the answer has no eolFrom");
        assert_eq!(plain("16\n@some/one <b>[x](y)</b>"), "16someone bxyb");
        assert!(judge(&Value::Null, "1", "2026-01-01", 90).is_err());
    }
}
