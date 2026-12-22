//! The rule packs of `shared/rules/` (tab-separated text, one header line), built into the program. New in 4.0.0.
//!
//! `<lang>.rules.tsv` holds one rule per row, `<lang>.scan.tsv` one scan pattern per row. Read by `rules`,
//! `lang_scan`, `cpp_check` and `rust_check`; q-review asks for the rows through `q code rules --json`.

use qlib::err::QErr;

/// Language names, in the order the commands print them.
pub const LANGS: [&str; 3] = ["rust", "go", "cpp"];

const RULES_HEAD: &str = "code\tlevel\tsince\tstatus\trule\tcheck\tsources";
const SCAN_HEAD: &str = "id\tcode\tscope\tpattern";

/// One rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rule {
    pub code: &'static str,
    /// `critical`, `high` or `medium`.
    pub level: &'static str,
    /// Lowest language version the rule needs.
    pub since: &'static str,
    /// `stable` or `beta`.
    pub status: &'static str,
    pub rule: &'static str,
    /// `read`, or a list such as `clippy:x;scan:y`.
    pub check: &'static str,
    pub sources: &'static str,
}

impl Rule {
    /// `ERR` of `RUST-ERR-01`.
    pub fn group(&self) -> &'static str {
        self.code.split('-').nth(1).unwrap_or("")
    }

    pub fn beta(&self) -> bool {
        self.status == "beta"
    }

    /// The names after `kind:` in the check column (`clippy`, `rustc`, `vet`, `staticcheck`, `tidy`, `scan`).
    pub fn checks(&self, kind: &str) -> impl Iterator<Item = &'static str> {
        let kind = kind.to_owned();
        self.check.split(';').filter_map(move |c| c.trim().split_once(':').filter(|(k, _)| *k == kind).map(|(_, n)| n))
    }

    /// Does a project of `version` (`None` = not known) meet the lowest version of the rule?
    pub fn applies(&self, lang: &str, version: Option<&str>) -> bool {
        version.is_none_or(|v| version_key(lang, v) >= version_key(lang, self.since))
    }
}

/// One scan pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scan {
    pub id: &'static str,
    pub code: &'static str,
    /// `code`, `nontest` or `raw`.
    pub scope: &'static str,
    /// Python syntax; a group named `at`, when there is one, marks the place to report.
    pub pattern: &'static str,
}

/// The two tables of one language.
#[derive(Debug, Clone)]
pub struct Pack {
    pub lang: &'static str,
    pub rules: Vec<Rule>,
    pub scans: Vec<Scan>,
}

impl Pack {
    pub fn rule(&self, code: &str) -> Option<&Rule> {
        self.rules.iter().find(|r| r.code == code)
    }
}

/// `rust`, `go` or `cpp` for a name the user may type.
pub fn lang_name(word: &str) -> Option<&'static str> {
    match word.to_lowercase().as_str() {
        "rust" | "rs" => Some("rust"),
        "go" | "golang" => Some("go"),
        "cpp" | "c++" | "cxx" | "cc" => Some("cpp"),
        _ => None,
    }
}

fn source(lang: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match lang {
        "rust" => Some((
            "rust",
            include_str!("../../../../shared/rules/rust.rules.tsv"),
            include_str!("../../../../shared/rules/rust.scan.tsv"),
        )),
        "go" => Some((
            "go",
            include_str!("../../../../shared/rules/go.rules.tsv"),
            include_str!("../../../../shared/rules/go.scan.tsv"),
        )),
        "cpp" => Some((
            "cpp",
            include_str!("../../../../shared/rules/cpp.rules.tsv"),
            include_str!("../../../../shared/rules/cpp.scan.tsv"),
        )),
        _ => None,
    }
}

/// The rows below the header; every row has `N` cells.
fn rows<const N: usize>(name: &str, head: &str, body: &'static str) -> Result<Vec<[&'static str; N]>, QErr> {
    let mut lines = body.lines();
    if lines.next() != Some(head) {
        return Err(QErr::failed(format!("rule pack {name}: the header line is not the expected one")));
    }
    let row = |(i, line): (usize, &'static str)| {
        let cells: Vec<&'static str> = line.split('\t').collect();
        <[&'static str; N]>::try_from(cells)
            .map_err(|c| QErr::failed(format!("rule pack {name}, line {}: {} cells, expected {N}", i + 2, c.len())))
    };
    lines.enumerate().filter(|(_, l)| !l.is_empty()).map(row).collect()
}

/// The words before `:` that the check column of a language may use.
fn check_kinds(lang: &str) -> &'static [&'static str] {
    match lang {
        "rust" => &["clippy", "rustc", "scan"],
        "go" => &["vet", "staticcheck", "scan"],
        _ => &["tidy", "scan"],
    }
}

/// The first check of a `check` cell that is neither `read` nor `kind:name` with a known kind.
fn bad_check<'a>(lang: &str, cell: &'a str) -> Option<&'a str> {
    let ok = |c: &str| {
        c == "read" || c.split_once(':').is_some_and(|(k, n)| check_kinds(lang).contains(&k) && !n.is_empty())
    };
    cell.split(';').map(str::trim).find(|c| !ok(c))
}

