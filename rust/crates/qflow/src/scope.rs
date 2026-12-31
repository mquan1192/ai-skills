//! Port of plugins/q-flow/scripts/cardflow/scope.py @533196aeafde.
//!
//! scope-check: files that changed since the start of a card and lie OUTSIDE the card's zones. Read only.
//!
//! - The start point is the time of `<cards>/<card>/baseline.manifest` (written once at BUILD start), or `--since`.
//! - A file counts as changed when its last-write time is at or after that point. The whole project is watched, except
//!   the folder names of zones.ignore, the trash folder and the process-log folder. Links are never followed: a link
//!   anywhere in the watched tree stops the command with exit 2.
//! - A baseline entry that lies outside the zones now (the zones were narrowed after BUILD started) is checked by hash:
//!   a missing file is "deleted", a different hash "changed". Another file deleted outside the zones cannot be known.
//!
//! - A file that git ignores (build output, caches) is left out and counted in one line; `--ignored` lists it like the
//!   others. git itself answers, so a tracked file always counts. Still listed: a protected path, a file that the card
//!   names, and a baseline entry. No git, no repository, or a project folder that is ignored as a whole: every file is
//!   listed.
//!
//! Allowed (not reported): the zones, their live targets, and the card's own folder. Other sessions may write in
//! parallel: the list is for checking your own work, not proof of who wrote a file.
//!
//! Output: at most 40 lines; `--out FILE` writes the full list to a NEW file inside the project; `--json` prints one
//! JSON object. Exit code: 0 no file outside the zones, 1 at least one, 2 wrong input.

use crate::cards::{self, Card};
use crate::core::{self, Project, message_of, out};
use crate::outscan::{MAX_CHARS, MAX_LINES, dumps, new_out_file, options, write_new};
use qlib::args::{Args, Opt, Pos, Spec};
use qlib::err::{Kind, QErr};
use qlib::pyjson::{Map, Value};
use qlib::re::StaticRe;
use qlib::time::{self, PyDt};
use qlib::{obj, proc, re_static, text};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

const JSON_ITEMS: usize = 100;
re_static!(SINCE_RE, r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$"); // T-2: a word of the command line

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&SINCE_RE]
}

const HELP_TEXT: &str = include_str!("data/help/scope-check.txt");
const SPEC: Spec = Spec::new(
    "q flow scope-check",
    &[
        Opt::flag("help").short('h'),
        Opt::value("since"),
        Opt::flag("ignored"),
        Opt::flag("json"),
        Opt::value("out"),
    ],
    &[Pos::one("card")],
);

pub fn parse_since(t: &str) -> Result<PyDt, QErr> {
    if SINCE_RE.get().is_none_or(|r| r.match_start(t).is_none()) {
        return Err(QErr::usage(format!(
            "--since '{t}' is not a time: write it as YYYY-MM-DDTHH:MM (local time), e.g. 2026-03-10T09:30."
        )));
    }
    time::strptime(t, "%Y-%m-%dT%H:%M")
        .filter(|_| !t.starts_with("0000"))
        .ok_or_else(|| QErr::usage(format!("--since '{t}' is not a real date and time (YYYY-MM-DDTHH:MM).")))
}

/// Lower-case relative prefixes that may change: zones, live targets, the card folder.
pub fn allowed_prefixes(p: &Project, card: &Card) -> Result<Vec<String>, QErr> {
    let mut found: Vec<String> = Vec::new();
    for m in cards::zone_map(p, card)? {
        for rel in [m.zone, m.target] {
            let rel = rel.replace('\\', "/").trim_matches('/').to_lowercase();
            if !rel.is_empty() && !found.contains(&rel) {
                found.push(rel);
            }
        }
    }
    found.push(format!("{}/{}", p.rel("cards")?, card.name).to_lowercase());
    Ok(found)
}

