//! Port of shared/migrate/migrate.py @a5254f3713a8 (RS-06): what is left of the version 1 migration.
//!
//! Since 3.1.0 a version 1 install is always sent to 3.0.1 first (`RETIRED`), so the conversion itself is not here.
//! What a project can still need: the answer for its state, `--rollback <stamp>` of a migration that 3.x made, and
//! `--drop-redirects`. A migration that 3.0.1 left half done is refused with both ways out (CHOICE-20).
//!
//! ```text
//! q setup migrate [kb|flow|write|design] --target <project>
//! q setup migrate <package> --target <project> --rollback <stamp>
//! q setup migrate [<package>] --target <project> --drop-redirects [--apply]
//! ```
//!
//! Python had one copy per package; here the package is an argument, and without it all four are looked at.
//! Exit: 0 done, dry run or nothing to do · 1 error (rolled back) · 2 stopped or bad use.

use crate::core::{self, InstallError, Package, plug};
use qlib::args::{Args, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::i18n::Strings;
use qlib::pyjson::{self, Map, Value};
use qlib::time::{Clock, strftime_local};
use qlib::{fs as qfs, obj, out};
use std::path::Path;

const RECORD: &str = "migrate-record.json";

static I18N: [(&str, &str); 3] = [
    ("vi", include_str!("data/migrate-i18n/vi.json")),
    ("en", include_str!("data/migrate-i18n/en.json")),
    ("ja", include_str!("data/migrate-i18n/ja.json")),
];

const SPEC: Spec = Spec::new(
    "q setup migrate",
    &[
        Opt::value("target").help("the project folder (required)"),
        Opt::flag("apply").help("write (default: dry run)"),
        Opt::value("to").choices(&["folder", "plugin"]).help("no effect since 3.1.0"),
        Opt::value("python").help("no effect since 4.0.0"),
        Opt::flag("adopt").help("no effect since 3.1.0"),
        Opt::value("language").help("vi, en or ja (default: the project setting)"),
        Opt::flag("json").help("no effect since 3.1.0"),
        Opt::value("rollback").help("STAMP: undo a migration that 3.x made"),
        Opt::flag("drop-redirects").help("remove the redirect skills of the old names"),
    ],
    &[Pos::optional("package").help("kb, flow, write or design (default: all four)")],
);

/// One package and its version 1 names.
struct Facts {
    name: &'static str,
    word: &'static str,
    state: &'static str,
    v1_record: &'static str,
    skills: &'static [&'static str],
    hooks: &'static [&'static str],
}

const PACKAGES: [Facts; 4] = [
    Facts {
        name: "q-kb",
        word: "kb",
        state: ".qkb",
        v1_record: ".qkb/install/installed.json",
        skills: &[
            "q-knowledgebase",
            "q-kb-search",
            "q-kb-update",
            "q-kb-ingest",
            "q-kb-add",
            "q-kb-publish",
            "q-kb-request",
            "q-kb-sync",
        ],
        hooks: &["kbwatch.py", "kbroute.py", "kbguard.py", "kbcommon.py", "hook_reminder.py"],
    },
    Facts {
        name: "q-flow",
        word: "flow",
        state: ".workflow",
        v1_record: ".workflow/install-record.json",
        skills: &["q-wf-card", "q-wf-team", "q-wf-lead"],
        hooks: &["turnlog.py", "ctxwatch.py"],
    },
    Facts {
        name: "q-write",
        word: "write",
        state: ".writing-style",
        v1_record: ".writing-style/install-record.json",
        skills: &["q-writing-style", "q-doc-edit"],
        hooks: &["stylewatch.py"],
    },
    Facts {
        name: "q-design",
        word: "design",
        state: ".design",
        v1_record: ".webdesign/install-record.json",
        skills: &["q-webdesign"],
        hooks: &[],
    },
];

/// A stop (exit 2, the key of the message) or an error (exit 1).
enum Halt {
    Stop(&'static str, Vec<(&'static str, String)>),
    Fail(InstallError),
}
type Out<T> = Result<T, Halt>;

