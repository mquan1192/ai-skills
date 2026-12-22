//! Command words and options (03-commands.md § 3, A-1…A-7). Source: `argparse`.
//!
//! `os_args` and `route` pick the command; `Spec` + `parse` read its options the way `argparse` did:
//! A-1 `--opt value` / `--opt=value`, any order, `--`; A-2 unique prefixes unless `abbrev: false`; A-3 append;
//! A-4 optional positionals; A-5 `choices` / int failures are bad use; A-7 `-h` / `--help` on stdout, exit 0.
//! A hand-written loop, not `lexopt` (RS-04 CHOICE-9): prefixes, negative numbers and argparse's error cases
//! need the raw words.

use crate::err::QErr;

/// What an option takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptKind {
    /// `store_true`.
    Flag,
    /// `store` (one value; the last one wins).
    Value,
    /// `append` (A-3).
    Append,
    /// `count` (`-v -v`).
    Count,
}

/// One option of a `Spec`.
#[derive(Debug, Clone, Copy)]
pub struct Opt {
    /// Long name without `--`; also the key in `Args`.
    pub long: &'static str,
    pub short: Option<char>,
    pub kind: OptKind,
    /// `choices=` (empty = any).
    pub choices: &'static [&'static str],
    /// `type=int`.
    pub int: bool,
    pub help: &'static str,
}

impl Opt {
    const fn new(long: &'static str, kind: OptKind) -> Opt {
        Opt { long, short: None, kind, choices: &[], int: false, help: "" }
    }
    pub const fn flag(long: &'static str) -> Opt {
        Opt::new(long, OptKind::Flag)
    }
    pub const fn value(long: &'static str) -> Opt {
        Opt::new(long, OptKind::Value)
    }
    pub const fn append(long: &'static str) -> Opt {
        Opt::new(long, OptKind::Append)
    }
    pub const fn count(long: &'static str) -> Opt {
        Opt::new(long, OptKind::Count)
    }
    pub const fn short(mut self, c: char) -> Opt {
        self.short = Some(c);
        self
    }
    pub const fn choices(mut self, c: &'static [&'static str]) -> Opt {
        self.choices = c;
        self
    }
    pub const fn int(mut self) -> Opt {
        self.int = true;
        self
    }
    pub const fn help(mut self, h: &'static str) -> Opt {
        self.help = h;
        self
    }
    fn takes_value(&self) -> bool {
        matches!(self.kind, OptKind::Value | OptKind::Append)
    }
}

/// How many words a positional takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nargs {
    One,
    /// `nargs="?"` (A-4).
    Optional,
    /// `nargs="*"`.
    Many,
    /// `nargs="+"`.
    OneOrMore,
}

/// One positional of a `Spec`.
#[derive(Debug, Clone, Copy)]
pub struct Pos {
    pub name: &'static str,
    pub nargs: Nargs,
    pub help: &'static str,
}

impl Pos {
    pub const fn one(name: &'static str) -> Pos {
        Pos { name, nargs: Nargs::One, help: "" }
    }
    pub const fn optional(name: &'static str) -> Pos {
        Pos { name, nargs: Nargs::Optional, help: "" }
    }
    pub const fn many(name: &'static str) -> Pos {
        Pos { name, nargs: Nargs::Many, help: "" }
    }
    pub const fn one_or_more(name: &'static str) -> Pos {
        Pos { name, nargs: Nargs::OneOrMore, help: "" }
    }
    pub const fn help(mut self, h: &'static str) -> Pos {
        self.help = h;
        self
    }
    fn min(&self) -> usize {
        usize::from(matches!(self.nargs, Nargs::One | Nargs::OneOrMore))
    }
}

/// The options of one command (an `ArgumentParser`).
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    /// `q <group> <command>`, used in usage and error lines.
    pub prog: &'static str,
    pub opts: &'static [Opt],
    pub pos: &'static [Pos],
    /// `allow_abbrev` (A-2): q-flow sets false.
    pub abbrev: bool,
    /// The script's own `error()` (C-EXIT-3): q-flow prints `REFUSED: … (q flow … --help)` and exits 1. `None` =
    /// plain argparse: exit 2, `<prog>: <reason>` on stderr.
    pub on_error: Option<fn(&str) -> QErr>,
}