/// The files that the commands of q-flow write themselves (task store, status, board): no work of a session. Not in the
/// line "allowed", which names what the card may change.
fn own_files(p: &Project) -> Result<Vec<String>, QErr> {
    let tasks = core::s(core::prop(p.get("tasks"), "dir")).replace('\\', "/");
    let tasks = tasks.trim_start_matches("./").trim_matches('/');
    let docs = p.rel("process_docs")?;
    Ok([
        if tasks.is_empty() { ".workflow/tasks" } else { tasks },
        ".workflow/STATUS.md",
        ".workflow/status.json",
        crate::skills::AGENT_RUNS,
        &format!("{docs}/PROGRESS.md"),
        &format!("{docs}/PARTS.md"),
    ]
    .map(str::to_lowercase)
    .to_vec())
}

fn in_allowed(rel: &str, prefixes: &[String]) -> bool {
    let low = rel.to_lowercase();
    prefixes.iter().any(|z| low.strip_prefix(z.as_str()).is_some_and(|r| r.is_empty() || r.starts_with('/')))
}

/// One file outside the zones; `time` is `None` for a deleted one.
#[derive(Debug, Clone)]
struct Item {
    path: String,
    kind: &'static str,
    time: Option<PyDt>,
}

impl Item {
    fn when(&self) -> String {
        self.time.as_ref().map_or_else(|| "-".into(), core::short_time)
    }
}

/// The files whose last-write time is at or after `since`, without the trash and process-log folders.
fn changed_since(p: &Project, since: &PyDt) -> Result<Vec<Item>, QErr> {
    let skip = [p.rel("trash")?.to_lowercase() + "/", p.rel("process_log")?.to_lowercase() + "/"];
    let files = core::path_list_under(&p.root, &p.zone_ignore()?)?;
    Ok(files
        .into_iter()
        .filter(|f| f.time.naive >= since.naive)
        .filter(|f| !skip.iter().any(|x| f.rel.to_lowercase().starts_with(x)))
        .map(|f| Item { path: f.rel, kind: "changed", time: Some(f.time) })
        .collect())
}

/// Baseline entries outside the zones that are now missing (deleted) or different (changed).
fn baseline_outside(p: &Project, card: &Card, prefixes: &[String]) -> Result<Vec<Item>, QErr> {
    let mut found = Vec::new();
    for (path, hash) in cards::read_baseline(p, card)? {
        if in_allowed(&path, prefixes) {
            continue;
        }
        let full = core::join(&p.root, &path);
        if !full.is_file() || core::is_link(&full) {
            found.push(Item { path, kind: "deleted", time: None });
        } else if core::sha256_file(&full)?.to_lowercase() != hash.to_lowercase() {
            let time = fs::metadata(&full).ok().map(|md| core::mtime(&md));
            found.push(Item { path, kind: "changed", time });
        }
    }
    Ok(found)
}

/// Bytes of path names for one run of git: its answer then fits the buffer of a pipe while it still reads.
const BATCH: usize = 30_000;

/// Which of the paths git ignores. A tracked file is never one of them. `None` = nobody can say (no git, no repository,
/// an error).
fn ignored(p: &Project, files: &[Item]) -> Option<BTreeSet<String>> {
    let git = proc::which("git")?;
    let fixed = ["--no-optional-locks", "-c", "core.fsmonitor=false", "check-ignore", "--stdin", "-z"];
    let ask = |paths: Vec<u8>| {
        let opts = proc::Opts {
            cwd: Some(p.root.clone()),
            timeout: Some(std::time::Duration::from_secs(20)),
            stdin: Some(paths),
            ..Default::default()
        };
        // 0 = some are ignored, 1 = none, 128 = an error
        proc::run(&git, &fixed, &opts).ok().filter(|o| matches!(o.code, Some(0 | 1)))
    };
    // a project in an ignored folder of another repository: git would hide all of it
    if ask(b".\0".to_vec())?.code == Some(0) {
        return None;
    }
    let (mut found, mut batch) = (BTreeSet::new(), Vec::new());
    for (i, f) in files.iter().enumerate() {
        batch.extend(f.path.bytes().chain([0]));
        if batch.len() >= BATCH || i + 1 == files.len() {
            let answer = ask(std::mem::take(&mut batch))?;
            found.extend(answer.stdout.split(|b| *b == 0).filter(|b| !b.is_empty()).map(core::decode_text));
        }
    }
    Some(found)
}