/// The pack of `lang` (a name of `LANGS`).
pub fn load(lang: &str) -> Result<Pack, QErr> {
    let Some((lang, rules, scans)) = source(lang) else {
        return Err(QErr::usage(format!("no rule pack for {lang}")));
    };
    let rules: Vec<Rule> = rows(lang, RULES_HEAD, rules)?
        .into_iter()
        .map(|[code, level, since, status, rule, check, sources]| Rule { code, level, since, status, rule, check, sources })
        .collect();
    if let Some((r, c)) = rules.iter().find_map(|r| bad_check(lang, r.check).map(|c| (r, c))) {
        return Err(QErr::failed(format!("rule pack {lang}, {}: unknown check {c}", r.code)));
    }
    let scans = rows(lang, SCAN_HEAD, scans)?
        .into_iter()
        .map(|[id, code, scope, pattern]| Scan { id, code, scope, pattern })
        .collect();
    Ok(Pack { lang, rules, scans })
}

/// A version as numbers that compare; a C++ standard becomes its year (`98` -> 1998, `17` or `1z` -> 2017).
pub fn version_key(lang: &str, version: &str) -> Vec<u32> {
    if lang == "cpp" {
        let v = version.trim().to_lowercase();
        let named = match v.as_str() {
            "0x" => Some(11),
            "1y" => Some(14),
            "1z" => Some(17),
            "2a" => Some(20),
            "2b" => Some(23),
            "2c" => Some(26),
            "latest" => return vec![u32::MAX],
            _ => None,
        };
        let n: u32 = named.or_else(|| v.parse().ok()).unwrap_or(0);
        return vec![if n >= 90 { 1900 + n } else { 2000 + n }];
    }
    let num = |p: &str| p.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
    let mut key: Vec<u32> = version.trim().split('.').map(num).collect();
    while key.last() == Some(&0) {
        key.pop();
    }
    key
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn packs_are_sound() {
        for (lang, prefix) in LANGS.iter().zip(["RUST-", "GO-", "CPP-"]) {
            let p = load(lang).unwrap();
            assert!(!p.rules.is_empty() && !p.scans.is_empty());
            let codes: Vec<&str> = p.rules.iter().map(|r| r.code).collect();
            let mut sorted: Vec<&str> = codes.iter().copied().collect::<BTreeSet<_>>().into_iter().collect();
            sorted.sort_unstable();
            assert_eq!(codes, sorted, "{lang}: codes are unique and sorted");
            for r in &p.rules {
                let parts: Vec<&str> = r.code.split('-').collect();
                assert!(r.code.starts_with(prefix) && parts.len() == 3 && parts[2].len() == 2, "{}", r.code);
                assert!(["critical", "high", "medium"].contains(&r.level), "{}: {}", r.code, r.level);
                assert!(["stable", "beta"].contains(&r.status), "{}: {}", r.code, r.status);
                assert!(!version_key(lang, r.since).is_empty(), "{}", r.code);
                assert!(!r.rule.is_empty() && r.rule.chars().count() <= 160, "{}: {}", r.code, r.rule.chars().count());
                for id in r.checks("scan") {
                    assert!(p.scans.iter().any(|s| s.id == id && s.code == r.code), "{}: no pattern {id}", r.code);
                }
            }
            for s in &p.scans {
                assert!(p.rule(s.code).is_some_and(|r| r.checks("scan").any(|id| id == s.id)), "{}", s.id);
                assert!(["code", "nontest", "raw"].contains(&s.scope), "{}", s.id);
                let re = qlib::re::Re::new(s.pattern, 0).unwrap();
                assert_eq!(re.groups(), usize::from(s.pattern.contains("(?P<at>")), "{}: `at` is the only group", s.id);
            }
        }
    }

    #[test]
    fn versions_compare() {
        let ge = |l: &str, a: &str, b: &str| version_key(l, a) >= version_key(l, b);
        assert!(ge("rust", "1.100", "1.81") && !ge("rust", "1.9", "1.10") && ge("rust", "1", "1.0"));
        assert!(ge("go", "1.21rc2", "1.21") && !ge("go", "1.12", "1.13"));
        assert!(ge("cpp", "17", "17") && !ge("cpp", "98", "11") && !ge("cpp", "03", "11") && ge("cpp", "2a", "17"));
        assert!(ge("cpp", "latest", "26") && !ge("cpp", "14", "17"));
    }

    #[test]
    fn check_cells() {
        let r = Rule { check: "vet:waitgroup;staticcheck:SA2000", ..load("go").unwrap().rules[0] };
        assert_eq!((r.checks("staticcheck").collect::<Vec<_>>(), r.checks("vet").count()), (vec!["SA2000"], 1));
        assert_eq!(bad_check("go", r.check), None);
        assert_eq!(bad_check("go", "read"), None);
        for (lang, cell) in [("go", "vet:x;lint:y"), ("go", "staticcheck:"), ("go", "SA2000"), ("rust", "staticcheck:SA2000")] {
            assert!(bad_check(lang, cell).is_some(), "{lang}: {cell}");
        }
    }

    #[test]
    fn a_broken_table_is_an_error() {
        assert!(rows::<4>("x", SCAN_HEAD, "id\tcode\n").is_err());
        assert!(rows::<4>("x", SCAN_HEAD, "id\tcode\tscope\tpattern\na\tb\n").unwrap_err().msg.contains("line 2: 2 cells"));
        assert!(load("java").is_err());
    }
}