impl From<InstallError> for Halt {
    fn from(e: InstallError) -> Self {
        Halt::Fail(e)
    }
}
impl From<std::io::Error> for Halt {
    fn from(e: std::io::Error) -> Self {
        Halt::Fail(e.into())
    }
}
impl From<QErr> for Halt {
    fn from(e: QErr) -> Self {
        Halt::Fail(e.into())
    }
}

fn say(s: &Strings, key: &str, fields: &[(&str, &str)]) {
    out::line(&s.t(key, fields));
}

/// A JSON object of the project; None: no file, Err: not a JSON object.
fn read_object(target: &Path, rel: &str, bad: &'static str) -> Out<Option<Map<String, Value>>> {
    let path = core::safe_join(target, rel)?;
    if !path.is_file() {
        return Ok(None);
    }
    match pyjson::load_file_sig(&path) {
        Ok(Value::Object(m)) => Ok(Some(m)),
        _ => Err(Halt::Stop(bad, vec![("path", rel.to_owned())])),
    }
}

impl Facts {
    fn package(&self) -> Package {
        Package {
            name: self.name.into(),
            version: qlib::VERSION.into(),
            state_dir: self.state.into(),
            ..Package::default()
        }
    }

    fn record_rel(&self) -> String {
        format!("{}/{RECORD}", self.state)
    }

    fn migrate_record(&self, target: &Path) -> Out<Option<Map<String, Value>>> {
        let rel = self.record_rel();
        let rec = read_object(target, &rel, "migrate.stop.record_json")?;
        match rec {
            Some(r) if r.get("schema") != Some(&Value::from(1)) => {
                Err(Halt::Stop("migrate.stop.record_json", vec![("path", rel)]))
            }
            r => Ok(r),
        }
    }

    /// True when a version 1 install record is there (a record with a "schema" key is version 2 or later).
    fn version_1(&self, target: &Path) -> Out<bool> {
        let rec = read_object(target, self.v1_record, "migrate.stop.v1_json")?;
        Ok(rec.is_some_and(|r| !r.contains_key("schema")))
    }

    /// Paths that show a version 1 install without its record.
    fn traces(&self, target: &Path) -> Vec<String> {
        let skills = self.skills.iter().map(|s| format!(".claude/skills/{s}/SKILL.md"));
        let hooks = self.hooks.iter().map(|h| format!(".claude/hooks/{h}"));
        skills.chain(hooks).filter(|r| core::safe_join(target, r).is_ok_and(|p| p.is_file())).collect()
    }

    /// The backups the migration made for this package carry `"migrate": true`.
    fn made(&self, target: &Path, stamp: &str) -> bool {
        let rel = format!("{}/{}/{stamp}/{}", self.state, core::BACKUP, core::BACKUP_MANIFEST);
        let read = || read_object(target, &rel, "migrate.stop.record_json").ok().flatten();
        let mine = |m: Map<String, Value>| {
            m.get("migrate") == Some(&Value::Bool(true)) && m.get("package").and_then(Value::as_str) == Some(self.name)
        };
        core::is_stamp(stamp) && read().is_some_and(mine)
    }
}

/// Sort key of a stamp: `…-10` comes after `…-2`.
fn stamp_key(stamp: &str) -> (String, u64) {
    let n = stamp.get(16..).and_then(|n| n.parse().ok());
    match stamp.get(..15).filter(|_| core::is_stamp(stamp)) {
        Some(base) => (base.to_owned(), n.unwrap_or(1)),
        None => (stamp.to_owned(), 0),
    }
}

fn stamps(rec: Option<&Map<String, Value>>) -> Vec<String> {
    let l = rec.and_then(|r| r.get("stamps")).and_then(Value::as_array);
    l.into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect()
}

