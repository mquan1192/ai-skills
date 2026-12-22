//! Port of plugins/q-review/skills/code/scripts/change_set.py @38b2be301cdc (RS-12).
//! Lists what changed between two states of a code base; writes nothing unless a write option is given.
//! Differs from the script on purpose: `--exclude` works in every mode (the script ignored it with `--git` and
//! `--manifest`), and `--merge-base` is new. Source in Shift_JIS, EUC-JP or ISO-2022-JP is text, not binary, and is shown as UTF-8.

mod msg;

use self::msg::Msg;
use qlib::diff;
use qlib::err::QErr;
use qlib::{enc, fs, glob, hash, out, proc, pyjson, text};
use qlib::pyjson::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

const OUTPUT_CAP: usize = 30000;
const LINE_CAP: usize = 40;
const BYTE_CAP: usize = 4096;
const SKIP_DIRS: [&str; 7] = [".git", "node_modules", "__pycache__", ".venv", "venv", ".mypy_cache", ".pytest_cache"];
const SELF: &str = "q review change-set";
const OPTIONS: [&str; 13] = [
    "--help", "--git", "--merge-base", "--root", "--dirs", "--manifest", "--snapshot", "--write", "--exclude", "--patch",
    "--full", "--json", "--ui",
];
const HELP: &str = "usage: q review change-set (--git [REV] | --dirs OLD NEW | --manifest OLD NEW | --snapshot DIR) [options]

List what changed between two states of a code base (git or folders).

  --git [REV]          compare the work tree with REV (default HEAD)
  --merge-base         with --git: compare with the last commit that REV and HEAD share
                       (a review of a branch: --git main --merge-base)
  --root DIR           repository folder for --git (default .)
  --dirs OLD NEW       compare two folders
  --manifest OLD NEW   compare two manifests
  --snapshot DIR       build a manifest of DIR (dry run without --write)
  --write FILE         with --snapshot: write the manifest to a new FILE
  --exclude GLOB       skip files matching GLOB, in every mode (repeatable; a renamed file: its new path)
  --patch FILE         write a unified diff to a new FILE (--git, --dirs)
  --full FILE          write the complete item list to a new FILE
  --json               machine-readable output
  --ui {en,vi}         message language (default en)
Exit code: 0 = the change set has at least one file; 1 = it is empty; 2 = the command or an input cannot be used.";

/// Exit 2 with the full message.
struct Fail(String);

fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut s = String::new();
    let mut rest = template;
    while let Some(c) = rest.chars().next() {
        if let Some(tail) = rest.strip_prefix("{{").or_else(|| rest.strip_prefix("}}")) {
            s.push(c);
            rest = tail;
            continue;
        }
        if c == '{' {
            let found = rest
                .find('}')
                .and_then(|end| Some((end, rest.get(1..end)?)))
                .and_then(|(end, name)| Some((end, values.iter().find(|(k, _)| *k == name)?.1)));
            if let Some((end, value)) = found {
                s.push_str(value);
                rest = rest.get(end + 1..).unwrap_or_default();
                continue;
            }
        }
        s.push(c);
        rest = rest.get(c.len_utf8()..).unwrap_or_default();
    }
    s
}

#[derive(Default)]
struct Cli {
    git: Option<String>,
    merge_base: bool,
    root: Option<String>,
    dirs: Option<(String, String)>,
    manifest: Option<(String, String)>,
    snapshot: Option<String>,
    write: Option<String>,
    exclude: Vec<String>,
    patch: Option<String>,
    full: Option<String>,
    json: bool,
    vi: bool,
    help: bool,
}

fn is_value(word: &str) -> bool {
    !word.starts_with('-') || word == "-" || word.get(1..).is_some_and(|n| n.parse::<f64>().is_ok())
}

/// The `argparse` rules this command needs that `qlib::args` has not: `nargs="?"` and `nargs=2` options.
fn parse_cli(argv: &[String]) -> Result<Cli, String> {
    let mut cli = Cli::default();
    let mut unknown: Vec<&str> = Vec::new();
    let mut i = 0;
    while let Some(word) = argv.get(i) {
        i += 1;
        if word == "--" {
            unknown.extend(argv.iter().skip(i).map(String::as_str));
            break;
        }
        if word == "-h" {
            cli.help = true;
            break;
        }
        if !word.starts_with("--") {
            unknown.push(word);
            continue;
        }
        let (head, inline) = match word.split_once('=') {
            Some((h, v)) => (h, Some(v.to_owned())),
            None => (word.as_str(), None),
        };
        let matches: Vec<&str> = OPTIONS.iter().copied().filter(|o| o.starts_with(head)).collect();
        let name = match matches.as_slice() {
            _ if OPTIONS.contains(&head) => head,
            [one] => one,
            [] => {
                unknown.push(word);
                continue;
            }
            many => return Err(format!("ambiguous option: {head} could match {}", many.join(", "))),
        };
        let mut next = |inline: Option<String>| -> Option<String> {
            inline.or_else(|| {
                let v = argv.get(i).filter(|w| is_value(w))?;
                i += 1;
                Some(v.clone())
            })
        };
        let one = |v: Option<String>| v.ok_or_else(|| format!("argument {name}: expected one argument"));
        match name {
            "--help" => {
                cli.help = true;
                break;
            }
            "--json" | "--merge-base" => {
                if inline.is_some() {
                    return Err(format!("argument {name}: ignored explicit argument"));
                }
                *(if name == "--json" { &mut cli.json } else { &mut cli.merge_base }) = true;
            }
            "--git" => cli.git = Some(next(inline).unwrap_or_else(|| "HEAD".into())),
            "--dirs" | "--manifest" => {
                let pair = match (inline, next(None), next(None)) {
                    (None, Some(a), Some(b)) => (a, b),
                    _ => return Err(format!("argument {name}: expected 2 arguments")),
                };
                if name == "--dirs" {
                    cli.dirs = Some(pair);
                } else {
                    cli.manifest = Some(pair);
                }
            }
            "--root" => cli.root = Some(one(next(inline))?),
            "--snapshot" => cli.snapshot = Some(one(next(inline))?),
            "--write" => cli.write = Some(one(next(inline))?),
            "--exclude" => cli.exclude.push(one(next(inline))?),
            "--patch" => cli.patch = Some(one(next(inline))?),
            "--full" => cli.full = Some(one(next(inline))?),
            _ => match one(next(inline))?.as_str() {
                "en" => cli.vi = false,
                "vi" => cli.vi = true,
                other => return Err(format!("argument --ui: invalid choice: '{other}' (choose from 'en', 'vi')")),
            },
        }
    }
    if !cli.help && !unknown.is_empty() {
        return Err(format!("unrecognized arguments: {}", unknown.join(" ")));
    }
    Ok(cli)
}

