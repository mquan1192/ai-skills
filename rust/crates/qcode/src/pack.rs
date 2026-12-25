//! The rule packs of `shared/rules/` (tab-separated text, one header line), built into the program. New in 4.0.0.
//!
//! `<lang>.rules.tsv` holds one rule per row, `<lang>.scan.tsv` one scan pattern per row. Read by `rules`,
//! `lang_scan`, `cpp_check` and `rust_check`; q-review asks for the rows through `q code rules --json`.

use qlib::err::QErr;

/// Language names, in the order the commands print them: the three of `q-code`, then those of `q-lang`.
pub const LANGS: [&str; 15] = [
    "rust", "go", "cpp", "python", "typescript", "javascript", "html", "css", "csharp", "java", "kotlin", "swift", "php",
    "sql", "zig",
];

/// What the readers of a pack need to know about its language.
#[derive(Debug, Clone, Copy)]
pub struct Lang {
    pub name: &'static str,
    /// First part of its rule codes.
    pub prefix: &'static str,
    /// Other names a user may type.
    aliases: &'static [&'static str],
    /// File name endings, without the first dot. C++ counts `.h` only in a C++ project: see `lang_scan`.
    pub extensions: &'static [&'static str],
    /// Prefixes of the check column besides `scan` and `read`. `lang-scan --lint` runs those of Rust, Go and C++;
    /// for the other languages they name the rule of a tool that the project may have.
    pub checks: &'static [&'static str],
}

const TABLE: [Lang; 15] = [
    Lang { name: "rust", prefix: "RUST", aliases: &["rs"], extensions: &["rs"], checks: &["clippy", "rustc"] },
    Lang { name: "go", prefix: "GO", aliases: &["golang"], extensions: &["go"], checks: &["vet", "staticcheck"] },
    Lang {
        name: "cpp",
        prefix: "CPP",
        aliases: &["c++", "cxx", "cc"],
        extensions: &["cc", "cpp", "cxx", "hpp"],
        checks: &["tidy"],
    },
    Lang { name: "python", prefix: "PY", aliases: &["py"], extensions: &["py", "pyi"], checks: &["ruff", "mypy"] },
    Lang {
        name: "typescript",
        prefix: "TS",
        aliases: &["ts", "tsx"],
        extensions: &["ts", "tsx", "mts", "cts"],
        checks: &["eslint", "tsc"],
    },
    Lang {
        name: "javascript",
        prefix: "JS",
        aliases: &["js", "jsx", "node"],
        extensions: &["js", "jsx", "mjs", "cjs"],
        checks: &["eslint"],
    },
    Lang {
        name: "html",
        prefix: "HTML",
        aliases: &["htm"],
        // templates and component files too: their markup is HTML
        extensions: &[
            "html", "htm", "xhtml", "ejs", "hbs", "njk", "html.j2", "html.jinja", "html.jinja2", "html.erb", "blade.php", "cshtml",
            "razor", "vue", "svelte", "astro",
        ],
        checks: &["htmlvalidate"],
    },
    Lang {
        name: "css",
        prefix: "CSS",
        aliases: &["scss", "sass", "less"],
        extensions: &["css", "scss", "sass", "less"],
        checks: &["stylelint"],
    },
    Lang { name: "csharp", prefix: "CS", aliases: &["cs", "c#"], extensions: &["cs"], checks: &["roslyn"] },
    Lang { name: "java", prefix: "JAVA", aliases: &[], extensions: &["java"], checks: &["errorprone", "javac"] },
    Lang { name: "kotlin", prefix: "KT", aliases: &["kt"], extensions: &["kt", "kts"], checks: &["detekt", "kotlinc"] },
    Lang { name: "swift", prefix: "SWIFT", aliases: &[], extensions: &["swift"], checks: &["swiftlint", "swiftc"] },
    Lang { name: "php", prefix: "PHP", aliases: &[], extensions: &["php"], checks: &["phpstan", "php"] },
    Lang { name: "sql", prefix: "SQL", aliases: &[], extensions: &["sql"], checks: &["sqlfluff"] },
    Lang { name: "zig", prefix: "ZIG", aliases: &[], extensions: &["zig"], checks: &["zig"] },
];

/// Groups of the TypeScript pack that hold for plain JavaScript as well: `load` adds them to its own rules.
const SHARED_WITH_JS: [&str; 2] = ["ASYNC", "CORE"];
/// Groups of the JavaScript pack about the browser and Node: they hold for TypeScript too.
const SHARED_WITH_TS: [&str; 4] = ["DOM", "NET", "NODE", "STORE"];

/// The row of a name of `LANGS`.
pub fn lang(name: &str) -> Option<&'static Lang> {
    TABLE.iter().find(|l| l.name == name)
}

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

    /// Does a project of `version` (`None` = not known) meet the lowest version of the rule? The rules that a pack takes
    /// from another language count versions in another way: they always apply.
    pub fn applies(&self, lang: &str, version: Option<&str>) -> bool {
        let own = TABLE.iter().any(|l| l.name == lang && self.code.split('-').next() == Some(l.prefix));
        !own || version.is_none_or(|v| version_key(lang, v) >= version_key(lang, self.since))
    }
}

/// One scan pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scan {
    pub id: &'static str,
    pub code: &'static str,
    /// `code` (comments and string text blanked), `nontest` (as `code`, outside test code), `nocomment` (only
    /// comments blanked) or `raw`.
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

/// The name in `LANGS` for a name the user may type.
pub fn lang_name(word: &str) -> Option<&'static str> {
    let word = word.to_lowercase();
    TABLE.iter().find(|l| l.name == word || l.aliases.contains(&word.as_str())).map(|l| l.name)
}