impl Spec {
    pub const fn new(prog: &'static str, opts: &'static [Opt], pos: &'static [Pos]) -> Spec {
        Spec { prog, opts, pos, abbrev: true, on_error: None }
    }
    pub const fn no_abbrev(mut self) -> Spec {
        self.abbrev = false;
        self
    }
    pub const fn on_error(mut self, f: fn(&str) -> QErr) -> Spec {
        self.on_error = Some(f);
        self
    }

    fn err(&self, msg: &str) -> QErr {
        match self.on_error {
            Some(f) => f(msg),
            None => QErr::usage(format!("{}: {msg}", self.prog)),
        }
    }

    /// The `--help` text (A-7: not compared with Python's).
    pub fn help_text(&self) -> String {
        let mut s = format!("usage: {} [options]", self.prog);
        for p in self.pos {
            s.push(' ');
            s.push_str(&match p.nargs {
                Nargs::One => p.name.to_string(),
                Nargs::Optional => format!("[{}]", p.name),
                Nargs::Many => format!("[{} ...]", p.name),
                Nargs::OneOrMore => format!("{} [{} ...]", p.name, p.name),
            });
        }
        s.push('\n');
        for p in self.pos.iter().filter(|p| !p.help.is_empty()) {
            s.push_str(&format!("  {:<24} {}\n", p.name, p.help));
        }
        s.push_str(&format!("  {:<24} {}\n", "-h, --help", "show this help and exit"));
        for o in self.opts {
            let mut name = format!("--{}", o.long);
            if let Some(c) = o.short {
                name = format!("-{c}, {name}");
            }
            if o.takes_value() {
                name.push_str(&format!(" {}", o.long.to_uppercase().replace('-', "_")));
            }
            s.push_str(&format!("  {name:<24} {}\n", o.help));
        }
        s
    }

    fn find_long(&self, name: &str) -> Result<&Opt, QErr> {
        if let Some(o) = self.opts.iter().find(|o| o.long == name) {
            return Ok(o);
        }
        if self.abbrev {
            let hits: Vec<&Opt> = self.opts.iter().filter(|o| o.long.starts_with(name)).collect();
            match hits.as_slice() {
                [one] => return Ok(one),
                [] => {}
                many => {
                    let names: Vec<String> = many.iter().map(|o| format!("--{}", o.long)).collect();
                    return Err(self.err(&format!("ambiguous option: --{name} could match {}", names.join(", "))));
                }
            }
        }
        Err(self.err(&format!("unrecognized arguments: --{name}")))
    }
}

