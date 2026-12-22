//! `qdev rules-pack` (RS-18 § 3 and § 5): the maintainer check of the rule packs in `shared/rules/`.
//!
//! `<lang>.rules.tsv` (one rule per row) and `<lang>.scan.tsv` (one scan pattern per row) are checked for their
//! columns; every `scan:<id>` needs a pattern and the pair `samples/<lang>/<id>.{bad,good}.<ext>`; every rule line
//! `- CODE [level] sentence` in a topic file of the language skill equals the pack (`--write` rewrites it). The
//! samples are scanned through `q code lang-scan` when a `q` is at hand. Groups come from the data, so a new group
//! (`TEST`, `PROJ`) needs no change here.
//!
//! `--compile` builds the good samples, and the Rust examples of the topic files (RU-15): a block opened with
//! ```` ```rust ```` must build, one with `rust,compile_fail` must not, `rust,ignore` is not built.

use crate::repo_lib::{self, Report};
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use qlib::proc;
use qlib::re::Re;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

const LANGS: [(&str, &str, &str); 3] = [("rust", "RUST", "rs"), ("go", "GO", "go"), ("cpp", "CPP", "cpp")];
const RULE_HEAD: [&str; 7] = ["code", "level", "since", "status", "rule", "check", "sources"];
const SCAN_HEAD: [&str; 4] = ["id", "code", "scope", "pattern"];
/// The prefixes of the `check` column, as the reader `q code rules` takes them (`staticcheck:` since CO-09).
const CHECKS: [&str; 6] = ["clippy", "rustc", "vet", "tidy", "scan", "staticcheck"];
const RULE_CHARS: usize = 160;
const TOPIC_BYTES: usize = 8192;

const SPEC: Spec = Spec::new(
    "qdev rules-pack",
    &[
        Opt::value("root").help("repository root"),
        Opt::flag("check").help("check only (the default)"),
        Opt::flag("write").help("rewrite the rule lines of the topic files from the pack"),
        Opt::value("lang").choices(&["rust", "go", "cpp"]).help("one language"),
        Opt::flag("compile").help("build the good samples with the compilers of this machine"),
        Opt::value("q").help("the q program that scans the samples (default: the one next to qdev)"),
    ],
    &[],
);

/// `shared/rules/` of the repository or of its Rust tree.
fn pack_dir(root: &Path) -> Option<PathBuf> {
    [root.join("shared").join("rules"), root.join("rust").join("shared").join("rules")]
        .into_iter()
        .find(|d| d.is_dir())
}

/// The rows below the header, each with its line number; errors for a wrong header or column count.
fn table(rep: &mut Report, path: &Path, head: &[&str]) -> Vec<(usize, Vec<String>)> {
    let name = repo_lib::base_name(path);
    let text = match repo_lib::read_text(path) {
        Ok(t) => t,
        Err(e) => {
            rep.error(format!("{name}: {}", e.msg));
            return Vec::new();
        }
    };
    if text.contains('\r') {
        rep.error(format!("{name}: CR found, the pack is LF only"));
    }
    let mut lines = text.lines().enumerate();
    if lines.next().is_none_or(|(_, l)| l.split('\t').ne(head.iter().copied())) {
        rep.error(format!("{name}: the header line must be {}", head.join(" ")));
        return Vec::new();
    }
    let mut rows = Vec::new();
    for (i, line) in lines {
        let cells: Vec<String> = line.split('\t').map(str::to_owned).collect();
        if cells.len() == head.len() {
            rows.push((i + 1, cells));
        } else {
            rep.error(format!("{name}:{}: {} column(s), {} expected", i + 1, cells.len(), head.len()));
        }
    }
    rows
}

#[derive(Debug, Clone)]
struct Rule {
    level: String,
    sentence: String,
}

/// The rows of one `<lang>.rules.tsv`.
#[derive(Debug, Default)]
struct Pack {
    /// `code -> rule`.
    rules: BTreeMap<String, Rule>,
    /// `scan id -> code`.
    scans: BTreeMap<String, String>,
}