/// The state of one package. Only the refusals are left of the old run.
fn check(f: &Facts, target: &Path, target_arg: &str, s: &Strings) -> Out<()> {
    let rec = f.migrate_record(target)?;
    let state = rec.as_ref().and_then(|r| r.get("state")).and_then(Value::as_str).unwrap_or("?");
    if rec.is_some() && state != "done" {
        let first = stamps(rec.as_ref()).into_iter().next().unwrap_or_else(|| "?".to_owned());
        let command = format!("q setup migrate {} --target \"{target_arg}\" --rollback {first}", f.word);
        let fields =
            vec![("package", f.name.to_owned()), ("state", state.to_owned()), ("stamp", first), ("command", command)];
        return Err(Halt::Stop("migrate.stop.interrupted", fields));
    }
    if f.version_1(target)? {
        let fields = vec![("package", f.name.to_owned()), ("path", f.v1_record.to_owned())];
        return Err(Halt::Stop("migrate.stop.retired", fields));
    }
    if rec.is_some() {
        say(s, "migrate.nothing", &[("package", f.name)]);
        return Ok(());
    }
    let traces = f.traces(target);
    if let Some(first) = traces.first() {
        let count = traces.len().to_string();
        let fields = vec![("package", f.name.to_owned()), ("count", count), ("path", first.clone())];
        return Err(Halt::Stop("migrate.stop.no_record", fields));
    }
    say(s, "migrate.none", &[("package", f.name)]);
    Ok(())
}

/// Undo every backup of the package from `stamp` on, newest first (the install step's too). A finished migration
/// with a later install on top is refused: that install is undone first.
fn rollback(f: &Facts, target: &Path, stamp: &str, s: &Strings) -> Out<()> {
    if !f.made(target, stamp) {
        return Err(Halt::Stop("migrate.stop.rollback_unknown", vec![("stamp", stamp.to_owned())]));
    }
    let first = stamp_key(stamp);
    let mut run = core::list_backups(target, f.state)?;
    run.retain(|x| stamp_key(x) >= first);
    run.sort_by_key(|x| stamp_key(x));
    let rec = f.migrate_record(target)?;
    let recorded = stamps(rec.as_ref());
    let done = rec.as_ref().and_then(|r| r.get("state")).and_then(Value::as_str) == Some("done");
    if let Some(last) = recorded.iter().map(|x| stamp_key(x)).max().filter(|_| done)
        && let Some(newer) = run.iter().rfind(|x| stamp_key(x) > last && !recorded.contains(x))
    {
        return Err(Halt::Stop("migrate.stop.rollback_newer", vec![("stamp", newer.clone())]));
    }
    let mut lines = Vec::new();
    for x in run.iter().rev() {
        lines.extend(core::rollback(target, &f.package(), x)?);
    }
    core::describe_rollback(&lines, s).iter().for_each(|l| out::line(l));
    say(s, "migrate.rolled_back", &[("stamp", stamp)]);
    Ok(())
}

/// Remove the redirect skills that are still as the migration wrote them.
fn drop_redirects(f: &Facts, target: &Path, apply: bool, s: &Strings) -> Out<()> {
    let rec = f.migrate_record(target)?.unwrap_or_default();
    let mut made: Vec<(String, Value)> =
        rec.get("redirects").and_then(Value::as_object).cloned().unwrap_or_default().into_iter().collect();
    made.sort_by(|a, b| a.0.cmp(&b.0));
    let (mut gone, mut kept) = (Vec::new(), Map::new());
    for (rel, sha) in made {
        let path = core::safe_join(target, &rel)?;
        if !path.is_file() {
            continue;
        }
        if sha.as_str() == Some(&core::content_sha(&core::read_bytes(&path)?, Some(&rel))) {
            out::line(&format!("  {}", s.t("migrate.drop.remove", &[("path", &rel)])));
            gone.push(rel);
        } else {
            out::line(&format!("  {}", s.t("migrate.drop.kept", &[("path", &rel)])));
            kept.insert(rel, sha);
        }
    }
    if gone.is_empty() {
        say(s, "migrate.nothing", &[("package", f.name)]);
        return Ok(());
    }
    if !apply {
        say(s, "migrate.dry_run", &[]);
        return Ok(());
    }
    let mut rec = rec;
    rec.insert("redirects".into(), Value::Object(kept));
    rec.insert("redirects_dropped".into(), Value::Bool(true));
    let count = gone.len().to_string();
    let stamp = commit(f, target, &gone, &core::dump_json(&Value::Object(rec)), &Clock::system())?;
    say(s, "migrate.drop.done", &[("count", &count), ("stamp", &stamp)]);
    Ok(())
}