/// The parsed words.
#[derive(Debug, Clone, Default)]
pub struct Args {
    vals: Vec<(&'static str, Vec<String>)>,
    counts: Vec<(&'static str, usize)>,
    pos: Vec<(&'static str, Vec<String>)>,
}

impl Args {
    fn push(&mut self, o: &Opt, v: String) {
        match self.vals.iter_mut().find(|(k, _)| *k == o.long) {
            Some((_, list)) => {
                if o.kind == OptKind::Value {
                    list.clear();
                }
                list.push(v);
            }
            None => self.vals.push((o.long, vec![v])),
        }
    }
    fn bump(&mut self, o: &Opt) {
        match self.counts.iter_mut().find(|(k, _)| *k == o.long) {
            Some((_, n)) => *n += 1,
            None => self.counts.push((o.long, 1)),
        }
    }
    /// A `Flag` was given.
    pub fn flag(&self, long: &str) -> bool {
        self.count(long) > 0
    }
    /// How often a `Flag` / `Count` option was given.
    pub fn count(&self, long: &str) -> usize {
        self.counts.iter().find(|(k, _)| *k == long).map_or(0, |(_, n)| *n)
    }
    /// The value of a `Value` option (the last one given).
    pub fn value(&self, long: &str) -> Option<&str> {
        self.values(long).last().map(String::as_str)
    }
    /// All values of an `Append` option, in order (A-3).
    pub fn values(&self, long: &str) -> &[String] {
        self.vals.iter().find(|(k, _)| *k == long).map_or(&[], |(_, v)| v.as_slice())
    }
    /// The value of an `int` option (checked by `parse`).
    pub fn int(&self, long: &str) -> Option<i64> {
        self.value(long).and_then(crate::text::py_int)
    }
    /// A one-word positional (`One` / `Optional`); `None` when an optional one was not given.
    pub fn pos(&self, name: &str) -> Option<&str> {
        self.pos_all(name).first().map(String::as_str)
    }
    /// All words of a positional.
    pub fn pos_all(&self, name: &str) -> &[String] {
        self.pos.iter().find(|(k, _)| *k == name).map_or(&[], |(_, v)| v.as_slice())
    }
}

fn looks_negative(w: &str) -> bool {
    w.len() > 1 && w.starts_with('-') && w.get(1..).is_some_and(|r| r.parse::<f64>().is_ok())
}

/// `_parse_optional`: the word is read as an option (or `--`), not as a value or a positional. A word that starts with
/// `-` and is no known option is still a plain word when it is `-`, a negative number or holds a space (`--note "- a"`).
fn is_option(spec: &Spec, w: &str) -> bool {
    if !w.starts_with('-') || w == "-" {
        return false;
    }
    let known = match w.strip_prefix("--") {
        Some(body) => {
            let name = body.split_once('=').map_or(body, |(n, _)| n);
            let hit = |long: &str| long == name || (spec.abbrev && !name.is_empty() && long.starts_with(name));
            hit("help") || spec.opts.iter().any(|o| hit(o.long))
        }
        None => w.chars().nth(1).is_some_and(|c| c == 'h' || spec.opts.iter().any(|o| o.short == Some(c))),
    };
    known || !(looks_negative(w) || w.contains(' '))
}

fn check_value(spec: &Spec, o: &Opt, v: &str) -> Result<(), QErr> {
    if !o.choices.is_empty() && !o.choices.contains(&v) {
        let list: Vec<String> = o.choices.iter().map(|c| format!("'{c}'")).collect();
        return Err(spec.err(&format!("argument --{}: invalid choice: '{v}' (choose from {})", o.long, list.join(", "))));
    }
    if o.int && crate::text::py_int(v).is_none() {
        return Err(spec.err(&format!("argument --{}: invalid int value: '{v}'", o.long)));
    }
    Ok(())
}

/// Parse `argv` (the words after the command). `Ok(None)` = help was printed on stdout (exit 0, A-7).
pub fn parse(spec: &Spec, argv: &[String]) -> Result<Option<Args>, QErr> {
    let mut a = Args::default();
    let mut words: Vec<String> = Vec::new();
    let mut i = 0;
    let has_help = |w: &str| spec.opts.iter().any(|o| o.long == w);
    while let Some(w) = argv.get(i) {
        i += 1;
        if w == "--" {
            words.extend(argv.get(i..).unwrap_or(&[]).iter().cloned());
            break;
        }
        if (w == "-h" && !spec.opts.iter().any(|o| o.short == Some('h'))) || (w == "--help" && !has_help("help")) {
            crate::out::text(&spec.help_text());
            return Ok(None);
        }
        if !is_option(spec, w) {
            words.push(w.clone());
            continue;
        }
        if let Some(body) = w.strip_prefix("--") {
            let (name, inline) = match body.split_once('=') {
                Some((n, v)) => (n, Some(v.to_owned())),
                None => (body, None),
            };
            let o = spec.find_long(name)?;
            if o.takes_value() {
                let v = match inline {
                    Some(v) => v,
                    None => match argv.get(i) {
                        Some(n) if !is_option(spec, n) => {
                            i += 1;
                            n.clone()
                        }
                        _ => return Err(spec.err(&format!("argument --{}: expected one argument", o.long))),
                    },
                };
                check_value(spec, o, &v)?;
                a.push(o, v);
            } else {
                if inline.is_some() {
                    return Err(spec.err(&format!("argument --{}: ignored explicit argument", o.long)));
                }
                a.bump(o);
            }
            continue;
        }
        let chars: Vec<char> = w.chars().skip(1).collect();
        let mut k = 0;
        while let Some(&c) = chars.get(k) {
            k += 1;
            let Some(o) = spec.opts.iter().find(|o| o.short == Some(c)) else {
                return Err(spec.err(&format!("unrecognized arguments: {w}")));
            };
            if o.takes_value() {
                let rest: String = chars.get(k..).map(|r| r.iter().collect()).unwrap_or_default();
                let v = if !rest.is_empty() {
                    rest
                } else if let Some(n) = argv.get(i).filter(|n| !is_option(spec, n)) {
                    i += 1;
                    n.clone()
                } else {
                    return Err(spec.err(&format!("argument -{c}: expected one argument")));
                };
                check_value(spec, o, &v)?;
                a.push(o, v);
                break;
            }
            a.bump(o);
        }
    }
    // positionals, in order; each takes what the later required ones leave
    let mut rest = words.as_slice();
    for (n, p) in spec.pos.iter().enumerate() {
        let later_min: usize = spec.pos.iter().skip(n + 1).map(Pos::min).sum();
        let avail = rest.len().saturating_sub(later_min);
        let take = match p.nargs {
            Nargs::One => 1.min(rest.len()),
            Nargs::Optional => 1.min(avail),
            Nargs::Many | Nargs::OneOrMore => avail,
        };
        if take < p.min() {
            let missing: Vec<&str> = spec.pos.iter().skip(n).filter(|p| p.min() > 0).map(|p| p.name).collect();
            return Err(spec.err(&format!("the following arguments are required: {}", missing.join(", "))));
        }
        let (now, later) = rest.split_at(take);
        a.pos.push((p.name, now.to_vec()));
        rest = later;
    }
    if !rest.is_empty() {
        return Err(spec.err(&format!("unrecognized arguments: {}", rest.join(" "))));
    }
    Ok(Some(a))
}

/// `std::env::args_os` without the program name; a non-UTF-8 word is bad use (exit 2, 04-crate-contracts § 3).
pub fn os_args() -> Result<Vec<String>, QErr> {
    std::env::args_os()
        .skip(1)
        .map(|a| a.into_string().map_err(|_| QErr::usage("q: an argument is not valid UTF-8")))
        .collect()
}

/// Longest match of `argv`'s leading words against the space-separated keys of `table`.
/// Returns the entry and the words after the match.
pub fn route<'a, T: Copy>(table: &[(&str, T)], argv: &'a [String]) -> Option<(T, &'a [String])> {
    let mut best: Option<(usize, T)> = None;
    for (key, entry) in table {
        let words: Vec<&str> = key.split(' ').filter(|w| !w.is_empty()).collect();
        let n = words.len();
        if n == 0 || n > argv.len() {
            continue;
        }
        let hit = words.iter().zip(argv.iter()).all(|(w, a)| *w == a.as_str());
        if hit && best.is_none_or(|(m, _)| n > m) {
            best = Some((n, *entry));
        }
    }
    best.and_then(|(n, e)| argv.get(n..).map(|rest| (e, rest)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn longest_match_wins() {
        let t: &[(&str, u8)] = &[("hook", 1), ("hook kb-guard", 2), ("flow", 3), ("flow task tier", 4)];
        let a = s(&["hook", "kb-guard", "pre"]);
        assert_eq!(route(t, &a).map(|(e, r)| (e, r.len())), Some((2, 1)));
        let a = s(&["hook", "--plugin", "q-core"]);
        assert_eq!(route(t, &a).map(|(e, r)| (e, r.len())), Some((1, 2)));
        let a = s(&["flow", "task", "tier", "x"]);
        assert_eq!(route(t, &a).map(|(e, _)| e), Some(4));
        assert!(route(t, &s(&["nope"])).is_none());
        assert!(route(t, &s(&[])).is_none());
    }

    static OPTS: &[Opt] = &[
        Opt::value("root"),
        Opt::value("rows").int(),
        Opt::append("file").short('f'),
        Opt::flag("json"),
        Opt::value("level").choices(&["low", "high"]),
        Opt::count("verbose").short('v'),
    ];
    static POS: &[Pos] = &[Pos::one("card"), Pos::optional("part"), Pos::many("rest")];
    static SPEC: Spec = Spec::new("q flow task", OPTS, POS);

    fn refused(msg: &str) -> QErr {
        QErr::refused(format!("{msg} (q flow task --help)"))
    }

    #[test]
    fn argparse_rules() -> Result<(), QErr> {
        // A-1, A-3, short bundling, int, negative number as a positional
        let a = parse(&SPEC, &s(&["C1", "--root=R", "-vv", "-fa.md", "--file", "b.md", "--rows", " 3 ", "P", "-5", "x"]))?
            .ok_or_else(|| QErr::failed("help"))?;
        assert_eq!(a.value("root"), Some("R"));
        assert_eq!(a.count("verbose"), 2);
        assert_eq!(a.values("file"), ["a.md", "b.md"]);
        assert_eq!(a.int("rows"), Some(3));
        assert_eq!((a.pos("card"), a.pos("part"), a.pos_all("rest")), (Some("C1"), Some("P"), &s(&["-5", "x"])[..]));
        assert!(!a.flag("json"));
        // A-2: unique prefix; ambiguous --ro; refused without abbrev
        let a = parse(&SPEC, &s(&["C", "--js", "--roo", "R"]))?.ok_or_else(|| QErr::failed("help"))?;
        assert!(a.flag("json") && a.value("root") == Some("R") && a.pos("part").is_none());
        assert_eq!(parse(&SPEC, &s(&["C", "--ro", "x"])).err().map(|e| e.exit_code()), Some(2));
        let strict = SPEC.no_abbrev().on_error(refused);
        let e = parse(&strict, &s(&["C", "--js"])).err();
        assert_eq!(e.as_ref().map(QErr::exit_code), Some(1));
        assert_eq!(e.map(|e| e.line()), Some("REFUSED: unrecognized arguments: --js (q flow task --help)".into()));
        // A-5, missing value, missing positional, extra words, `--`
        assert!(parse(&SPEC, &s(&["C", "--level", "mid"])).is_err());
        assert!(parse(&SPEC, &s(&["C", "--rows", "x"])).is_err());
        assert!(parse(&SPEC, &s(&["C", "--root"])).is_err());
        assert!(parse(&SPEC, &s(&["C", "--json=1"])).is_err());
        assert!(parse(&SPEC, &s(&[])).is_err());
        let a = parse(&SPEC, &s(&["C", "--", "--json"]))?.ok_or_else(|| QErr::failed("help"))?;
        assert_eq!(a.pos("part"), Some("--json"));
        // a word that starts with `-` and holds a space is a value / a positional, unless it names an option
        let a = parse(&SPEC, &s(&["- a b", "--root", "-x y", "--file", "--no such"]))?.ok_or_else(|| QErr::failed("help"))?;
        assert_eq!((a.pos("card"), a.value("root")), (Some("- a b"), Some("-x y")));
        assert_eq!(a.values("file"), ["--no such"]);
        let a = parse(&SPEC, &s(&["C", "--root=- a b", "-fa b"]))?.ok_or_else(|| QErr::failed("help"))?;
        assert_eq!((a.value("root"), a.value("file")), (Some("- a b"), Some("a b")));
        assert!(parse(&SPEC, &s(&["C", "--root", "--file=a b"])).is_err());
        assert!(parse(&SPEC, &s(&["C", "--root", "-x"])).is_err());
        assert!(parse(&SPEC, &s(&["C", "--root", "--"])).is_err());
        // A-7
        let (o, _, code) = crate::out::capture(|| match parse(&SPEC, &s(&["C", "-h"])) {
            Ok(None) => 0,
            _ => 9,
        });
        assert_eq!(code, 0);
        assert!(o.starts_with("usage: q flow task [options] card [part] [rest ...]"));
        Ok(())
    }
}