/// Check the rules of one language.
fn rules(rep: &mut Report, path: &Path, prefix: &str) -> Result<Pack, QErr> {
    let code_re = Re::new(&format!(r"^{prefix}-[A-Z]+-\d{{2}}$"), 0)?;
    let version = Re::new(r"^\d+(\.\d+)*$", 0)?;
    let name = repo_lib::base_name(path);
    let mut pack = Pack::default();
    let mut last = String::new();
    for (line, cells) in table(rep, path, &RULE_HEAD) {
        let [code, level, since, status, sentence, check, sources] = cells.as_slice() else { continue };
        let at = format!("{name}:{line}");
        if !code_re.is_match(code) {
            rep.error(format!("{at}: code {code} is not {prefix}-GROUP-NN"));
        }
        if pack.rules.contains_key(code) {
            rep.error(format!("{at}: code {code} twice"));
        } else if *code < last {
            rep.error(format!("{at}: code {code} is out of order (sorted by code)"));
        }
        last.clone_from(code);
        if !["critical", "high", "medium"].contains(&level.as_str()) {
            rep.error(format!("{at}: level must be critical, high or medium"));
        }
        if !version.is_match(since) {
            rep.error(format!("{at}: since must be a version number"));
        }
        if !["stable", "beta"].contains(&status.as_str()) {
            rep.error(format!("{at}: status must be stable or beta"));
        }
        if sentence.trim().is_empty() || sentence.chars().count() > RULE_CHARS {
            rep.error(format!("{at}: the rule sentence must have 1 to {RULE_CHARS} characters"));
        }
        if sources.trim().is_empty() {
            rep.error(format!("{at}: sources is empty"));
        }
        if check != "read" {
            for one in check.split(';') {
                match one.split_once(':') {
                    Some((kind, what)) if CHECKS.contains(&kind) && !what.is_empty() => {
                        if kind == "scan" {
                            pack.scans.insert(what.to_owned(), code.clone());
                        }
                    }
                    _ => rep.error(format!("{at}: unknown check {one}")),
                }
            }
        }
        pack.rules.insert(code.clone(), Rule { level: level.clone(), sentence: sentence.clone() });
    }
    Ok(pack)
}

/// Check the scan patterns against the rules that name them, and the sample pair of each.
fn scan_patterns(
    rep: &mut Report,
    dir: &Path,
    lang: &str,
    ext: &str,
    scans: &BTreeMap<String, String>,
) -> Vec<(String, PathBuf, PathBuf)> {
    let path = dir.join(format!("{lang}.scan.tsv"));
    let name = repo_lib::base_name(&path);
    let rows = if path.is_file() || !scans.is_empty() { table(rep, &path, &SCAN_HEAD) } else { Vec::new() };
    let mut seen = BTreeSet::new();
    let mut samples = Vec::new();
    for (line, cells) in rows {
        let [id, code, scope, pattern] = cells.as_slice() else { continue };
        let at = format!("{name}:{line}");
        if !seen.insert(id.clone()) {
            rep.error(format!("{at}: id {id} twice"));
        }
        if scans.get(id) != Some(code) {
            rep.error(format!("{at}: no rule {code} with check scan:{id}"));
        }
        if !["code", "nontest", "raw"].contains(&scope.as_str()) {
            rep.error(format!("{at}: scope must be code, nontest or raw"));
        }
        if let Err(e) = Re::new(pattern, 0) {
            rep.error(format!("{at}: bad pattern: {}", e.msg));
        }
        let sample = |kind: &str| dir.join("samples").join(lang).join(format!("{id}.{kind}.{ext}"));
        let (bad, good) = (sample("bad"), sample("good"));
        if bad.is_file() && good.is_file() {
            samples.push((id.clone(), bad, good));
        } else {
            rep.error(format!("{at}: samples/{lang}/{id}.bad.{ext} and .good.{ext} are both needed"));
        }
    }
    for (id, code) in scans {
        if !seen.contains(id) {
            rep.error(format!("{code}: check scan:{id} has no row in {name}"));
        }
    }
    samples
}