fn os_error(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => "No such file or directory".into(),
        std::io::ErrorKind::PermissionDenied => "Permission denied".into(),
        _ => e.to_string(),
    }
}

/// Text whatever its encoding; `None` = binary or unknown. UTF-8 stays as it is, with its BOM.
fn decoded(data: Vec<u8>) -> Option<String> {
    String::from_utf8(data).or_else(|e| enc::decode_any(e.as_bytes()).map(|(s, _)| s).ok_or(())).ok()
}

/// Lines (ends kept) of a text file; `None` when it is binary.
fn text_of(path: &Path) -> Result<Option<String>, Fail> {
    let data = std::fs::read(path).map_err(|e| Fail(format!("change_set: cannot read {}: {}", path.display(), os_error(&e))))?;
    let head = data.get(..data.len().min(8192)).unwrap_or_default();
    Ok(if head.contains(&0) { None } else { decoded(data) })
}

fn lines(s: &str) -> Vec<&str> {
    text::splitlines(s, true)
}

fn sha(path: &Path) -> Result<String, Fail> {
    hash::sha256_file(path).map_err(|e| Fail(format!("change_set: {}", e.msg)))
}

/// The `--exclude` patterns; they see the relative path with "/".
struct Excludes(Vec<glob::Pattern>);

impl Excludes {
    fn new(globs: &[String]) -> Excludes {
        Excludes(globs.iter().map(|g| glob::Pattern::new(g, true)).collect())
    }

    fn hit(&self, rel: &str) -> bool {
        self.0.iter().any(|p| p.matches(rel))
    }
}

/// `{relative path with "/": full path}` without the skipped folders.
fn scan_tree(root: &str, excludes: &Excludes) -> BTreeMap<String, PathBuf> {
    let mut found = BTreeMap::new();
    let top = Path::new(root);
    fs::walk(top, &mut |entry| {
        entry.dirs.retain(|d| !SKIP_DIRS.contains(&d.as_str()));
        for name in entry.files {
            let full = entry.dir.join(name);
            let rel = full.strip_prefix(top).map(fs::as_posix).unwrap_or_else(|_| name.clone());
            if !excludes.hit(&rel) && full.is_file() {
                found.insert(rel, full);
            }
        }
    });
    found
}

struct Item {
    status: &'static str,
    path: String,
    old_path: Option<String>,
    added: Option<i64>,
    removed: Option<i64>,
    binary: bool,
}

impl Item {
    fn new(status: &'static str, path: &str, added: Option<i64>, removed: Option<i64>, binary: bool) -> Item {
        Item { status, path: path.to_owned(), old_path: None, added, removed, binary }
    }

    fn binary(status: &'static str, path: &str) -> Item {
        Item::new(status, path, None, None, true)
    }

    fn line(&self) -> String {
        let counts = match (self.binary, self.added, self.removed) {
            (true, _, _) => "(binary)".to_owned(),
            (_, Some(a), Some(r)) => format!("(+{a} -{r})"),
            (_, Some(a), None) => format!("(+{a})"),
            (_, None, Some(r)) => format!("(-{r})"),
            _ => String::new(),
        };
        let name = match &self.old_path {
            Some(old) if self.status == "R" => format!("{old} -> {}", self.path),
            _ => self.path.clone(),
        };
        if counts.is_empty() {
            format!("{} {name}", self.status)
        } else {
            format!("{} {name} {counts}", self.status)
        }
    }

    fn json(&self) -> Value {
        qlib::obj! {
            "status" => self.status,
            "path" => self.path.clone(),
            "old_path" => self.old_path.clone(),
            "added" => self.added,
            "removed" => self.removed,
            "binary" => self.binary,
        }
    }
}

fn count(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

type Tree = BTreeMap<String, PathBuf>;

/// `(added, removed)` line counts, as `difflib` pairs the lines.
fn line_counts(a: &[&str], b: &[&str]) -> (usize, usize) {
    diff::Matcher::new(a, b)
        .opcodes()
        .iter()
        .filter(|op| op.tag != diff::Tag::Equal)
        .fold((0, 0), |(plus, minus), op| (plus + op.b1 - op.b0, minus + op.a1 - op.a0))
}

fn diff_dirs(old: &str, new: &str, excludes: &Excludes, t: &Msg) -> Result<(Vec<Item>, Tree, Tree), Fail> {
    for d in [old, new] {
        if !Path::new(d).is_dir() {
            return Err(Fail(fill(t.err_dir, &[("path", d)])));
        }
    }
    let (a, b) = (scan_tree(old, excludes), scan_tree(new, excludes));
    let mut items = Vec::new();
    for p in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
        items.push(match (a.get(p), b.get(p)) {
            (Some(x), Some(y)) => {
                if sha(x)? == sha(y)? {
                    continue;
                }
                match (text_of(x)?, text_of(y)?) {
                    (Some(sa), Some(sb)) => {
                        let (plus, minus) = line_counts(&lines(&sa), &lines(&sb));
                        Item::new("M", p, Some(count(plus)), Some(count(minus)), false)
                    }
                    _ => Item::binary("M", p),
                }
            }
            (None, Some(y)) => match text_of(y)? {
                Some(s) => Item::new("A", p, Some(count(lines(&s).len())), None, false),
                None => Item::binary("A", p),
            },
            (Some(x), None) => match text_of(x)? {
                Some(s) => Item::new("D", p, None, Some(count(lines(&s).len())), false),
                None => Item::binary("D", p),
            },
            (None, None) => continue,
        });
    }
    Ok((items, a, b))
}