/// Back up, then remove `gone` and write the migration record; an error is rolled back. Same backup format as the
/// installer core, marked `"migrate": true`.
fn commit(f: &Facts, target: &Path, gone: &[String], record: &[u8], clock: &Clock) -> Out<String> {
    let state = core::safe_join(target, f.state)?;
    let stamp = core::make_stamp(&state, clock)?;
    let backup = state.join(core::BACKUP).join(&stamp);
    let record_rel = f.record_rel();
    let mut entries = Vec::new();
    for rel in gone.iter().chain([&record_rel]) {
        let path = core::safe_join(target, rel)?;
        let data = core::read_bytes(&path)?;
        core::write_like(&rel.split('/').fold(backup.join("files"), |p, part| p.join(part)), &data, Some(&path))?;
        let new = if *rel == record_rel { Value::from(qlib::hash::sha256_hex(record)) } else { Value::Null };
        let action = if new.is_null() { "migrate-delete" } else { "migrate-write" };
        let before = qlib::hash::sha256_hex(&data);
        entries.push(obj! {"path" => rel.clone(), "before" => before, "after" => new, "action" => action});
    }
    let manifest = obj! {
        "schema" => core::SCHEMA, "package" => f.name, "version" => qlib::VERSION,
        "created_at" => strftime_local(clock, "%Y-%m-%dT%H:%M:%S")?, "uninstall" => false, "migrate" => true,
        "entries" => Value::Array(entries),
    };
    core::write_bytes(&backup.join(core::BACKUP_MANIFEST), &core::dump_json(&manifest))?;
    let run = || -> Result<(), InstallError> {
        for rel in gone {
            std::fs::remove_file(core::safe_join(target, rel)?)?;
            core::prune_dirs(target, rel);
        }
        core::write_bytes(&core::safe_join(target, &record_rel)?, record)
    };
    if let Err(e) = run() {
        core::rollback(target, &f.package(), &stamp)?;
        return Err(InstallError::raw(format!("{} ({stamp})", e.english())).into());
    }
    Ok(stamp)
}

/// Run `step` for one package; print the stop or the error. Exit code.
fn one(s: &Strings, step: impl FnOnce() -> Out<()>) -> i32 {
    match step() {
        Ok(()) => 0,
        Err(Halt::Stop(key, fields)) => {
            let refs: Vec<(&str, &str)> = fields.iter().map(|(k, v)| (*k, v.as_str())).collect();
            say(s, key, &refs);
            2
        }
        Err(Halt::Fail(e)) => plug::failed(&e, s),
    }
}

fn run(a: &Args, picked: &[&Facts], target: &Path, target_arg: &str, s: &Strings) -> i32 {
    if let Some(stamp) = a.value("rollback") {
        // without a package: the one whose migration made this backup
        let mine: Vec<&&Facts> = picked.iter().filter(|f| picked.len() == 1 || f.made(target, stamp)).collect();
        if mine.is_empty() {
            say(s, "migrate.stop.rollback_unknown", &[("stamp", stamp)]);
            return 2;
        }
        return mine.iter().map(|f| one(s, || rollback(f, target, stamp, s))).max().unwrap_or(0);
    }
    let step = |f: &Facts| {
        if a.flag("drop-redirects") {
            drop_redirects(f, target, a.flag("apply"), s)
        } else {
            check(f, target, target_arg, s)
        }
    };
    picked.iter().map(|f| one(s, || step(f))).max().unwrap_or(0)
}

/// `q setup migrate …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    let Some(target_arg) = a.value("target") else {
        return Err(QErr::usage("q setup migrate: the following arguments are required: --target"));
    };
    let picked: Vec<&Facts> = match a.pos("package") {
        Some(p) => PACKAGES.iter().filter(|f| f.word == p || f.name == p).collect(),
        None => PACKAGES.iter().collect(),
    };
    if picked.is_empty() {
        let given = a.pos("package").unwrap_or("");
        return Err(QErr::usage(format!("q setup migrate: unknown package '{given}' (choose kb, flow, write, design)")));
    }
    let target = qfs::abspath(Path::new(target_arg));
    let shown = plug::languages(&target, None, a.value("language")).2;
    let strings = plug::strings(&I18N, &shown);
    if !target.is_dir() {
        say(&strings, "migrate.stop.target", &[("target", target_arg)]);
        return Ok(2);
    }
    Ok(run(&a, &picked, &target, target_arg, &strings))
}
