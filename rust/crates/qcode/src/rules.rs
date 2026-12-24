//! `q code rules <lang>`: rows of a rule pack. New in 4.0.0, no Python source.

use crate::go_check::usage_error;
use crate::pack::{self, LANGS, Rule};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{obj, out};

const SPEC: Spec = Spec::new(
    "q code rules",
    &[
        Opt::value("group").help("one group, e.g. ERR"),
        Opt::append("code").help("one rule, e.g. RUST-ERR-01 (repeatable)"),
        Opt::value("status").choices(&["stable", "beta", "all"]).help("default: all"),
        Opt::flag("json").help("machine output"),
    ],
    &[Pos::one("lang").help("rust, go, cpp, python, typescript, javascript, html, css, csharp, java, kotlin, swift, php, sql or zig")],
);

/// The rows as `q-review` and other readers take them.
fn json(lang: &str, rules: &[&Rule]) -> String {
    let row = |r: &&Rule| {
        obj! {
            "code" => r.code, "group" => r.group(), "level" => r.level, "since" => r.since, "status" => r.status,
            "rule" => r.rule, "check" => r.check.split(';').map(str::to_owned).collect::<Vec<_>>(), "sources" => r.sources
        }
    };
    let v = obj! {"lang" => lang, "count" => rules.len(), "rules" => Value::Array(rules.iter().map(row).collect())};
    pyjson::dumps(&v, pyjson::Opts::default())
}

/// `q code rules <lang> …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let word = a.pos("lang").unwrap_or_default();
    let Some(lang) = pack::lang_name(word) else {
        return Ok(usage_error(&format!("no rule pack for {word}"), &format!("use one of {}", LANGS.join(", "))));
    };
    let p = pack::load(lang)?;
    let group = a.value("group").map(str::to_uppercase);
    if let Some(g) = &group
        && !p.rules.iter().any(|r| r.group() == g)
    {
        let mut known: Vec<&str> = p.rules.iter().map(Rule::group).collect();
        known.dedup();
        return Ok(usage_error(&format!("no group {g} in the {lang} pack"), &format!("use one of {}", known.join(", "))));
    }
    let codes: Vec<String> = a.values("code").iter().map(|c| c.to_uppercase()).collect();
    if let Some(c) = codes.iter().find(|c| p.rule(c).is_none()) {
        return Ok(usage_error(
            &format!("no rule {c} in the {lang} pack"),
            &format!("run `q code rules {lang}` for the codes"),
        ));
    }
    let status = a.value("status").unwrap_or("all");
    let rules: Vec<&Rule> = p
        .rules
        .iter()
        .filter(|r| group.as_deref().is_none_or(|g| r.group() == g))
        .filter(|r| codes.is_empty() || codes.iter().any(|c| c == r.code))
        .filter(|r| status == "all" || r.status == status)
        .collect();
    if a.flag("json") {
        out::line(&json(lang, &rules));
        return Ok(0);
    }
    let beta = rules.iter().filter(|r| r.beta()).count();
    let note = if beta > 0 { format!(" ({beta} beta: suggestions only)") } else { String::new() };
    out::line(&format!("rules {lang}: {} rule(s){note}", rules.len()));
    for r in rules {
        let mark = if r.beta() { ", beta" } else { "" };
        out::line(&format!("{}  {}, since {}{mark}  [{}]", r.code, r.level, r.since, r.check.replace(';', "; ")));
        out::line(&format!("  {}", r.rule));
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(words: &str) -> (String, String, i32) {
        let argv: Vec<String> = words.split_whitespace().map(str::to_owned).collect();
        crate::testing::capture(|| qlib::err::finish(main(&argv)))
    }

    #[test]
    fn one_group_and_one_code() {
        let (o, _, c) = run("rust --group err");
        assert_eq!(c, 0);
        assert!(o.starts_with("rules rust: ") && o.contains("RUST-ERR-01  high, since 1.0  ["));
        assert!(!o.contains("RUST-API-"));
        let (o, _, _) = run("golang --code go-conc-01 --code GO-CONC-02");
        assert_eq!(o.lines().filter(|l| l.starts_with("GO-")).count(), 2, "{o}");
    }

    #[test]
    fn json_holds_every_rule() {
        let (o, _, c) = run("cpp --json");
        let v = pyjson::loads(&o).unwrap();
        let rows = v["rules"].as_array().unwrap();
        assert_eq!((c, rows.len()), (0, pack::load("cpp").unwrap().rules.len()));
        assert_eq!(v["count"].as_i64(), Some(rows.len() as i64));
        assert_eq!(rows[0]["code"], "CPP-CONC-01");
        assert_eq!(rows[0]["check"][0], "read");
    }

    #[test]
    fn json_lists_every_check_of_a_rule() {
        let r = Rule { check: "vet:waitgroup;staticcheck:SA2000", ..pack::load("go").unwrap().rules[0] };
        let v = pyjson::loads(&json("go", &[&r])).unwrap();
        assert_eq!(v["rules"][0]["check"], Value::from(["vet:waitgroup", "staticcheck:SA2000"].map(str::to_owned).to_vec()));
    }

    #[test]
    fn status_filter() {
        let count = |w: &str| pyjson::loads(&run(w).0).unwrap()["count"].as_i64().unwrap();
        assert!(count("rust --status beta --json") > 0);
        assert_eq!(count("rust --json"), count("rust --status beta --json") + count("rust --status stable --json"));
        assert!(run("rust --code RUST-ASYNC-03").0.contains("beta: suggestions only"));
    }

    #[test]
    fn unknown_words_exit_2() {
        for w in ["cobol", "rust --group NOPE", "go --code GO-CONC-99", "rust --code GO-CONC-01", "rust --status x", ""] {
            let (o, e, c) = run(w);
            assert_eq!((o.as_str(), c), ("", 2), "{w}");
            assert!(!e.is_empty(), "{w}");
        }
    }
}