/// The topic files: `plugins/*/skills/<lang>/references/*.md`.
fn topic_files(root: &Path, lang: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for (_, plugin) in repo_lib::plugin_dirs(root) {
        let folder = plugin.join("skills").join(lang).join("references");
        out.extend(repo_lib::list_dir(&folder).iter().filter(|n| n.ends_with(".md")).map(|n| folder.join(n)));
    }
    out
}

/// Every rule line of the topic files equals the pack. A topic file need not hold every rule of its group.
fn topics(
    rep: &mut Report,
    root: &Path,
    lang: &str,
    prefix: &str,
    pack: &BTreeMap<String, Rule>,
    write: bool,
) -> Result<usize, QErr> {
    let files = topic_files(root, lang);
    if files.is_empty() {
        return Ok(0); // the language skill is not in this tree yet
    }
    let rule_line = Re::new(&format!(r"^- ({prefix}-[A-Z]+-\d{{2}}) \[([a-z]+)\] (.*)$"), 0)?;
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    let mut group_file: BTreeMap<String, String> = BTreeMap::new();
    let mut rewritten = 0;
    for path in files {
        let file = qlib::fs::relpath(&path, root)?.replace('\\', "/");
        let text = repo_lib::read_text(&path)?;
        let mut out = String::new();
        let mut has_rules = false;
        for piece in text.split_inclusive('\n') {
            let line = piece.trim_end_matches(['\r', '\n']);
            let Some(m) = rule_line.match_start(line) else {
                out.push_str(piece);
                continue;
            };
            has_rules = true;
            let (code, level, sentence) = (m.group_str(1), m.group_str(2), m.group_str(3));
            let Some(rule) = pack.get(code) else {
                rep.error(format!("{file}: {code} is not in the pack"));
                out.push_str(piece);
                continue;
            };
            if found.insert(code.to_owned(), file.clone()).is_some() {
                rep.error(format!("{file}: {code} has a second rule line"));
            }
            let group = code.rsplit_once('-').map_or(code, |(g, _)| g);
            let home = group_file.entry(group.to_owned()).or_insert_with(|| file.clone());
            if *home != file {
                rep.error(format!("{file}: group {group} is also in {home} (one group, one topic file)"));
            }
            let want = format!("- {code} [{}] {}", rule.level, rule.sentence);
            if level == rule.level && sentence == rule.sentence {
                out.push_str(piece);
            } else if write {
                out.push_str(&want);
                out.push_str(piece.get(line.len()..).unwrap_or_default());
            } else {
                rep.error(format!("{file}: the line of {code} differs from the pack"));
                out.push_str(piece);
            }
        }
        if write && out != text {
            std::fs::write(&path, &out)?;
            rewritten += 1;
        }
        if has_rules && out.len() > TOPIC_BYTES {
            rep.error(format!("{file}: {} bytes > {TOPIC_BYTES}", out.len()));
        }
    }
    Ok(rewritten)
}

/// The `q` that scans the samples.
fn find_q(given: Option<&str>) -> Option<PathBuf> {
    if let Some(q) = given {
        return Some(qlib::fs::abspath(Path::new(q)));
    }
    let me = proc::self_exe().ok()?;
    let q = me.with_file_name(if cfg!(windows) { "q.exe" } else { "q" });
    q.is_file().then_some(q)
}

fn timed(program: &Path, args: &[String], cwd: &Path) -> Option<(i32, String)> {
    let opts = proc::Opts { cwd: Some(cwd.to_path_buf()), timeout: Some(Duration::from_secs(300)), ..Default::default() };
    let out = proc::run(program, args, &opts).ok()?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    Some((out.code.unwrap_or(-1), text))
}