macro_rules! source {
    ($lang:expr, $($name:literal),+) => {
        match $lang {
            $($name => Some((
                $name,
                include_str!(concat!("../../../../shared/rules/", $name, ".rules.tsv")),
                include_str!(concat!("../../../../shared/rules/", $name, ".scan.tsv")),
            )),)+
            _ => None,
        }
    };
}

fn source(lang: &str) -> Option<(&'static str, &'static str, &'static str)> {
    source!(
        lang, "rust", "go", "cpp", "python", "typescript", "javascript", "html", "css", "csharp", "java", "kotlin", "swift",
        "php", "sql", "zig"
    )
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

/// The words before `:` that the check column of a language may use, besides `scan`.
fn check_kinds(lang: &str) -> &'static [&'static str] {
    TABLE.iter().find(|l| l.name == lang).map_or(&[], |l| l.checks)
}

/// The first check of a `check` cell that is neither `read` nor `kind:name` with a known kind.
fn bad_check<'a>(lang: &str, cell: &'a str) -> Option<&'a str> {
    let ok = |c: &str| {
        c == "read" || c.split_once(':').is_some_and(|(k, n)| (k == "scan" || check_kinds(lang).contains(&k)) && !n.is_empty())
    };
    cell.split(';').map(str::trim).find(|c| !ok(c))
}

/// The pack of `lang` (a name of `LANGS`). JavaScript also gets the rules of TypeScript that need no types, TypeScript
/// those of JavaScript about the platform.
pub fn load(lang: &str) -> Result<Pack, QErr> {
    let mut pack = own(lang)?;
    let (other, groups) = match lang {
        "javascript" => ("typescript", &SHARED_WITH_JS[..]),
        "typescript" => ("javascript", &SHARED_WITH_TS[..]),
        _ => return Ok(pack),
    };
    let other = own(other)?;
    pack.rules.extend(other.rules.iter().filter(|r| groups.contains(&r.group())));
    pack.scans.extend(other.scans.iter().filter(|s| pack.rules.iter().any(|r| r.code == s.code)));
    Ok(pack)
}

/// The two files of one language, without the rules of another one.
pub(crate) fn own(lang: &str) -> Result<Pack, QErr> {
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
        for lang in LANGS.iter() {
            let row = super::lang(lang).unwrap();
            let p = own(lang).unwrap();
            assert!(!p.rules.is_empty() && !p.scans.is_empty());
            let codes: Vec<&str> = p.rules.iter().map(|r| r.code).collect();
            let mut sorted: Vec<&str> = codes.iter().copied().collect::<BTreeSet<_>>().into_iter().collect();
            sorted.sort_unstable();
            assert_eq!(codes, sorted, "{lang}: codes are unique and sorted");
            for r in &p.rules {
                let parts: Vec<&str> = r.code.split('-').collect();
                assert!(parts[0] == row.prefix && parts.len() == 3 && parts[2].len() == 2, "{}", r.code);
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
                assert!(["code", "nontest", "nocomment", "raw"].contains(&s.scope), "{}", s.id);
                let re = qlib::re::Re::new(s.pattern, 0).unwrap();
                assert!(re.groups() == 0 || s.pattern.contains("(?P<at>"), "{}: groups, but none named `at`", s.id);
            }
        }
    }

    // Red proof: a source with a new short name and no row in SOURCES.md fails.
    #[test]
    fn every_source_has_its_licence_row() {
        let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../shared/rules/SOURCES.md")).unwrap();
        let section = |lang: &str| text.split("\n## ").find(|s| s.lines().next() == Some(lang)).map(str::to_owned);
        for lang in LANGS.iter().filter(|l| crate::mask_lang::knows(l)) {
            let rows = section(lang).unwrap_or_else(|| panic!("no section {lang}"));
            let known = |name: &str| rows.contains(&format!("\n| {name} | "));
            for r in &own(lang).unwrap().rules {
                assert!(!r.sources.is_empty(), "{}", r.code);
                for s in r.sources.split("; ").filter(|s| *s != "own") {
                    let short = s.split(' ').next().unwrap_or(s);
                    assert!(known(s) || (["zig", "html", "css", "javascript"].contains(lang) && known(short)), "{}: no licence row for {s}", r.code);
                }
            }
        }
    }

    #[test]
    fn names_a_user_types() {
        for (word, want) in [
            ("C#", "csharp"),
            ("js", "javascript"),
            ("tsx", "typescript"),
            ("SCSS", "css"),
            ("Python", "python"),
            ("kt", "kotlin"),
            ("C++", "cpp"),
        ] {
            assert_eq!(lang_name(word), Some(want), "{word}");
        }
        assert_eq!(lang_name("cobol"), None);
        assert_eq!(TABLE.map(|l| l.name), LANGS);
    }

    #[test]
    fn javascript_has_the_shared_rules_of_typescript() {
        let p = load("javascript").unwrap();
        assert!(p.rule("JS-DOM-01").is_some() && p.rule("TS-ASYNC-01").is_some() && p.rule("TS-CORE-15").is_some());
        assert!(!p.rules.iter().any(|r| r.group() == "TYPE"), "a rule about types");
        assert!(p.scans.iter().any(|s| s.id == "async-foreach") && p.scans.iter().any(|s| s.id == "html-sink"));
        let ts = load("typescript").unwrap();
        assert!(ts.rule("JS-MOD-01").is_none() && ts.scans.iter().any(|s| s.id == "html-sink"));
        assert!(ts.rule("JS-NODE-03").unwrap().applies("typescript", Some("5.4")), "a year is no version of TypeScript");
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
        assert!(load("cobol").is_err());
    }
}