fn norm_path(p: &str) -> String {
    let p = text::strip(p).replace('\\', "/");
    let mut s = p.as_str();
    while let Some(rest) = s.strip_prefix("./") {
        s = rest;
    }
    s.to_owned()
}

/// `{path: sha256 lower case}`; a path with hash "-" is left out.
fn load_manifest(path: &str, t: &Msg) -> Result<BTreeMap<String, String>, Fail> {
    let bad = |why: &str| Fail(fill(t.err_manifest, &[("path", path), ("why", why)]));
    let data = std::fs::read(path).map_err(|e| bad(&os_error(&e)))?;
    let raw = String::from_utf8(data).map_err(|_| bad("not UTF-8 text"))?;
    let raw = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let mut pairs: Vec<(String, String)> = Vec::new();
    if text::lstrip(raw).starts_with('{') {
        let data = pyjson::loads(raw).map_err(|e| bad(&format!("invalid JSON ({})", e.msg)))?;
        let files = data.get("files").and_then(Value::as_object).or_else(|| data.as_object());
        for (key, val) in files.into_iter().flatten() {
            let h = if val.is_object() { val.get("sha256").and_then(Value::as_str) } else { val.as_str() };
            let h = h.ok_or_else(|| bad(&format!("no sha256 for {key}")))?;
            pairs.push((key.clone(), h.to_owned()));
        }
    } else {
        for (no, line) in text::splitlines(raw, false).into_iter().enumerate() {
            if text::strip(line).is_empty() || text::lstrip(line).starts_with('#') {
                continue;
            }
            match line.split_once("  ") {
                Some((h, name)) if !text::strip(name).is_empty() => pairs.push((name.to_owned(), text::strip(h).to_owned())),
                _ => return Err(bad(&format!("line {} is not \"<sha256>  <path>\"", no + 1))),
            }
        }
    }
    let mut result = BTreeMap::new();
    for (name, h) in pairs {
        if h == "-" {
            continue;
        }
        // `$` of the Python pattern also allows one trailing line feed
        let hex = h.strip_suffix('\n').unwrap_or(&h);
        if hex.len() != 64 || !hex.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err(bad(&format!("{name}: not a SHA-256 hash")));
        }
        result.insert(norm_path(&name), h.to_lowercase());
    }
    Ok(result)
}

fn diff_manifests(old: &str, new: &str, excludes: &Excludes, t: &Msg) -> Result<Vec<Item>, Fail> {
    let (a, b) = (load_manifest(old, t)?, load_manifest(new, t)?);
    let mut items = Vec::new();
    for p in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
        if excludes.hit(p) {
            continue;
        }
        let status = match (a.get(p), b.get(p)) {
            (Some(x), Some(y)) if x != y => "M",
            (None, Some(_)) => "A",
            (Some(_), None) => "D",
            _ => continue,
        };
        items.push(Item::new(status, p, None, None, false));
    }
    Ok(items)
}

fn run_git(args: &[&str], seconds: u64) -> Option<proc::Output> {
    let git = proc::which("git")?;
    let opts = proc::Opts { timeout: Some(Duration::from_secs(seconds)), ..proc::Opts::default() };
    proc::run(&git, args, &opts).ok().filter(|o| !o.timed_out)
}

