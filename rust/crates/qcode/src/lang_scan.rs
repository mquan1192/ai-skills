//! `q code lang-scan`: candidates for the rules of a pack, on whole files or on the added lines of a patch. New in
//! 4.0.0, no Python source.
//!
//! A candidate is a place to look at, not a finding. Scan patterns only read files; `--lint --apply` also runs the lint
//! tool of the language, which runs project code.

use crate::go_check::{float_opt, list_json, usage_error};
use crate::lint::{self, Setup};
use crate::pack::{self, LANGS, Pack, Rule, Scan};
use crate::shortcuts::os_error_text;
use crate::{lang_detect, mask, mask_lang, patch};
use qlib::args::{self, Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::Re;
use qlib::{fs, obj, out, re_static};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const PROG: &str = "q code lang-scan";
const SPEC: Spec = Spec::new(
    PROG,
    &[
        Opt::value("lang").help("a language of `q code rules`, e.g. rust, python, sql"),
        Opt::append("files").help("files or folders to scan"),
        Opt::value("patch").help("unified diff: only its added lines count"),
        Opt::value("root").help("project folder after the change (default: .)"),
        Opt::flag("beta").help("beta rules too"),
        Opt::value("max").int().help("candidates to print (default 50, 0 = all)"),
        Opt::flag("json").help("machine output"),
        Opt::flag("lint").help("the mapped lints too: prints the commands, runs them with --apply"),
        Opt::flag("apply").help("with --lint: run the lint tools (trusted code only)"),
        Opt::value("cargo").help("full path of cargo"),
        Opt::value("go").help("full path of go"),
        Opt::value("staticcheck").help("full path of staticcheck (Go; without it, the one on PATH or none)"),
        Opt::value("tidy").help("full path of clang-tidy"),
        Opt::value("build-dir").help("folder of compile_commands.json"),
        Opt::value("timeout").help("seconds for one lint tool (default 900)"),
    ],
    &[Pos::many("file").help("more files (after --files)")],
);

re_static!(FOLD, r"\(\?[a-z]*i[a-z]*[:)]");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static qlib::re::StaticRe> {
    vec![&FOLD]
}

/// Rounds over one file for a pattern that reports one place per match.
const MAX_ROUNDS: usize = 500;

/// Where to look in one file.
#[derive(Debug, Clone)]
struct Target {
    /// Path to print: relative to the root when the file is inside it.
    rel: String,
    path: PathBuf,
    /// Added lines of the patch; `None` = the whole file.
    lines: Option<BTreeMap<usize, String>>,
}

/// (path, line, rule code) -> how it was found.
type Hits = BTreeMap<(String, usize, &'static str), BTreeSet<String>>;

/// `.h` is C or C++; it counts only when `headers` says so.
fn file_of(lang: &str, name: &str, headers: bool) -> bool {
    // an ending may hold a dot itself: `blade.php`
    let ends = |e: &str| name.strip_suffix(e).is_some_and(|r| r.ends_with('.'));
    pack::lang(lang).is_some_and(|l| l.extensions.iter().any(|e| ends(e))) || (lang == "cpp" && headers && ends("h"))
}

/// Size from which a part of a file ends at the next top-level `}` (Rust, Go, C++) or empty line (the others, where one
/// class or one script may fill the file).
const PART: usize = 16_000;

/// `body` cut after such lines, with the offset of each part. The engine stops after a
/// number of steps, which a file of some thousand lines can use up; a pattern looks at one item at a time.
fn parts<'a>(lang: &str, body: &'a str) -> Vec<(usize, &'a str)> {
    let end = if mask_lang::knows(lang) { "" } else { "}" };
    let mut out = Vec::new();
    let (mut start, mut at) = (0, 0);
    for line in body.split_inclusive('\n') {
        at += line.len();
        if at - start >= PART && line.trim_end() == end {
            out.push((start, body.get(start..at).unwrap_or("")));
            start = at;
        }
    }
    out.push((start, body.get(start..).unwrap_or("")));
    out
}

/// The plain word in `(?P<at>word)`: a text without it has no match.
fn key_word(pattern: &str) -> Option<&str> {
    if pattern.contains("(?") && FOLD.get().is_none_or(|r| r.is_match(pattern)) {
        return None;
    }
    let word = pattern.split_once("(?P<at>")?.1.split(')').next()?;
    word.chars().all(char::is_alphanumeric).then_some(word)
}

/// Byte offsets that `re` reports in `body`.
fn places(lang: &str, re: &Re, body: &str) -> Result<Vec<usize>, QErr> {
    let key = key_word(re.pattern()).unwrap_or("");
    let mut out = Vec::new();
    for (start, part) in parts(lang, body).into_iter().filter(|(_, p)| p.contains(key)) {
        out.extend(places_in(re, part)?.into_iter().map(|i| start + i));
    }
    Ok(out)
}

/// `places` in one part. A pattern with a group `at` tells one place per match (one `go` statement of a function), so
/// that place is blanked and the text is searched again until nothing is left.
fn places_in(re: &Re, body: &str) -> Result<Vec<usize>, QErr> {
    let mut found = BTreeSet::new();
    let mut text = body.to_owned();
    for _ in 0..MAX_ROUNDS {
        let mut spans = Vec::new();
        let mut pos = 0;
        while let Some(m) = re.try_search_at(&text, pos)? {
            let at = m.name("at").map(|w| (w.as_ptr() as usize - text.as_ptr() as usize, w.len()));
            // a pattern may start in the indent: the place is the first character that is no space
            let indent = m.as_str().len() - m.as_str().trim_start().len();
            spans.push(at.map_or((m.start() + indent, m.end()), |(a, n)| (a, a + n)));
            // an empty match moves on by one character
            let next = m.end() + text.get(m.end()..).and_then(|r| r.chars().next()).map_or(1, char::len_utf8);
            pos = if m.end() > m.start() { m.end() } else { next };
            if pos > text.len() {
                break;
            }
        }
        let before = found.len();
        found.extend(spans.iter().map(|s| s.0));
        if re.groups() == 0 || found.len() == before {
            break;
        }
        for (a, b) in spans {
            text.replace_range(a..b, &" ".repeat(b - a));
        }
    }
    Ok(found.into_iter().collect())
}

/// The compiled patterns of one run.
struct Scanner<'a> {
    lang: &'static str,
    list: Vec<(&'a Scan, Re)>,
}

impl<'a> Scanner<'a> {
    fn new(p: &'a Pack, rules: &[&Rule]) -> Result<Scanner<'a>, QErr> {
        let mut list = Vec::new();
        for s in p.scans.iter().filter(|s| rules.iter().any(|r| r.code == s.code)) {
            list.push((s, Re::new(s.pattern, 0)?));
        }
        Ok(Scanner { lang: p.lang, list })
    }

    /// `(line, scan pattern)` in one file; the second list names patterns that gave up on it.
    fn scan(&self, rel: &str, src: &str) -> (Vec<(usize, &'a Scan)>, Vec<&'a str>) {
        // in ERB `<%-` is a statement that trims the indent, elsewhere raw output
        let erb = rel.ends_with(".erb").then(|| src.replace("<%-", "<% "));
        let src = erb.as_deref().unwrap_or(src);
        let code = mask::code_only(self.lang, src);
        let starts: Vec<usize> = std::iter::once(0).chain(src.match_indices('\n').map(|(i, _)| i + 1)).collect();
        let (mut hits, mut gave_up) = (Vec::new(), Vec::new());
        for (scan, re) in &self.list {
            // a Sass rule says nothing about plain CSS (`@import "tailwindcss"`) or Less
            if scan.id.starts_with("sass-") && (rel.ends_with(".css") || rel.ends_with(".less")) {
                continue;
            }
            // `class={{this.name}}` is the normal form of an Ember template
            if scan.id == "unquoted-value" && rel.ends_with(".hbs") {
                continue;
            }
            let body = match scan.scope {
                "raw" => src.to_owned(),
                "nontest" if mask::test_file(self.lang, rel) => continue,
                "nontest" if self.lang == "rust" => mask::without_tests(&code),
                "nontest" => mask_lang::without_tests(self.lang, &code),
                "nocomment" => mask::no_comments(self.lang, src),
                _ => code.clone(),
            };
            match places(self.lang, re, &body) {
                Ok(found) => {
                    // a raw pattern sees comments and strings, but the place it names is code; a pattern on text
                    // without comments may name a place inside a string
                    let seen = if scan.scope == "nocomment" { &body } else { &code };
                    let real = found.into_iter().filter(|i| seen.as_bytes().get(*i).is_some_and(|c| *c != b' '));
                    hits.extend(real.map(|i| (starts.partition_point(|s| *s <= i), *scan)));
                }
                Err(_) => gave_up.push(scan.id),
            }
        }
        (hits, gave_up)
    }
}

fn posix(path: &Path) -> String {
    fs::as_posix(path)
}

/// `path` as the report names it.
fn shown(root: &Path, path: &Path) -> String {
    let full = fs::abspath(path);
    let rel = fs::relpath(&full, &fs::abspath(root)).map(|r| r.replace('\\', "/"));
    rel.ok().filter(|r| !r.starts_with("../")).unwrap_or_else(|| posix(&full))
}

/// Targets of `--files`; a folder counts with everything below it. `Err` = a name that is no file or folder.
fn from_files(lang: &str, root: &Path, names: &[String], notes: &mut Vec<String>) -> Result<Vec<Target>, String> {
    let mut all = BTreeMap::new();
    let mut add = |path: PathBuf| {
        let rel = shown(root, &path);
        all.entry(rel.clone()).or_insert(Target { rel, path, lines: None });
    };
    for name in names {
        let path = [root.join(name), PathBuf::from(name)].into_iter().find(|p| p.exists()).ok_or_else(|| name.clone())?;
        if path.is_dir() {
            let headers = lang == "cpp";
            fs::walk(&path, &mut |w| {
                w.dirs.retain(|d| !d.starts_with('.') && !["target", "node_modules", "vendor"].contains(&d.as_str()));
                w.files.iter().filter(|f| file_of(lang, f, headers)).for_each(|f| add(w.dir.join(f)));
            });
        } else if file_of(lang, name, true) {
            add(path);
        } else {
            notes.push(format!("{name}: not a {lang} file"));
        }
    }
    Ok(all.into_values().collect())
}

fn from_patch(lang: &str, root: &Path, body: &str) -> Vec<Target> {
    let headers = lang == "cpp" && lang_detect::detect(root).iter().any(|f| f.lang == "cpp");
    patch::parse(body)
        .into_iter()
        .filter(|(rel, lines)| !lines.is_empty() && file_of(lang, rel, headers))
        .map(|(rel, lines)| Target { path: root.join(&rel), rel, lines: Some(lines) })
        .collect()
}

/// Text in the encoding it was written in. The bytes of Shift_JIS can hold a backslash or a brace that is no such
/// character, which would mislead the masks.
pub(crate) fn readable(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| {
        let b = e.as_bytes();
        qlib::enc::decode_any(b).map_or_else(|| String::from_utf8_lossy(b).into_owned(), |(s, _)| s)
    })
}

/// The text of a target, and the lines to keep (`None` = all). `Err` = why it is not scanned.
fn load(t: &Target, notes: &mut Vec<String>) -> Result<(String, Option<BTreeSet<usize>>), String> {
    let name = t.path.to_string_lossy();
    let bytes = std::fs::read(&t.path).map_err(|e| format!("{}: {}", t.rel, os_error_text(&e, &name)))?;
    let src = readable(bytes);
    let Some(lines) = &t.lines else { return Ok((src, None)) };
    let now: Vec<&str> = src.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let same = |(n, s): (&usize, &String)| (now.get(n.saturating_sub(1)) == Some(&s.as_str())).then_some(*n);
    let keep: BTreeSet<usize> = lines.iter().filter_map(same).collect();
    if keep.is_empty() {
        return Err(format!("{}: the file is not the one the patch leads to (check --root)", t.rel));
    }
    if keep.len() < lines.len() {
        notes.push(format!("{}: {} added line(s) differ from the file and were left out", t.rel, lines.len() - keep.len()));
    }
    Ok((src, Some(keep)))
}

/// Run one lint tool and add what it says about the targets. `Err` = the reason there is no complete result.
fn add_lints(rules: &[&Rule], job: &lint::Job, root: &Path, targets: &[(Target, Option<BTreeSet<usize>>)],
    timeout: f64, hits: &mut Hits) -> Result<(), String> {
    let real = |p: &Path| fs::normcase(&fs::realpath(p).to_string_lossy());
    let wanted: BTreeMap<String, _> = targets.iter().map(|(t, keep)| (real(&t.path), (t, keep))).collect();
    for m in lint::run(rules, job, timeout)? {
        let path = if m.path.is_absolute() { m.path.clone() } else { root.join(&m.path) };
        let Some((t, keep)) = wanted.get(&real(&path)) else { continue };
        if keep.as_ref().is_none_or(|k| k.contains(&m.line)) {
            hits.entry((t.rel.clone(), m.line, m.code)).or_default().insert(m.how);
        }
    }
    Ok(())
}

/// A lint command, or why there is none.
type Job = Result<lint::Job, String>;

/// The lint commands of the language, and a note when an optional one is not installed.
fn lint_jobs(lang: &str, rules: &[&Rule], s: &Setup<'_>) -> (Vec<Job>, Option<String>) {
    let first = lint::job(lang, rules, s);
    let more = match &first {
        Ok(j) if lang == "go" => lint::staticcheck_job(rules, s, &j.cwd),
        _ => None,
    };
    match more {
        Some(Ok(j)) => (vec![first, Ok(j)], None),
        Some(Err(why)) => (vec![first], Some(why)),
        None => (vec![first], None),
    }
}

/// Print the commands; the exit code.
fn dry_run(jobs: Vec<Job>, missing: Option<String>) -> i32 {
    let jobs = match jobs.into_iter().collect::<Result<Vec<_>, _>>() {
        Ok(jobs) => jobs,
        Err(why) => return usage_error(&why, "run the scan without --lint, or correct the paths"),
    };
    let cwd = jobs.first().map_or_else(PathBuf::new, |j| j.cwd.clone());
    let (many, them) = if jobs.len() > 1 { ("s", "them") } else { ("", "it") };
    out::line(&format!("DRY RUN: {} lint command{many} in {}", jobs.len(), cwd.display()));
    jobs.iter().for_each(|j| out::line(&format!("  {}", list_json(&j.argv))));
    if let Some(why) = missing {
        out::line(&format!("note: {why}"));
    }
    out::line(&format!("Next: add --apply to run {them} (trusted code only)."));
    0
}

/// Run every job; a broken one leaves a note and the next one still runs. `false` = at least one is not complete.
fn run_lints(rules: &[&Rule], jobs: Vec<Job>, root: &Path, read: &[(Target, Option<BTreeSet<usize>>)],
    timeout: f64, hits: &mut Hits, notes: &mut Vec<String>) -> bool {
    let before = notes.len();
    for job in jobs {
        if let Err(why) = job.and_then(|j| add_lints(rules, &j, root, read, timeout, hits)) {
            notes.push(format!("lint not complete: {why}"));
        }
    }
    notes.len() == before
}

struct Report<'a> {
    lang: &'static str,
    scanned: usize,
    skipped: usize,
    hits: &'a Hits,
    notes: &'a [String],
    max: usize,
}

impl Report<'_> {
    fn rows(&self) -> impl Iterator<Item = (&'static str, String, String)> {
        let how = |h: &BTreeSet<String>| h.iter().map(String::as_str).collect::<Vec<_>>().join(", ");
        self.hits.iter().take(self.max).map(move |((path, line, code), h)| (*code, format!("{path}:{line}"), how(h)))
    }

    /// The rules of the rows that are printed.
    fn rules<'p>(&self, p: &'p Pack) -> Vec<&'p Rule> {
        let codes: BTreeSet<&str> = self.rows().map(|r| r.0).collect();
        codes.into_iter().filter_map(|c| p.rule(c)).collect()
    }

    fn json(&self, p: &Pack) -> String {
        let rows = self.hits.iter().take(self.max).map(|((path, line, code), h)| {
            obj! {"code" => *code, "file" => path.clone(), "line" => *line, "how" => h.iter().cloned().collect::<Vec<_>>()}
        });
        let rules = self.rules(p).into_iter().map(|r| {
            obj! {"code" => r.code, "level" => r.level, "since" => r.since, "status" => r.status, "rule" => r.rule}
        });
        let v = obj! {
            "lang" => self.lang, "files" => self.scanned, "skipped" => self.skipped, "total" => self.hits.len(),
            "candidates" => Value::Array(rows.collect()), "rules" => Value::Array(rules.collect()),
            "notes" => self.notes.to_vec()
        };
        pyjson::dumps(&v, pyjson::Opts::default())
    }

    fn print(&self, p: &Pack) {
        let left = if self.skipped > 0 { format!(", {} not scanned", self.skipped) } else { String::new() };
        out::line(&format!("lang-scan {}: {} candidate(s) in {} file(s){left}", self.lang, self.hits.len(), self.scanned));
        for (code, place, how) in self.rows() {
            out::line(&format!("{code}  {place}  {how}"));
        }
        if self.hits.len() > self.max {
            out::line(&format!("... {} more: --max 0 prints all", self.hits.len() - self.max));
        }
        for r in self.rules(p) {
            let mark = if r.beta() { ", beta: a suggestion only" } else { "" };
            out::line(&format!("{} ({}{mark}): {}", r.code, r.level, r.rule));
        }
        self.notes.iter().for_each(|n| out::line(&format!("note: {n}")));
        if !self.hits.is_empty() {
            out::line("A candidate is not a finding: confirm each one in its context.");
        }
    }
}