/// Each bad sample is a candidate and each good one is not. `false` = this `q` cannot scan yet.
fn scan_samples(rep: &mut Report, q: &Path, lang: &str, samples: &[(String, PathBuf, PathBuf)]) -> bool {
    for (id, bad, good) in samples {
        for (file, want, what) in [(bad, 1, "the bad sample is not flagged"), (good, 0, "the good sample is flagged")] {
            let Some(folder) = file.parent() else { continue };
            let args: Vec<String> = ["code", "lang-scan", "--lang", lang, "--beta", "--root"]
                .iter()
                .map(|s| (*s).to_owned())
                .chain([folder.to_string_lossy().into_owned(), "--files".to_owned(), repo_lib::base_name(file)])
                .collect();
            match timed(q, &args, folder) {
                Some((code, out)) if (code == 0 || code == 1) && !out.contains("not built yet") => {
                    let flagged = code == 1;
                    if flagged != (want == 1) {
                        rep.error(format!("{lang} scan:{id}: {what}"));
                    }
                }
                _ => return false,
            }
        }
    }
    true
}

/// Build the good samples of one language; the note says what was built or why not.
fn compile(rep: &mut Report, lang: &str, samples: &[(String, PathBuf, PathBuf)]) -> String {
    let (program, first): (&str, &[&str]) = match lang {
        "rust" => ("rustc", &["--edition", "2024", "--crate-type", "lib", "--emit", "metadata"]),
        "go" => ("go", &["vet"]),
        _ => ("c++", &["-std=c++17", "-fsyntax-only"]),
    };
    let Some(path) = proc::which(program) else { return format!("{lang}: {program} not found, samples not built") };
    let Ok(work) = qlib::fs::temp_dir("qdev-rules-") else { return format!("{lang}: no temporary folder") };
    for (id, _, good) in samples {
        let mut args: Vec<String> = first.iter().map(|s| (*s).to_owned()).collect();
        if lang == "rust" {
            args.extend(["--out-dir".to_owned(), work.to_string_lossy().into_owned()]);
            args.extend(["--crate-name".to_owned(), id.replace('-', "_")]);
        }
        args.push(good.to_string_lossy().into_owned());
        if !matches!(timed(&path, &args, &work), Some((0, _))) {
            rep.error(format!("{lang} scan:{id}: the good sample does not build with {program}"));
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    format!("{lang}: {} good sample(s) built", samples.len())
}

/// One fenced block of a Markdown file.
#[derive(Debug, PartialEq, Eq)]
struct Block {
    line: usize,
    info: String,
    code: String,
}

/// The fenced blocks. A block ends at a fence of at least as many backticks as opened it, so a block opened with
/// four may hold lines of three.
fn blocks(text: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut open: Option<(usize, Block)> = None;
    for (i, line) in text.lines().enumerate() {
        let body = line.trim_start();
        let ticks = body.len() - body.trim_start_matches('`').len();
        match open.take() {
            Some((n, block)) if ticks >= n && body.trim_start_matches('`').trim().is_empty() => out.push(block),
            Some((n, mut block)) => {
                block.code.push_str(line);
                block.code.push('\n');
                open = Some((n, block));
            }
            None if ticks >= 3 => {
                let info = body.trim_start_matches('`').trim().to_owned();
                open = Some((ticks, Block { line: i + 1, info, code: String::new() }));
            }
            None => {}
        }
    }
    if let Some((_, block)) = open {
        out.push(block); // an unclosed fence runs to the end of the file
    }
    out
}

/// Build the Rust examples of the topic files with `rustc`; a block that must build does, and the reverse.
fn compile_examples(rep: &mut Report, root: &Path) -> Result<String, QErr> {
    let mut wanted = Vec::new();
    for path in topic_files(root, "rust") {
        let file = qlib::fs::relpath(&path, root)?.replace('\\', "/");
        for block in blocks(&repo_lib::read_text(&path)?) {
            let words: Vec<&str> = block.info.split(',').map(str::trim).collect();
            if words.first() != Some(&"rust") || words.contains(&"ignore") {
                continue;
            }
            let fails = words.contains(&"compile_fail");
            wanted.push((format!("{file}:{}", block.line), fails, block.code));
        }
    }
    if wanted.is_empty() {
        return Ok("no Rust example in the topic files".to_owned());
    }
    let Some(rustc) = proc::which("rustc") else {
        rep.error(format!("rustc not found: {} Rust example(s) were not checked", wanted.len()));
        return Ok("Rust examples not checked".to_owned());
    };
    let work = qlib::fs::temp_dir("qdev-examples-")?;
    let out_dir = work.to_string_lossy().into_owned();
    for (i, (at, fails, code)) in wanted.iter().enumerate() {
        let source = work.join(format!("example_{i}.rs"));
        std::fs::write(&source, code)?;
        let mut args: Vec<String> = ["--edition", "2024", "--crate-type", "lib", "--emit", "metadata", "--out-dir"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        args.push(out_dir.clone());
        args.push(source.to_string_lossy().into_owned());
        match timed(&rustc, &args, &work) {
            Some((0, _)) if *fails => rep.error(format!("{at}: the compile_fail example builds")),
            Some((0, _)) => {}
            Some(_) if *fails => {}
            Some(_) => rep.error(format!("{at}: the example does not build")),
            None => rep.error(format!("{at}: rustc did not run")),
        }
    }
    let _ = std::fs::remove_dir_all(&work);
    Ok(format!("{} Rust example(s) checked", wanted.len()))
}

/// `qdev rules-pack [--check|--write] [--lang L] [--compile] [--q PATH]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(args) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    if args.flag("check") && args.flag("write") {
        return Err(QErr::usage("qdev rules-pack: --check and --write exclude each other"));
    }
    let root = repo_lib::repo_root(args.value("root"));
    let mut rep = Report::new("rules-pack");
    let Some(dir) = pack_dir(&root) else {
        if args.value("lang").is_some() {
            return Err(QErr::usage("qdev rules-pack: no shared/rules/ in this tree"));
        }
        return Ok(rep.finish(false, "no rule pack in this tree"));
    };
    let q = find_q(args.value("q"));
    let (mut total, mut patterns, mut rewritten) = (0, 0, 0);
    let mut unscanned = false;
    let mut notes = Vec::new();
    for (lang, prefix, ext) in LANGS {
        if args.value("lang").is_some_and(|l| l != lang) {
            continue;
        }
        let file = dir.join(format!("{lang}.rules.tsv"));
        if !file.is_file() {
            if args.value("lang").is_some() {
                rep.error(format!("{lang}.rules.tsv missing"));
            }
            continue;
        }
        let pack = rules(&mut rep, &file, prefix)?;
        let samples = scan_patterns(&mut rep, &dir, lang, ext, &pack.scans);
        total += pack.rules.len();
        patterns += samples.len();
        rewritten += topics(&mut rep, &root, lang, prefix, &pack.rules, args.flag("write"))?;
        if !samples.is_empty() && !q.as_deref().is_some_and(|q| scan_samples(&mut rep, q, lang, &samples)) {
            unscanned = true;
        }
        if args.flag("compile") {
            notes.push(compile(&mut rep, lang, &samples));
            if lang == "rust" {
                notes.push(compile_examples(&mut rep, &root)?);
            }
        }
    }
    if unscanned {
        rep.warn("the samples were not scanned: no q with `code lang-scan` (build q, or give --q)");
    }
    let mut summary = format!("{total} rule(s), {patterns} pattern(s) with samples");
    if args.flag("write") {
        summary.push_str(&format!(", {rewritten} topic file(s) rewritten"));
    }
    for note in notes {
        summary.push_str("; ");
        summary.push_str(&note);
    }
    Ok(rep.finish(false, &summary))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_of_four_backticks_may_hold_three() {
        let text = "a\n````rust\nlet x = 1;\n```\nmore\n````\n```rust,ignore\ny\n```\n";
        let got = blocks(text);
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].line, got[0].info.as_str(), got[0].code.as_str()), (2, "rust", "let x = 1;\n```\nmore\n"));
        assert_eq!(got[1].info, "rust,ignore");
    }
}