fn git_run(root: &str, args: &[&str], t: &Msg) -> Result<String, Fail> {
    git_bytes(root, args, t).map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn git_bytes(root: &str, args: &[&str], t: &Msg) -> Result<Vec<u8>, Fail> {
    let mut cmd = vec!["-c", "core.quotepath=off", "-C", root];
    cmd.extend_from_slice(args);
    let Some(o) = run_git(&cmd, 300) else {
        return Err(Fail(fill(t.err_git_missing, &[("path", root)])));
    };
    if o.code != Some(0) {
        let err = String::from_utf8_lossy(&o.stderr);
        let why = match text::splitlines(text::strip(&err), false).first() {
            Some(first) => (*first).to_owned(),
            None => format!("exit {}", o.code.unwrap_or(-1)),
        };
        return Err(Fail(fill(t.err_git_run, &[("why", &why)])));
    }
    Ok(o.stdout)
}

/// A patch as text: each file section holds its source in the encoding of that file, the headers are UTF-8.
fn patch_text(raw: &[u8]) -> String {
    let lossy = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let any = |b: &[u8]| decoded(b.to_vec()).unwrap_or_else(|| lossy(b));
    let section = |lines: &[&[u8]]| -> String {
        let all = lines.concat();
        if let Ok(s) = std::str::from_utf8(&all) {
            return s.to_owned();
        }
        // git cuts the text after "@@" at a byte, maybe in the middle of a character: it does not help to find the encoding
        let hunk = |l: &&[u8]| l.starts_with(b"@@ ");
        let at = lines.iter().position(hunk).unwrap_or(lines.len());
        let (head, body) = lines.split_at(at);
        let source: Vec<&[u8]> = body.iter().copied().filter(|l| !hunk(l)).collect();
        let whole = decoded(source.concat());
        // no single encoding: the change converts the file, so each line is read on its own
        let own: Vec<String> = match &whole {
            Some(s) if s.split_inclusive('\n').count() == source.len() => s.split_inclusive('\n').map(str::to_owned).collect(),
            _ => source.iter().map(|l| any(l)).collect(),
        };
        let mut own = own.into_iter();
        let mut out = lossy(&head.concat());
        for l in body {
            out += &if hunk(l) { any(l) } else { own.next().unwrap_or_default() };
        }
        out
    };
    let mut out = String::new();
    let mut lines: Vec<&[u8]> = Vec::new();
    for l in raw.split_inclusive(|b| *b == b'\n') {
        if l.starts_with(b"diff --git ") {
            out += &section(&lines);
            lines.clear();
        }
        lines.push(l);
    }
    out + &section(&lines)
}

/// What `--git` found: the commit compared with, the files, and the tracked files left out by `--exclude`.
struct GitSet {
    base: String,
    items: Vec<Item>,
    excluded: Vec<Item>,
}

/// The commit that `rev` and `HEAD` share; there is no way back to the tip of `rev` when there is none.
fn merge_base(root: &str, rev: &str, t: &Msg) -> Result<String, Fail> {
    let o = run_git(&["-C", root, "merge-base", rev, "HEAD"], 60);
    let Some(o) = o else { return Err(Fail(fill(t.err_git_missing, &[("path", root)]))) };
    let base = String::from_utf8_lossy(&o.stdout).trim().to_owned();
    if o.code == Some(0) && !base.is_empty() {
        return Ok(base);
    }
    let err = String::from_utf8_lossy(&o.stderr);
    let why = text::splitlines(text::strip(&err), false).first().map_or(t.no_common, |l| *l).to_owned();
    Err(Fail(fill(t.err_merge_base, &[("rev", rev), ("why", &why)])))
}

fn diff_git(root: &str, rev: &str, shared: bool, excludes: &Excludes, t: &Msg) -> Result<GitSet, Fail> {
    if rev.starts_with('-') {
        return Err(Fail(fill(t.err_rev, &[("rev", rev)])));
    }
    let inside = run_git(&["-C", root, "rev-parse", "--is-inside-work-tree"], 60);
    if !inside.is_some_and(|o| o.code == Some(0) && o.stdout.trim_ascii() == b"true") {
        return Err(Fail(fill(t.err_git_missing, &[("path", root)])));
    }
    let base = if shared { merge_base(root, rev, t)? } else { rev.to_owned() };
    let diff =
        |kind: &str| git_run(root, &["diff", "--no-ext-diff", "--no-textconv", kind, "-M", "-z", "--relative", &base, "--"], t);
    let status = diff("--name-status")?;
    let nums = diff("--numstat")?;
    let untracked = git_run(root, &["ls-files", "--others", "--exclude-standard", "-z"], t)?;

    let status: Vec<&str> = status.split('\0').collect();
    let nums: Vec<&str> = nums.split('\0').collect();
    let mut counts: HashMap<&str, Option<(i64, i64)>> = HashMap::new();
    let mut i = 0;
    while let Some(entry) = nums.get(i) {
        let mut parts = entry.splitn(3, '\t');
        let (Some(plus), Some(minus), Some(name)) = (parts.next(), parts.next(), parts.next()) else {
            i += 1;
            continue;
        };
        let (path, step) = if name.is_empty() { (nums.get(i + 2).copied().unwrap_or(""), 3) } else { (name, 1) };
        let pair = (plus != "-").then(|| (plus.parse().unwrap_or(0), minus.parse().unwrap_or(0)));
        counts.insert(path, pair);
        i += step;
    }
    let mut items = Vec::new();
    let mut i = 0;
    while let Some(code) = status.get(i).and_then(|s| s.chars().next()) {
        let renamed = code == 'R' || code == 'C';
        let old = renamed.then(|| status.get(i + 1).copied().unwrap_or(""));
        let new = status.get(i + if renamed { 2 } else { 1 }).copied().unwrap_or("");
        i += if renamed { 3 } else { 2 };
        let c = counts.get(new).copied().flatten();
        let (plus, minus, binary) = (c.map(|c| c.0), c.map(|c| c.1), c.is_none());
        items.push(match code {
            'A' | 'C' => Item::new("A", new, plus, None, binary),
            'D' => Item::new("D", new, None, minus, binary),
            'R' => Item { old_path: old.map(str::to_owned), ..Item::new("R", new, plus, minus, binary) },
            _ => Item::new("M", new, plus, minus, binary),
        });
    }
    let (excluded, mut items): (Vec<Item>, Vec<Item>) = items.into_iter().partition(|it| excludes.hit(&it.path));
    let tracked: BTreeSet<String> = items.iter().map(|it| it.path.clone()).collect();
    for p in untracked.split('\0') {
        let full = Path::new(root).join(p);
        if !p.is_empty() && !tracked.contains(p) && !excludes.hit(p) && full.is_file() {
            items.push(match text_of(&full)? {
                Some(s) => Item::new("A", p, Some(count(lines(&s).len())), None, false),
                None => Item::binary("A", p),
            });
        }
    }
    Ok(GitSet { base, items, excluded })
}

fn unified(old: &[&str], new: &[&str], path: &str, added: bool, removed: bool) -> String {
    let head_a = if added { "/dev/null".to_owned() } else { format!("a/{path}") };
    let head_b = if removed { "/dev/null".to_owned() } else { format!("b/{path}") };
    let mut s = String::new();
    for chunk in diff::unified_lines(old, new, &head_a, &head_b, 3, "\n") {
        s.push_str(&chunk);
        if !chunk.ends_with('\n') {
            s.push_str("\n\\ No newline at end of file\n");
        }
    }
    s
}

fn patch_dirs(items: &[Item], a: &Tree, b: &Tree) -> Result<String, Fail> {
    let mut s = String::new();
    for it in items {
        let p = &it.path;
        if it.binary {
            s.push_str(&format!("Binary file {p} changed\n"));
            continue;
        }
        let read = |tree: &Tree| -> Result<String, Fail> {
            Ok(match tree.get(p) {
                Some(full) => text_of(full)?.unwrap_or_default(),
                None => String::new(),
            })
        };
        let (sa, sb) = (read(a)?, read(b)?);
        s.push_str(&format!("diff --change_set a/{p} b/{p}\n"));
        s.push_str(&unified(&lines(&sa), &lines(&sb), p, !a.contains_key(p), !b.contains_key(p)));
    }
    Ok(s)
}

/// `Binary files a/x and b/x differ` -> `Binary file x changed`.
fn binary_line(line: &str) -> Option<String> {
    let body = line.trim_end_matches(['\r', '\n']).strip_prefix("Binary files ")?.strip_suffix(" differ")?;
    let (a, b) = body.rsplit_once(" and ")?;
    if a.is_empty() || b.is_empty() {
        return None;
    }
    let name = if b == "/dev/null" { a } else { b };
    let name = name.strip_prefix("a/").or_else(|| name.strip_prefix("b/")).unwrap_or(name);
    Some(format!("Binary file {name} changed\n"))
}

/// A path as git writes it in a patch header (`core.quotepath=off`): in quotes when it has a special character.
fn header_path(prefix: &str, path: &str) -> String {
    let mut s = String::new();
    for c in path.chars() {
        match c {
            '"' | '\\' => s.extend(['\\', c]),
            '\t' => s.push_str("\\t"),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\u{7}' => s.push_str("\\a"),
            '\u{8}' => s.push_str("\\b"),
            '\u{b}' => s.push_str("\\v"),
            '\u{c}' => s.push_str("\\f"),
            c if c.is_ascii_control() => s.push_str(&format!("\\{:03o}", u32::from(c))),
            c => s.push(c),
        }
    }
    if s == path { format!("{prefix}{path}") } else { format!("\"{prefix}{s}\"") }
}

/// `raw` without the file sections of `excluded`.
fn drop_sections(raw: &str, excluded: &[Item]) -> String {
    let heads: BTreeSet<String> = excluded
        .iter()
        .flat_map(|it| {
            let old = it.old_path.as_deref().unwrap_or(&it.path);
            [
                format!("diff --git {} {}", header_path("a/", old), header_path("b/", &it.path)),
                format!("* Unmerged path {}", it.path),
            ]
        })
        .collect();
    let mut keep = true;
    // only a header starts at column 0 with these words: a content line starts with " ", "+", "-" or "\"
    raw.split_inclusive('\n')
        .filter(|l| {
            if l.starts_with("diff --git ") || l.starts_with("* Unmerged path ") {
                keep = !heads.contains(l.trim_end_matches('\n'));
            }
            keep
        })
        .collect()
}

fn patch_git(root: &str, base: &str, items: &[Item], excluded: &[Item], t: &Msg) -> Result<String, Fail> {
    let mut args = vec!["diff", "--no-ext-diff", "--no-textconv", "-M", "--no-color", "--relative"];
    if !excluded.is_empty() {
        // the user's git settings must not change the headers that `drop_sections` looks for
        args.extend(["--src-prefix=a/", "--dst-prefix=b/", "--submodule=short"]);
    }
    args.extend([base, "--"]);
    let raw = drop_sections(&patch_text(&git_bytes(root, &args, t)?), excluded);
    let mut s: String = lines(&raw).into_iter().map(|l| binary_line(l).unwrap_or_else(|| l.to_owned())).collect();
    for it in items {
        let p = &it.path;
        if it.status != "A" || raw.contains(&format!("b/{p}\n")) {
            continue;
        }
        if it.binary {
            s.push_str(&format!("Binary file {p} changed\n"));
            continue;
        }
        if let Some(body) = text_of(&Path::new(root).join(p))? {
            s.push_str(&format!("diff --change_set a/{p} b/{p}\n"));
            s.push_str(&unified(&[], &lines(&body), p, true, false));
        }
    }
    Ok(s)
}

fn quote(arg: &str) -> String {
    if arg.chars().any(|c| text::is_space(c) || c == '"' || c == '\'') {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_owned()
    }
}

/// `python <script> <argv>` of the original = the `q` command line.
fn command(argv: &[String]) -> String {
    format!("{SELF} {}", argv.iter().map(|a| quote(a)).collect::<Vec<_>>().join(" "))
}

fn summarize(items: &[Item], src: &str, counted: bool, t: &Msg) -> String {
    let n = |s: &str| items.iter().filter(|i| i.status == s).count().to_string();
    let r = n("R");
    let renamed = if r == "0" { String::new() } else { fill(t.renamed, &[("r", &r)]) };
    let plus: i64 = items.iter().filter_map(|i| i.added).sum();
    let minus: i64 = items.iter().filter_map(|i| i.removed).sum();
    fill(
        if counted { t.summary } else { t.summary_nocount },
        &[
            ("n", &items.len().to_string()),
            ("a", &n("A")),
            ("m", &n("M")),
            ("d", &n("D")),
            ("r", &renamed),
            ("src", src),
            ("plus", &plus.to_string()),
            ("minus", &minus.to_string()),
        ],
    )
}

fn render_text(summary: &str, items: &[Item], t: &Msg, cmd: &str, tail: &[String]) -> Vec<String> {
    let all: Vec<String> = items.iter().map(Item::line).collect();
    let size = |l: &[String]| l.iter().map(|s| s.len() + 1).sum::<usize>();
    let head = summary.len() + 1;
    let mut out = vec![summary.to_owned()];
    if 1 + all.len() + tail.len() <= LINE_CAP && head + size(&all) + size(tail) <= BYTE_CAP {
        out.extend(all);
        out.extend_from_slice(tail);
        return out;
    }
    let rest = |n: usize| fill(t.rest, &[("n", &n.to_string()), ("cmd", cmd)]);
    let reserve_lines = 1 + tail.len();
    let reserve_size = rest(all.len()).len() + 1 + size(tail);
    let mut shown = 0;
    let mut used = head;
    for line in &all {
        if 1 + shown + 1 + reserve_lines > LINE_CAP || used + line.len() + 1 + reserve_size > BYTE_CAP {
            break;
        }
        used += line.len() + 1;
        shown += 1;
    }
    out.extend(all.iter().take(shown).cloned());
    out.push(rest(all.len() - shown));
    out.extend_from_slice(tail);
    out
}

fn render_json(summary: &str, mode: &str, items: &[Item], extra: &[(&str, &str)]) -> String {
    let mut files: Vec<Value> = items.iter().map(Item::json).collect();
    let mut truncated = false;
    loop {
        let mut data = qlib::obj! {
            "summary" => summary,
            "mode" => mode,
            "total_files" => items.len(),
            "truncated" => truncated,
            "files" => files.clone(),
        };
        if let Some(map) = data.as_object_mut() {
            for (k, v) in extra {
                map.insert((*k).to_owned(), Value::from(*v));
            }
        }
        let s = pyjson::dumps(&data, pyjson::Opts::utf8().compact());
        let limit = OUTPUT_CAP - 2;
        let len = text::len(&s);
        if len <= limit || files.is_empty() {
            return s;
        }
        truncated = true;
        let drop = ((len - limit) / (len / files.len()).max(1)).max(1);
        files.truncate(files.len().saturating_sub(drop));
    }
}

fn refuse_existing(opt: &str, path: &str, t: &Msg) -> Result<(), Fail> {
    if Path::new(path).exists() {
        return Err(Fail(fill(t.err_exists, &[("opt", opt), ("path", path)])));
    }
    Ok(())
}

fn write_new(opt: &str, path: &str, body: &str, t: &Msg) -> Result<(), Fail> {
    let written = std::fs::OpenOptions::new().write(true).create_new(true).open(path).and_then(|mut f| f.write_all(body.as_bytes()));
    written.map_err(|e| {
        Fail(if e.kind() == std::io::ErrorKind::AlreadyExists {
            fill(t.err_exists, &[("opt", opt), ("path", path)])
        } else {
            fill(t.err_write, &[("path", path), ("why", &os_error(&e))])
        })
    })
}

fn run(cli: &Cli, argv: &[String], t: &Msg) -> Result<i32, Fail> {
    let chosen: Vec<&str> = [
        ("git", cli.git.is_some()),
        ("dirs", cli.dirs.is_some()),
        ("manifest", cli.manifest.is_some()),
        ("snapshot", cli.snapshot.is_some()),
    ]
    .iter()
    .filter(|m| m.1)
    .map(|m| m.0)
    .collect();
    let [mode] = chosen.as_slice() else { return Err(Fail(t.err_mode.to_owned())) };
    let mode = *mode;
    let wrong = |opt: &str, mode: &str, fix: &str| Fail(fill(t.err_opt, &[("opt", opt), ("mode", mode), ("fix", fix)]));
    let flag = format!("--{mode}");
    // an empty value is "not given" for the options Python tests with `if args.x`
    let patch = cli.patch.as_deref().filter(|s| !s.is_empty());
    let full = cli.full.as_deref().filter(|s| !s.is_empty());
    let write = cli.write.as_deref().filter(|s| !s.is_empty());
    if patch.is_some() && mode != "git" && mode != "dirs" {
        return Err(wrong("--patch", &flag, "use --patch only with --git or --dirs"));
    }
    if write.is_some() && mode != "snapshot" {
        return Err(wrong("--write", &flag, "use --write only with --snapshot"));
    }
    if full.is_some() && mode == "snapshot" {
        return Err(wrong("--full", "--snapshot", "use --write FILE to keep the manifest"));
    }
    if cli.merge_base && mode != "git" {
        return Err(wrong("--merge-base", &flag, "use --merge-base only with --git"));
    }
    for (opt, path) in [("--full", full), ("--patch", patch), ("--write", write)] {
        if let Some(path) = path {
            refuse_existing(opt, path, t)?;
        }
    }

    let excludes = Excludes::new(&cli.exclude);
    if let Some(dir) = &cli.snapshot {
        if !Path::new(dir).is_dir() {
            return Err(Fail(fill(t.err_dir, &[("path", dir)])));
        }
        let mut rows = Vec::new();
        for (rel, full) in scan_tree(dir, &excludes) {
            rows.push(format!("{}  {rel}", sha(&full)?));
        }
        let n = rows.len().to_string();
        match &cli.write {
            None => {
                let cmd = format!("{} --write manifest.txt", command(argv));
                out::line(&fill(t.snapshot_dry, &[("n", &n), ("dir", dir), ("cmd", &cmd)]));
            }
            Some(path) => {
                let body: String = rows.iter().map(|r| format!("{r}\n")).collect();
                write_new("--write", path, &body, t)?;
                out::line(&fill(t.snapshot_done, &[("n", &n), ("dir", dir), ("path", path)]));
            }
        }
        return Ok(0);
    }

    let root = cli.root.as_deref().unwrap_or(".");
    let mut trees = None;
    let mut git = None;
    let mut counted = true;
    let (mut items, src) = if let Some(rev) = &cli.git {
        let GitSet { base, items, excluded } = diff_git(root, rev, cli.merge_base, &excludes, t)?;
        let src = if cli.merge_base {
            fill(t.src_merge_base, &[("rev", rev), ("base", base.get(..12).unwrap_or(&base))])
        } else {
            fill(t.src_git, &[("rev", rev)])
        };
        git = Some((base, excluded));
        (items, src)
    } else if let Some((old, new)) = &cli.dirs {
        let (items, a, b) = diff_dirs(old, new, &excludes, t)?;
        trees = Some((a, b));
        (items, fill(t.src_dirs, &[("old", old), ("new", new)]))
    } else if let Some((old, new)) = &cli.manifest {
        counted = false;
        (diff_manifests(old, new, &excludes, t)?, fill(t.src_manifest, &[("old", old), ("new", new)]))
    } else {
        return Err(Fail(t.err_mode.to_owned()));
    };
    if items.is_empty() {
        out::err_line(t.empty);
        return Ok(1);
    }
    items.sort_by(|x, y| x.path.cmp(&y.path));
    let summary = summarize(&items, &src, counted, t);

    let mut extra = Vec::new();
    let mut notes = Vec::new();
    if let Some(path) = patch {
        let body = match (&trees, &git) {
            (Some((a, b)), _) => patch_dirs(&items, a, b)?,
            (None, Some((base, excluded))) => patch_git(root, base, &items, excluded, t)?,
            (None, None) => String::new(),
        };
        write_new("--patch", path, &body, t)?;
        extra.push(("patch_file", path));
        notes.push(fill(t.patch_written, &[("path", path)]));
    }
    let cmd = if let Some(path) = full {
        let body: String = std::iter::once(summary.clone()).chain(items.iter().map(Item::line)).map(|l| l + "\n").collect();
        write_new("--full", path, &body, t)?;
        extra.push(("full_file", path));
        notes.push(fill(t.full_written, &[("path", path)]));
        path.to_owned()
    } else {
        format!("{} --full change_set_full.txt", command(argv))
    };
    let body = if cli.json {
        for n in &notes {
            out::err_line(n);
        }
        render_json(&summary, mode, &items, &extra)
    } else {
        render_text(&summary, &items, t, &cmd, &notes).join("\n")
    };
    out::line(text::slice(&body, 0, Some(OUTPUT_CAP as isize)));
    Ok(0)
}

/// `q review change-set …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let cli = match parse_cli(argv) {
        Ok(cli) => cli,
        Err(why) => {
            out::err_line(&format!("change_set: {why} (rule: command line). Fix: run with --help to see the options"));
            return Ok(2);
        }
    };
    if cli.help {
        out::line(HELP);
        return Ok(0);
    }
    let t = if cli.vi { &msg::VI } else { &msg::EN };
    Ok(run(&cli, argv, t).unwrap_or_else(|Fail(message)| {
        out::err_line(&message);
        2
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options() {
        let argv = |s: &str| s.split(' ').map(str::to_owned).collect::<Vec<_>>();
        let cli = parse_cli(&argv("--git --root r --excl *.log --excl=a")).ok();
        assert!(cli.is_some_and(|c| c.git.as_deref() == Some("HEAD") && c.exclude == ["*.log", "a"]));
        assert!(parse_cli(&argv("--dirs a")).is_err());
        assert!(parse_cli(&argv("--dirs a b c")).is_err());
    }

    #[test]
    fn manifests_dirs_and_binary_line() {
        assert_eq!(binary_line("Binary files a/x.png and b/x.png differ\n").as_deref(), Some("Binary file x.png changed\n"));
        assert_eq!(norm_path(" .\\./a\\b "), "a/b");
        assert_eq!(fill("{{x}} {n} {y}", &[("n", "1")]), "{x} 1 {y}");
    }

    /// A folder that goes away with the test.
    struct Lab(PathBuf);

    impl Drop for Lab {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Lab {
        fn new() -> Lab {
            Lab(fs::temp_dir("qreview-set-").unwrap())
        }

        fn path(&self, rel: &str) -> String {
            self.0.join(rel).to_string_lossy().into_owned()
        }

        fn write(&self, rel: &str, s: &str) {
            let path = self.0.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, s).unwrap();
        }

        /// git in the folder `r`, without the settings of the machine.
        fn git(&self, args: &[&str]) {
            let root = self.path("r");
            let fixed = [
                "-C", &root, "-c", "user.name=t", "-c", "user.email=t", "-c", "commit.gpgsign=false", "-c",
                "core.hooksPath=no-hooks", "-c", "core.autocrlf=false", "-c", "init.defaultBranch=main",
            ];
            let o = run_git(&[&fixed[..], args].concat(), 60).unwrap();
            assert_eq!(o.code, Some(0), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        }

        fn commit(&self) {
            self.git(&["add", "-A"]);
            self.git(&["commit", "-q", "-m", "x"]);
        }

        /// Run with `--full` (and `--patch`); `(exit code or message, full list, patch)`, line ends as `\n`.
        fn run(&self, args: &[&str]) -> (Result<i32, String>, String, String) {
            let (full, patch) = (self.path("full.txt"), self.path("c.patch"));
            let mut argv: Vec<&str> = [args, &["--full", &full][..]].concat();
            if args.contains(&"--git") {
                argv.extend(["--patch", &patch]);
            }
            let argv: Vec<String> = argv.into_iter().map(str::to_owned).collect();
            let code = run(&parse_cli(&argv).unwrap(), &argv, &msg::EN).map_err(|f| f.0);
            let take = |p: &str| {
                let s = std::fs::read_to_string(p).unwrap_or_default().replace("\r\n", "\n");
                let _ = std::fs::remove_file(p);
                s
            };
            (code, take(&full), take(&patch))
        }
    }

    #[test]
    fn exclude_works_with_git() {
        if proc::which("git").is_none() {
            return;
        }
        let lab = Lab::new();
        let root = lab.path("r");
        for f in ["a.txt", "x.gen", "é b.gen", "old.txt", "keep.gen"] {
            lab.write(&format!("r/{f}"), &format!("{f}\n1\n2\n3\n4\n5\n"));
        }
        lab.git(&["init", "-q"]);
        lab.commit();
        lab.write("r/a.txt", "a.txt\n1\n2\n3\n4\nnew\ndiff --git a/x.gen b/x.gen\n");
        lab.write("r/x.gen", "x\n");
        lab.write("r/é b.gen", "y\n");
        lab.git(&["mv", "old.txt", "sub.gen"]);
        lab.git(&["mv", "keep.gen", "kept.txt"]);
        lab.write("r/new.gen", "untracked\n");
        lab.write("r/new.txt", "untracked\n");

        let (code, list, patch) = lab.run(&["--git", "--root", &root, "--exclude", "*.gen"]);
        assert_eq!(code, Ok(0));
        assert_eq!(
            list,
            "change_set: 3 file(s): 1 added, 1 changed, 0 removed, 1 renamed; +3 -1 lines; source git HEAD\n\
             M a.txt (+2 -1)\nR keep.gen -> kept.txt (+0 -0)\nA new.txt (+1)\n"
        );
        let heads: Vec<&str> = patch.lines().filter(|l| l.starts_with("diff --")).collect();
        assert_eq!(
            heads,
            ["diff --git a/a.txt b/a.txt", "diff --git a/keep.gen b/kept.txt", "diff --change_set a/new.txt b/new.txt"]
        );
        assert!(patch.contains("+diff --git a/x.gen b/x.gen\n") && !patch.contains("-x.gen"), "{patch}");

        // the prefixes of the user's git do not bring the files back
        lab.git(&["config", "diff.noprefix", "true"]);
        assert_eq!(lab.run(&["--git", "--root", &root, "--exclude", "*.gen"]).2, patch);
        // nothing left = an empty change set, nothing written
        assert_eq!(lab.run(&["--git", "--root", &root, "--exclude", "*"]), (Ok(1), String::new(), String::new()));
        // without the option every file is there
        assert!(lab.run(&["--git", "--root", &root]).1.starts_with("change_set: 7 file(s): "));
    }

    /// `s` + the comment "表示" (its first character ends with the byte of a backslash) in code page 932.
    fn sjis(s: &str) -> Vec<u8> {
        [s.as_bytes(), b"// \x95\x5c\x8e\xa6\x82\xb7\x82\xe9\r\n"].concat()
    }

    #[test]
    fn shift_jis_source_is_text() {
        let lab = Lab::new();
        let write = |rel: &str, b: &[u8]| {
            lab.write(rel, "");
            std::fs::write(lab.path(rel), b).unwrap();
        };
        let (old, new) = (sjis("int a = 1;\r\n"), sjis("int a = 2;\r\n"));
        write("old/a.cpp", &old);
        write("new/a.cpp", &new);
        write("old/b.bin", b"a\0b");
        write("new/b.bin", b"a\0c");
        let (o, n, p) = (lab.path("old"), lab.path("new"), lab.path("d.patch"));
        let (code, list, _) = lab.run(&["--dirs", &o, &n, "--patch", &p]);
        assert_eq!(code, Ok(0));
        assert!(list.contains("M a.cpp (+1 -1)\n") && list.contains("M b.bin (binary)\n"), "{list}");
        let patch = std::fs::read_to_string(&p).unwrap();
        assert!(patch.contains("+int a = 2;") && patch.contains(" // 表示する"), "{patch}");

        if proc::which("git").is_none() {
            return;
        }
        let root = lab.path("r");
        write("r/a.cpp", &old);
        write("r/to_utf8.cpp", &old);
        lab.write("r/u.cpp", "// 表\nint b;\n");
        lab.git(&["init", "-q"]);
        lab.commit();
        write("r/a.cpp", &new);
        lab.write("r/to_utf8.cpp", "int a = 1;\r\n// 表示する\r\n");
        lab.write("r/u.cpp", "// 表\nint c;\n");
        let (code, list, patch) = lab.run(&["--git", "--root", &root]);
        assert_eq!(code, Ok(0));
        assert!(list.contains("M a.cpp (+1 -1)\n"), "{list}");
        assert!(patch.contains("+int a = 2;") && patch.contains(" // 表示する") && patch.contains(" // 表\n"), "{patch}");
        assert!(patch.contains("-// 表示する") && patch.contains("+// 表示する"), "{patch}");
        assert!(!patch.contains('\u{fffd}'), "{patch}");
    }

    #[test]
    fn exclude_works_with_manifests() {
        let lab = Lab::new();
        let (a, b) = ("a".repeat(64), "b".repeat(64));
        lab.write("old", &format!("{a}  d/x.gen\n{a}  y.txt\n"));
        lab.write("new", &format!("{b}  d/x.gen\n{b}  y.txt\n"));
        let (old, new) = (lab.path("old"), lab.path("new"));
        let (code, list, _) = lab.run(&["--manifest", &old, &new, "--exclude", "*.gen"]);
        assert_eq!((code, list.lines().skip(1).collect::<Vec<_>>()), (Ok(0), vec!["M y.txt"]));
        let (code, list, _) = lab.run(&["--manifest", &old, &new, "--exclude", "*.gen", "--exclude", "y.*"]);
        assert_eq!((code, list.as_str()), (Ok(1), ""));
    }

    #[test]
    fn merge_base_leaves_out_what_the_other_branch_did() {
        if proc::which("git").is_none() {
            return;
        }
        let lab = Lab::new();
        let root = lab.path("r");
        lab.write("r/a.txt", "a\n");
        lab.git(&["init", "-q"]);
        lab.git(&["checkout", "-q", "-b", "main"]);
        lab.commit();
        lab.git(&["checkout", "-q", "-b", "my-feature"]);
        lab.write("r/mine.txt", "m\n");
        lab.commit();
        lab.git(&["checkout", "-q", "main"]);
        lab.write("r/a.txt", "b\n");
        lab.write("r/theirs.txt", "t\n");
        lab.commit();
        lab.git(&["checkout", "-q", "my-feature"]);

        let (code, list, _) = lab.run(&["--git", "main", "--root", &root]);
        assert!(code == Ok(0) && list.starts_with("change_set: 3 file(s): 1 added, 1 changed, 1 removed;"), "{list}");
        let (code, list, patch) = lab.run(&["--git", "main", "--merge-base", "--root", &root]);
        assert_eq!((code, list.lines().skip(1).collect::<Vec<_>>()), (Ok(0), vec!["A mine.txt (+1)"]));
        assert!(list.contains("; source git main (merge base "), "{list}");
        assert_eq!(patch.lines().filter(|l| l.starts_with("diff ")).collect::<Vec<_>>(), ["diff --git a/mine.txt b/mine.txt"]);

        // no way back to the tip of REV
        lab.git(&["checkout", "-q", "--orphan", "alone"]);
        lab.commit();
        let why = lab.run(&["--git", "main", "--merge-base", "--root", &root]).0.unwrap_err();
        assert!(why.contains("no merge base of main and HEAD: no common commit") && why.contains("Fix: "), "{why}");
        let why = lab.run(&["--git", "nope", "--merge-base", "--root", &root]).0.unwrap_err();
        assert!(why.contains("no merge base of nope and HEAD: fatal: "), "{why}");
        for args in [&["--dirs", &root, &root][..], &["--manifest", "a", "b"], &["--snapshot", &root]] {
            let argv: Vec<String> = args.iter().chain(&["--merge-base"]).map(|s| (*s).to_owned()).collect();
            let why = run(&parse_cli(&argv).unwrap(), &argv, &msg::EN).map_err(|f| f.0).unwrap_err();
            assert!(why.contains(&format!("--merge-base cannot be used with {}", args[0])), "{why}");
        }
    }

    #[test]
    fn patch_headers_as_git_writes_them() {
        assert_eq!(header_path("a/", "é b.txt"), "a/é b.txt");
        assert_eq!(header_path("b/", "q\"\t\u{1}\\"), "\"b/q\\\"\\t\\001\\\\\"");
        let raw = "* Unmerged path x\ndiff --git a/x b/x\n-1\n+2\ndiff --git a/y b/y\n+3\n";
        assert_eq!(drop_sections(raw, &[Item::new("M", "x", None, None, false)]), "diff --git a/y b/y\n+3\n");
        assert_eq!(drop_sections(raw, &[]), raw);
    }
}