/// Takes the files that git ignores out of `files`: the number for each top folder or file.
fn take_ignored(p: &Project, card: &Card, files: &mut Vec<Item>) -> BTreeMap<String, usize> {
    let mut left_out = BTreeMap::new();
    let Some(ignored) = ignored(p, files).filter(|x| !x.is_empty()) else { return left_out };
    let named = |path: &str| {
        p.protected(path) || cards::covering_entry(path, &card.protected).is_some() || card.text.contains(path)
    };
    files.retain(|f| {
        if !ignored.contains(&f.path) || named(&f.path) {
            return true;
        }
        let top = f.path.split_once('/').map_or_else(|| f.path.clone(), |(top, _)| format!("{top}/"));
        *left_out.entry(top).or_default() += 1;
        false
    });
    left_out
}

/// What a check found.
#[derive(Debug, Clone)]
pub struct Report {
    card: String,
    since: PyDt,
    source: &'static str,
    zones: Vec<String>,
    files: Vec<Item>,
    /// The files that git ignores, by top folder; not in `files`.
    ignored: BTreeMap<String, usize>,
}

/// `all` = also the files that git ignores.
pub fn scan(root: &Path, card_name: &str, since: &str, all: bool) -> Result<Report, QErr> {
    let p = Project::new(root)?;
    let card = cards::get_card(&p, card_name)?;
    let zones = allowed_prefixes(&p, &card)?;
    let base = card.dir.join("baseline.manifest");
    let (since, source) = if !since.is_empty() {
        (parse_since(since)?, "--since")
    } else if base.is_file() {
        let md = fs::metadata(&base).map_err(|e| core::os_error(&e, &base))?;
        (core::mtime(&md), "baseline.manifest time")
    } else {
        return Err(QErr::usage(format!(
            "{}/{name}/baseline.manifest is missing, so there is no start point. Run the card's baseline step \
             (q flow manifest {name} --baseline --as <role>) or pass --since YYYY-MM-DDTHH:MM.",
            p.rel("cards")?,
            name = card.name,
        )));
    };
    let mut files = changed_since(&p, &since)?;
    let own = own_files(&p)?;
    files.retain(|f| !in_allowed(&f.path, &zones) && !in_allowed(&f.path, &own));
    let ignored = if all { BTreeMap::new() } else { take_ignored(&p, &card, &mut files) };
    if base.is_file() {
        // one line per file: what the baseline says about it wins
        for item in baseline_outside(&p, &card, &zones)? {
            files.retain(|f| !core::ieq(&f.path, &item.path));
            files.push(item);
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Report { card: card.name, since, source, zones, files, ignored })
}

impl Report {
    /// How many files lie outside the zones.
    pub fn count(&self) -> usize {
        self.files.len()
    }

    fn head(&self) -> Vec<String> {
        let since = core::strftime(&self.since, "%Y-%m-%d %H:%M");
        let mut lines = vec![
            format!("scope-check {}: files changed since {since} ({}) outside the zones", self.card, self.source),
            format!("  allowed: {}", self.zones.join(", ")),
        ];
        if !self.ignored.is_empty() {
            let mut tops: Vec<String> = self.ignored.iter().take(5).map(|(top, n)| format!("{top} {n}")).collect();
            if self.ignored.len() > 5 {
                tops.push("...".into());
            }
            let n: usize = self.ignored.values().sum();
            lines.push(format!("  left out, git ignores them: {n} file(s) ({}); --ignored lists them", tops.join(", ")));
        }
        lines
    }

    fn items(&self) -> Vec<String> {
        self.files.iter().map(|f| format!("OUTSIDE {} {} {}", f.path, f.kind, f.when())).collect()
    }

    fn tail(&self) -> String {
        match self.files.len() {
            0 => "OK: no file changed outside the zones.".into(),
            n => format!(
                "FOUND: {n} file(s) outside the zones - check each one (yours by mistake, or another session's work)."
            ),
        }
    }

    fn full_text(&self) -> String {
        let mut lines = self.head();
        lines.extend(self.items());
        lines.push(self.tail());
        lines.join("\n")
    }

    pub fn screen_lines(&self, out_path: &str) -> Vec<String> {
        let mut lines = self.head();
        let items = self.items();
        let show = items.len().min(MAX_LINES - lines.len() - 2); // the last line and the line "more"
        lines.extend(items.iter().take(show).cloned());
        if items.len() > show {
            let rest = if out_path.is_empty() { "rerun with --out <file>" } else { out_path };
            lines.push(format!("... {} more; full list: {rest}", items.len() - show));
        } else if !out_path.is_empty() {
            lines.push(format!("full report: {out_path}"));
        }
        lines.push(self.tail());
        lines
    }

    /// The JSON object with the first `show` files.
    fn json(&self, show: usize) -> Map<String, Value> {
        let file = |f: &Item| obj! { "path" => f.path.clone(), "kind" => f.kind, "time" => f.when() };
        let doc = [
            ("card", Value::from(self.card.clone())),
            ("since", core::now_text(&self.since).into()),
            ("since_source", self.source.into()),
            ("zones", self.zones.clone().into()),
            ("files", self.files.iter().take(show).map(file).collect()),
            ("count", self.files.len().into()),
            ("ignored", self.ignored.values().sum::<usize>().into()),
        ];
        doc.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
    }

    fn render_json(&self, out_path: &str) -> String {
        let mut show = self.files.len().min(JSON_ITEMS);
        loop {
            let mut doc = self.json(show);
            let left = self.files.len() - show;
            doc.insert("truncated".into(), left.into());
            if left > 0 {
                let more = if out_path.is_empty() {
                    "rerun with --out <file> for the full list".into()
                } else {
                    format!("full list: {out_path}")
                };
                doc.insert("more".into(), more.into());
            }
            let t = dumps(doc);
            if text::len(&t) <= MAX_CHARS || show == 0 {
                return t;
            }
            show /= 2;
        }
    }
}

fn check(a: &Args, root: &Path) -> Result<i32, QErr> {
    let target = a.value("out").filter(|v| !v.is_empty());
    let file = target.map(|arg| new_out_file(root, arg).map(|full| (arg, full))).transpose()?;
    let data = scan(root, a.pos("card").unwrap_or(""), a.value("since").unwrap_or(""), a.flag("ignored"))?;
    let mut out_path = String::new();
    if let Some((arg, full)) = file {
        let body = if a.flag("json") { dumps(data.json(usize::MAX)) } else { data.full_text() };
        write_new(&full, arg, &body)?;
        out_path = full.to_string_lossy().into_owned();
    }
    if a.flag("json") {
        out(data.render_json(&out_path));
    } else {
        data.screen_lines(&out_path).iter().for_each(out);
    }
    Ok(i32::from(!data.files.is_empty()))
}

fn run(argv: &[String], root: &Path) -> Result<i32, QErr> {
    let a = match options(&SPEC, HELP_TEXT, argv) {
        Ok(a) => a,
        Err(code) => return Ok(code),
    };
    check(&a, root).or_else(|e| {
        out(if e.kind == Kind::Usage { format!("USAGE: {}", e.msg) } else { message_of(&e) });
        Ok(2)
    })
}

/// `q flow scope-check …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    crate::cli::run_module(argv, run)
}