fn program<'a>(a: &'a Args, lang: &str) -> Option<&'a str> {
    a.value(match lang {
        "rust" => "cargo",
        "go" => "go",
        _ => "tidy",
    })
}

/// `q code lang-scan --lang L (--files F… | --patch FILE) …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let word = a.value("lang").unwrap_or_default();
    let Some(lang) = pack::lang_name(word) else {
        let what = if word.is_empty() { "no --lang".to_owned() } else { format!("no rule pack for {word}") };
        return Ok(usage_error(&what, &format!("use --lang with one of {}", LANGS.join(", "))));
    };
    let timeout = float_opt(&a, PROG, "timeout", 900.0)?;
    let root = Path::new(a.value("root").unwrap_or("."));
    if !root.is_dir() {
        return Ok(usage_error(&format!("no folder {}", root.display()), "pass the project folder with --root"));
    }
    let names: Vec<String> = a.values("files").iter().chain(a.pos_all("file")).cloned().collect();
    let mut notes = Vec::new();
    let targets = match (a.value("patch"), names.is_empty()) {
        (Some(file), true) => match std::fs::read(file) {
            Ok(b) => {
                let body = readable(b);
                if !body.trim().is_empty() && patch::parse(&body).is_empty() && !body.contains("+++ /dev/null") {
                    return Ok(usage_error(
                        &format!("no changed text file in {file}"),
                        "pass a unified diff, e.g. from `q review change-set --patch`",
                    ));
                }
                from_patch(lang, root, &body)
            }
            Err(e) => return Ok(usage_error(&os_error_text(&e, file), "pass the patch file with --patch")),
        },
        (None, false) => match from_files(lang, root, &names, &mut notes) {
            Ok(t) => t,
            Err(name) => return Ok(usage_error(&format!("no file {name}"), "pass paths below --root")),
        },
        _ => return Ok(usage_error("give either --files or --patch", "e.g. --files src/a.rs, or --patch CHANGE.patch")),
    };

    let p = pack::load(lang)?;
    let version = lang_detect::version_of(root, lang);
    let rules: Vec<&Rule> = p
        .rules
        .iter()
        .filter(|r| (a.flag("beta") || !r.beta()) && r.applies(lang, version.as_deref()))
        .collect();
    if let Some(v) = &version
        && let Some(s) = p.scans.iter().find(|s| p.rule(s.code).is_some_and(|r| !r.applies(lang, Some(v))))
    {
        let since = p.rule(s.code).map_or("", |r| r.since);
        notes.push(format!("{} skipped: it needs {since}, the project states {v}", s.code));
    }
    // 0 candidates of a pack in beta must not read as "nothing found"
    let left_out = |r: &&Rule| {
        r.beta() && r.applies(lang, version.as_deref()) && p.scans.iter().any(|s| s.code == r.code)
    };
    let beta = p.rules.iter().filter(left_out).count();
    if beta > 0 && !a.flag("beta") && !targets.is_empty() {
        notes.push(format!("{beta} beta rule(s) with a scan pattern left out: --beta adds them"));
    }

    let mut jobs = Vec::new();
    if a.flag("lint") {
        let source = |t: &&Target| !t.rel.ends_with(".h") && !t.rel.ends_with(".hpp");
        let files = targets.iter().filter(source).map(|t| t.path.clone()).collect();
        let (build_dir, staticcheck) = (a.value("build-dir"), a.value("staticcheck"));
        let setup = Setup { root, program: program(&a, lang), staticcheck, build_dir, files };
        let (found, missing) = lint_jobs(lang, &rules, &setup);
        if !a.flag("apply") {
            return Ok(dry_run(found, missing));
        }
        jobs = found;
        notes.extend(missing);
    }

    let scanner = Scanner::new(&p, &rules)?;
    let mut hits = Hits::new();
    let mut read = Vec::new();
    let mut skipped = 0;
    for t in targets {
        let (src, keep) = match load(&t, &mut notes) {
            Ok(x) => x,
            Err(why) => {
                notes.push(why);
                skipped += 1;
                continue;
            }
        };
        let (found, gave_up) = scanner.scan(&t.rel, &src);
        for (line, scan) in found {
            if keep.as_ref().is_none_or(|k| k.contains(&line)) {
                hits.entry((t.rel.clone(), line, scan.code)).or_default().insert(format!("scan:{}", scan.id));
            }
        }
        notes.extend(gave_up.iter().map(|id| format!("{}: scan:{id} gave up (text too complex), read the file", t.rel)));
        read.push((t, keep));
    }
    let mut incomplete = read.is_empty() && skipped > 0;
    if !read.is_empty() {
        incomplete |= !run_lints(&rules, jobs, root, &read, timeout, &mut hits, &mut notes);
    }
    let max = a.int("max").unwrap_or(50);
    let max = usize::try_from(max).ok().filter(|n| *n > 0).unwrap_or(usize::MAX);
    let report = Report { lang, scanned: read.len(), skipped, hits: &hits, notes: &notes, max };
    if a.flag("json") {
        out::line(&report.json(&p));
    } else {
        report.print(&p);
    }
    Ok(if !hits.is_empty() {
        1
    } else if incomplete {
        2
    } else {
        0
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Lab;

    fn run(argv: &[&str]) -> (String, String, i32) {
        let argv: Vec<String> = argv.iter().map(|s| (*s).to_owned()).collect();
        crate::testing::capture(|| qlib::err::finish(main(&argv)))
    }

    fn samples(lang: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../shared/rules/samples").join(lang)
    }

    /// Lines of a sample that must be flagged. Rust and Go name them here; in the other languages such a line ends with
    /// a comment whose last word is `flagged`.
    fn expected(id: &str, src: &str) -> Vec<usize> {
        match id {
            "go-no-owner" => vec![7, 22],
            "unsafe-no-safety" => vec![3, 11, 17],
            "unwrap-nontest" => vec![2],
            _ => {
                let word = |l: &str| l.trim_end().trim_end_matches(['-', '>', '*', '/', ' ']).ends_with("flagged");
                let marked = src.lines().enumerate().filter(|(_, l)| word(l));
                marked.map(|(i, _)| i + 1).collect()
            }
        }
    }

    // Red proof: remove one row of a scan table, or change its pattern, and this test fails for its bad sample.
    #[test]
    fn every_pattern_finds_its_bad_sample_and_not_the_good_one() {
        for lang in LANGS {
            let p = pack::own(lang).unwrap();
            let rules: Vec<&Rule> = p.rules.iter().collect();
            let scanner = Scanner::new(&p, &rules).unwrap();
            let sample = |name: &str| {
                let files = pack::lang(lang).unwrap().extensions.iter().map(|e| samples(lang).join(format!("{name}.{e}")));
                std::fs::read_to_string(files.clone().find(|f| f.is_file()).unwrap_or_else(|| panic!("no {lang} sample {name}")))
                    .unwrap()
            };
            for s in &p.scans {
                let lines = |src: &str| -> Vec<usize> {
                    let (hits, gave_up) = scanner.scan("src/a", src);
                    assert!(gave_up.is_empty());
                    hits.iter().filter(|(_, x)| x.id == s.id).map(|h| h.0).collect()
                };
                let bad = sample(&format!("{}.bad", s.id));
                assert!(!expected(s.id, &bad).is_empty(), "{}: mark the lines of its bad sample", s.id);
                assert_eq!(lines(&bad), expected(s.id, &bad), "{}", s.id);
                assert_eq!(lines(&sample(&format!("{}.good", s.id))), Vec::<usize>::new(), "{}", s.id);
            }
        }
    }

    // `rules.bad` and `rules.good` of a q-lang language hold one section per rule, opened by a comment with its code.
    #[test]
    fn every_rule_of_q_lang_has_a_bad_and_a_good_case() {
        for lang in LANGS.into_iter().filter(|l| mask_lang::knows(l)) {
            let p = pack::own(lang).unwrap();
            let rules: Vec<&Rule> = p.rules.iter().collect();
            let scanner = Scanner::new(&p, &rules).unwrap();
            for kind in ["bad", "good"] {
                let files = pack::lang(lang).unwrap().extensions.iter().map(|e| samples(lang).join(format!("rules.{kind}.{e}")));
                let src = std::fs::read_to_string(files.clone().find(|f| f.is_file()).unwrap()).unwrap();
                let head = |l: &str| p.rule(l.trim().trim_matches(['/', '#', '-', ' ', '*', '<', '!', '>'])).map(|r| r.code);
                let marks: Vec<(usize, &str)> = src.lines().enumerate().filter_map(|(i, l)| Some((i + 1, head(l)?))).collect();
                let codes: Vec<&str> = p.rules.iter().map(|r| r.code).collect();
                let mut heads: Vec<&str> = marks.iter().map(|m| m.1).collect();
                heads.sort_unstable();
                assert_eq!(heads, codes, "{lang} {kind}: one section per rule");
                let section = |n: usize| marks.iter().rev().find(|m| m.0 <= n).map_or("", |m| m.1);
                let (hits, gave_up) = scanner.scan("src/a", &src);
                assert!(gave_up.is_empty(), "{lang} {kind}: {gave_up:?}");
                if kind == "good" {
                    assert!(hits.is_empty(), "{lang}: the good cases are flagged at {:?}", hits.iter().map(|h| h.0).collect::<Vec<_>>());
                }
                for (line, s) in &hits {
                    assert_eq!(section(*line), s.code, "{lang}, line {line}: scan:{}", s.id);
                }
                for s in p.scans.iter().filter(|_| kind == "bad") {
                    assert!(hits.iter().any(|h| h.1.id == s.id), "{lang}: the bad case of {} is not flagged by {}", s.code, s.id);
                }
            }
        }
    }

    fn lines_of(lang: &str, src: &str) -> Vec<usize> {
        let p = pack::load(lang).unwrap();
        let rules: Vec<&Rule> = p.rules.iter().collect();
        let mut l: Vec<usize> = Scanner::new(&p, &rules).unwrap().scan("src/a", src).0.iter().map(|h| h.0).collect();
        l.sort_unstable();
        l
    }

    #[test]
    fn a_pattern_knows_the_kind_of_file() {
        let p = pack::own("html").unwrap();
        let rules: Vec<&Rule> = p.rules.iter().collect();
        let scanner = Scanner::new(&p, &rules).unwrap();
        let hits = |rel: &str, src: &str| scanner.scan(rel, src).0.len();
        assert_eq!((hits("a.html.erb", "<%- if x -%>"), hits("a.ejs", "<%- x %>")), (0, 1));
        assert_eq!((hits("a.hbs", "<p class={{x}}>"), hits("a.njk", "<p class={{x}}>")), (0, 1));
    }

    #[test]
    fn shift_jis_source_is_read() {
        // the second byte of the character in the string is a backslash: read as UTF-8 it would hide the quote
        let src = readable(b"void f() {\n  g(\"\x95\x5c\");\n  delete p;\n}\n".to_vec());
        assert!(src.contains("g(\"表\")"), "{src}");
        assert_eq!(lines_of("cpp", &src), [3]);
    }

    #[test]
    fn every_go_statement_of_a_function_counts() {
        assert_eq!(lines_of("go", "package a\n\nfunc F() {\n\tgo a()\n\tgo b()\n}\n"), [4, 5]);
        assert_eq!(lines_of("go", "package a\r\n\r\nfunc F() {\r\n\tgo a()\r\n}\r\n"), [4]);
    }

    #[test]
    fn a_long_file_is_scanned_to_the_end() {
        let filler = "fn f() {\n    // text\n    let a = [1, 2, 3];\n}\n".repeat(20_000);
        let src = format!("{filler}fn g() {{\n    unsafe {{ h() }}\n}}\n// SAFETY: fine\nunsafe impl Send for A {{}}\n");
        assert_eq!(lines_of("rust", &src), [80_002]);
        let cut: usize = parts("rust", &src).iter().map(|(_, p)| p.len()).sum();
        assert_eq!(cut, src.len());
    }

    #[test]
    fn code_in_comments_and_strings_does_not_count() {
        assert_eq!(lines_of("rust", "fn a() {\n    let s = \"unsafe { }\"; /* unsafe { } */\n}\n"), Vec::<usize>::new());
        assert_eq!(lines_of("rust", "fn a() { x.unwrap(); y.unwrap() }\n// é\nfn b() { z.unwrap() }\n"), [1, 1, 3]);
        assert_eq!(lines_of("rust", "unsafe impl Send for A {}\nunsafe impl Sync for A {}\n"), [1, 2]);
    }

    #[test]
    fn a_patch_counts_added_lines_only() {
        let lab = Lab::new(&[("src/a.rs", "fn a() {\n    x.unwrap();\n    y.unwrap();\n}\n")]);
        let root = lab.text();
        let write = |body: &str| {
            lab.write("c.patch", body);
            lab.path().join("c.patch").to_string_lossy().into_owned()
        };
        let file = write("--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,3 +1,4 @@\n fn a() {\n     x.unwrap();\n+    y.unwrap();\n }\n");
        let (o, _, c) = run(&["--lang", "rust", "--patch", &file, "--root", &root]);
        assert_eq!(c, 1);
        assert!(o.starts_with("lang-scan rust: 1 candidate(s) in 1 file(s)\nRUST-ERR-01  src/a.rs:3  scan:unwrap-nontest\n"), "{o}");
        assert!(o.contains("RUST-ERR-01 (high): ") && o.contains("not a finding"));
        // another language, a patch that only removes, and a folder that is not the state after the change
        assert_eq!(run(&["--lang", "go", "--patch", &file, "--root", &root]).2, 0);
        lab.write("src/a.rs", "fn other() {}\n");
        let (o, _, c) = run(&["--lang", "rust", "--patch", &file, "--root", &root]);
        assert!(c == 2 && o.contains("0 file(s), 1 not scanned") && o.contains("check --root"), "{o}");
        let gone = write("--- a/src/a.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-x\n");
        assert_eq!(run(&["--lang", "rust", "--patch", &gone, "--root", &root]).2, 0);
        let junk = write("hello\n");
        assert_eq!(run(&["--lang", "rust", "--patch", &junk, "--root", &root]).2, 2);
    }

    #[test]
    fn files_folders_tests_and_max() {
        let lab = Lab::new(&[
            ("src/a.rs", "fn a() { x.unwrap(); }\nfn b() { x.unwrap(); }\n"),
            ("src/b.rs", "#[test]\nfn a() { x.unwrap(); }\n"),
            ("tests/c.rs", "fn a() { x.unwrap(); }\n"),
            ("target/d.rs", "fn a() { x.unwrap(); }\n"),
            ("n.txt", "x"),
        ]);
        let root = lab.text();
        let (o, _, c) = run(&["--lang", "rust", "--root", &root, "--files", ".", "--max", "1", "n.txt"]);
        assert!(c == 1 && o.starts_with("lang-scan rust: 2 candidate(s) in 3 file(s)\n"), "{o}");
        assert!(o.contains("... 1 more") && o.contains("note: n.txt: not a rust file"), "{o}");
        let (o, _, _) = run(&["--lang", "rust", "--root", &root, "--files", "src/a.rs", "src/b.rs", "--json"]);
        let v = pyjson::loads(&o).unwrap();
        assert_eq!((v["total"].as_i64(), v["files"].as_i64()), (Some(2), Some(2)));
        assert_eq!((v["candidates"][1]["file"].as_str(), v["candidates"][1]["line"].as_i64()), (Some("src/a.rs"), Some(2)));
        assert_eq!(v["rules"][0]["code"], "RUST-ERR-01");
        assert_eq!(run(&["--lang", "rust", "--root", &root, "--files", "src/b.rs"]).2, 0);
    }

    #[test]
    fn a_rule_above_the_project_version_is_skipped() {
        let lab = Lab::new(&[("CMakeLists.txt", "project(x)\nset(CMAKE_CXX_STANDARD 14)\n"), ("a.h", "int* f() { return new int; }\n")]);
        let root = lab.text();
        let (o, _, c) = run(&["--lang", "c++", "--root", &root, "--files", "a.h"]);
        assert!(c == 0 && o.contains("note: CPP-LIFE-01 skipped: it needs 17, the project states 14"), "{o}");
        lab.write("CMakeLists.txt", "project(x)\nset(CMAKE_CXX_STANDARD 17)\n");
        assert_eq!(run(&["--lang", "c++", "--root", &root, "--files", "a.h"]).2, 1);
    }

    #[test]
    fn beta_rules_left_out_are_named() {
        let lab = Lab::new(&[("a.zig", "const a = 1;\n"), ("a.rs", "fn a() {}\n")]);
        let root = lab.text();
        let p = pack::load("zig").unwrap();
        let beta = p.rules.iter().filter(|r| r.beta() && p.scans.iter().any(|s| s.code == r.code)).count();
        let note = format!("note: {beta} beta rule(s) with a scan pattern left out: --beta adds them\n");
        let (o, _, c) = run(&["--lang", "zig", "--root", &root, "--files", "a.zig"]);
        assert!(beta > 0 && c == 0 && o.contains(&note), "{o}");
        for argv in [&["--lang", "zig", "--files", "a.zig", "--beta"][..], &["--lang", "zig", "--files", "a.rs"]] {
            let mut argv = argv.to_vec();
            argv.extend(["--root", &root]);
            let (o, _, _) = run(&argv);
            assert!(!o.contains("left out"), "{o}");
        }
    }

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
        // a pattern that folds case has no key word: `SELECT` would not hold `select`
        assert_eq!(key_word("(?i)(?P<at>select)"), None);
        assert_eq!(key_word("a(?i:b)(?P<at>select)"), None);
        assert_eq!(key_word(r"\b(?P<at>async)\b"), Some("async"));
    }

    #[test]
    fn bad_use() {
        let lab = Lab::new(&[("a.rs", "")]);
        let root = lab.text();
        for argv in [
            &["--files", "a.rs"][..],
            &["--lang", "cobol", "--files", "a.rs"],
            &["--lang", "rust"],
            &["--lang", "rust", "--files", "a.rs", "--patch", "x"],
            &["--lang", "rust", "--files", "none.rs"],
            &["--lang", "rust", "--patch", "none.patch"],
            &["--lang", "rust", "--files", "a.rs", "--lint"], // no Cargo.toml
        ] {
            let mut argv = argv.to_vec();
            argv.extend(["--root", &root]);
            let (_, e, c) = run(&argv);
            assert!(c == 2 && e.contains("Fix: "), "{argv:?}: {e}");
        }
    }

    #[test]
    fn lint_is_a_dry_run_without_apply() {
        let lab = Lab::new(&[("Cargo.toml", "[package]\nname = \"a\"\n"), ("src/lib.rs", "fn a() { x.unwrap(); }\n")]);
        let root = lab.text();
        let (o, _, c) = run(&["--lang", "rust", "--root", &root, "--files", "src/lib.rs", "--lint"]);
        assert!(c == 0 && o.starts_with("DRY RUN: 1 lint command in ") && o.contains("clippy::unwrap_used"), "{o}");
        let argv = ["--lang", "rust", "--root", &root, "--files", "src/lib.rs", "--lint", "--apply", "--cargo", "no-such-cargo"];
        let (o, _, c) = run(&argv);
        assert!(c == 1 && o.contains("note: lint not complete: no-such-cargo not found"), "{o}");
    }

    /// A rule with both checks: the packs of `shared/rules/` need not have one.
    fn wait_group_rule() -> Rule {
        Rule { code: "GO-CONC-07", check: "vet:waitgroup;staticcheck:SA2000", ..pack::load("go").unwrap().rules[0] }
    }

    #[test]
    fn staticcheck_is_a_second_command_for_go() {
        let lab = Lab::new(&[("go.mod", "module example.com/x\n\ngo 1.21\n"), ("a.go", "package x\n")]);
        let rule = wait_group_rule();
        let setup = |staticcheck| Setup { root: lab.path(), program: None, staticcheck, build_dir: None, files: vec![] };
        let (jobs, missing) = lint_jobs("go", &[&rule], &setup(Some("sc")));
        let argv = |j: &Job| j.clone().unwrap().argv.join(" ");
        assert_eq!(jobs.iter().map(argv).collect::<Vec<_>>(), ["go vet -json ./...", "sc -checks SA2000 -f json ./..."]);
        assert_eq!(missing, None);
        let (o, _, c) = crate::testing::capture(|| dry_run(jobs, None));
        assert!(c == 0 && o.starts_with("DRY RUN: 2 lint commands in ") && o.ends_with("add --apply to run them (trusted code only).\n"), "{o}");
        let vet_only = Rule { check: "vet:waitgroup", ..rule };
        assert_eq!(lint_jobs("go", &[&vet_only], &setup(Some("sc"))).0.len(), 1);
        let (jobs, missing) = lint_jobs("go", &[&rule], &setup(None));
        assert_eq!(jobs.len(), if missing.is_some() { 1 } else { 2 });
        let (o, _, _) = crate::testing::capture(|| dry_run(jobs, Some("staticcheck not run: x".to_owned())));
        assert!(o.contains("\nnote: staticcheck not run: x\nNext: "), "{o}");
    }

    #[cfg(unix)]
    #[test]
    fn vet_and_staticcheck_give_one_candidate_per_place() {
        use std::os::unix::fs::PermissionsExt;
        let lab = Lab::new(&[
            ("go.mod", "module example.com/x\n\ngo 1.21\n"),
            ("a.go", "package x\n"),
            ("go", "#!/bin/sh\nprintf '# x\\n{\\n\\t\"x\": {\\n\\t\\t\"waitgroup\": [{\"posn\": \"a.go:1:2\"}]\\n\\t}\\n}\\n'\n"),
            (
                "sc",
                "#!/bin/sh\nfor n in 1 3; do echo '{\"code\":\"SA2000\",\"location\":{\"file\":\"a.go\",\"line\":'$n'},\"message\":\"m\"}'; done\nexit 1\n",
            ),
        ]);
        let tool = |name: &str| {
            let path = lab.path().join(name);
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path.to_string_lossy().into_owned()
        };
        let (go, sc, rule) = (tool("go"), tool("sc"), wait_group_rule());
        let read = [(Target { rel: "a.go".into(), path: lab.path().join("a.go"), lines: None }, None)];
        let scan = |go: &str, sc: &str| {
            let setup = Setup { root: lab.path(), program: Some(go), staticcheck: Some(sc), build_dir: None, files: vec![] };
            let (mut hits, mut notes) = (Hits::new(), Vec::new());
            let done = run_lints(&[&rule], lint_jobs("go", &[&rule], &setup).0, lab.path(), &read, 60.0, &mut hits, &mut notes);
            let how = |h: &BTreeSet<String>| h.iter().cloned().collect::<Vec<_>>().join(", ");
            (done, hits.iter().map(|((_, l, c), h)| format!("{c}:{l} {}", how(h))).collect::<Vec<_>>(), notes)
        };
        let (done, hits, notes) = scan(&go, &sc);
        assert_eq!(hits, ["GO-CONC-07:1 staticcheck:SA2000, vet:waitgroup", "GO-CONC-07:3 staticcheck:SA2000"]);
        assert!(done && notes.is_empty());
        // a tool that is named but does not start is a broken lint; the other one still counts
        let (done, hits, notes) = scan("no-such-go", &sc);
        assert!(!done && hits.len() == 2 && notes == ["lint not complete: no-such-go not found: pass its full path"], "{notes:?}");
    }
}
