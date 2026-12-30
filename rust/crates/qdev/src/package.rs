//! Port of tools/package.py @82c058775ba2: one zip per plugin for people who install without the plugin
//! system, plus SHA256SUMS.txt.
//!
//! `qdev package [--root <repo>] [--out <folder>] [--plugin <name> ...] [--all]`
//!
//! Each plugin in `plugins/` becomes `<out>/<plugin>-v<version>.zip` (default out: `<repo>/dist`), one folder
//! `<plugin>-v<version>/` inside; `--all` also writes `<out>/qkit-v<version>.zip` with the whole repository.
//! `SHA256SUMS.txt` lists every zip in `<out>`. Every plugin is checked first (MANIFEST.json, forbidden files); one
//! problem and nothing is written: exit 1, one `REFUSED:` line each. The same files give the same bytes.
//!
//! New in 4.0 (start files in `boot/`, `bin/` built at run
//! time from the release files):
//! - the launcher `boot/q` of a plugin is written with mode 0100755, every other entry with 0100644 (as before);
//! - every zip is read back before it gets its final name: entries, contents, run bit;
//! - the `bin/` of a plugin with a `boot/` folder is never packed.

use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::glob::Pattern;
use qlib::hash::{sha256_file, sha256_hex};
use qlib::pyjson::{self, Value};
use qlib::zipx::{self, Archive, Member};
use qlib::{fs as qfs, out};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Names (matched against every path part, lower case) that never go into a zip.
const FORBIDDEN: [&str; 17] = [
    ".env", ".env.*", "*.pem", "*.key", "*.p12", "*.pfx", "id_rsa*", "id_ed25519*", "*.kdbx", "*.local.txt",
    "*.local.json", "*.log", ".ds_store", "thumbs.db", "desktop.ini", ".probe", "dist",
];
/// Folder names left out (and every cargo `target` folder, see `walk`). `.qkb` is the maintainers' own search index.
const SKIP_DIRS: [&str; 2] = [".git", "__pycache__"];
const SKIP_ALL: [&str; 5] = [".git", "__pycache__", ".probe", "dist", ".qkb"];

const FILE_MODE: u32 = 0o100_644;
const RUN_MODE: u32 = 0o100_755;

const SUMS: &str = "SHA256SUMS.txt";

static OPTS: &[Opt] = &[
    Opt::value("root").help("the repository (default: the one around the current folder)"),
    Opt::value("out").help("output folder (default: <root>/dist)"),
    Opt::append("plugin").help("only this plugin (repeat for more)"),
    Opt::flag("all").help("also zip the whole repository"),
];
static SPEC: Spec = Spec::new("qdev package", OPTS, &[]);

/// Relative name -> bytes of files that are not read from the zipped folder.
type Extra = BTreeMap<String, Vec<u8>>;

/// One zip to write.
struct Job {
    /// Zip name without `.zip`; also the one folder inside.
    prefix: String,
    base: PathBuf,
    files: Vec<String>,
    /// Added files; one with the name of a repository file takes its place.
    extra: Extra,
}

impl Job {
    /// The version in the zip name.
    fn version(&self) -> &str {
        self.prefix.rsplit_once("-v").map_or("", |(_, v)| v)
    }
}

/// A short name for the error (the ones of the 3.x messages).
fn io_name(e: &std::io::Error) -> &'static str {
    use std::io::ErrorKind as K;
    match e.kind() {
        K::NotFound => "FileNotFoundError",
        K::PermissionDenied => "PermissionError",
        K::IsADirectory => "IsADirectoryError",
        K::NotADirectory => "NotADirectoryError",
        _ => "OSError",
    }
}

fn read(path: &Path) -> Result<Vec<u8>, &'static str> {
    std::fs::read(path).map_err(|e| io_name(&e))
}

/// A JSON object, else why not.
fn read_object(path: &Path) -> Result<Value, &'static str> {
    let text = String::from_utf8(read(path)?).map_err(|_| "UnicodeDecodeError")?;
    let v = pyjson::loads(&text).map_err(|_| "JSONDecodeError")?;
    if v.is_object() { Ok(v) } else { Err("not a JSON object") }
}

/// `%s` of a JSON value.
fn py_str(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(v) => pyjson::repr(v),
        None => "None".to_owned(),
    }
}

fn join(base: &Path, rel: &str) -> PathBuf {
    rel.split('/').fold(base.to_path_buf(), |p, part| p.join(part))
}

fn at(path: &Path) -> impl Fn(QErr) -> QErr {
    let p = path.display().to_string();
    move |e| QErr::failed(format!("{p}: {}", e.msg))
}

/// Relative `/` paths of every file under `folder`, sorted; `skip` and `*.pyc` are left out. New here: a
/// cargo build folder (`target` next to a `Cargo.toml`) is never entered; it is large and full of machine paths.
/// Nor is the `bin/` of a plugin that has a `boot/` folder: `boot/q-boot.*` builds it at run time.
/// A file named `.git` is left out like the folder: in a git worktree it holds a path of this machine.
fn walk(folder: &Path, skip: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    qfs::walk(folder, &mut |w| {
        let rel = w.dir.strip_prefix(folder).map(qfs::as_posix).unwrap_or_default();
        let full = |n: &str| if rel.is_empty() { n.to_owned() } else { format!("{rel}/{n}") };
        let cargo = w.files.iter().any(|f| f == "Cargo.toml");
        let boot = w.dirs.iter().any(|d| d == "boot") && w.dir.join(".claude-plugin").join("plugin.json").is_file();
        w.dirs.retain(|d| !(skip.contains(&d.as_str()) || cargo && d == "target" || boot && d == "bin"));
        found.extend(w.files.iter().filter(|n| *n != ".git" && !n.ends_with(".pyc")).map(|n| full(n)));
    });
    found.sort();
    found
}

/// Path of `out` relative to `root` (`a/b`) when it is inside `root`, else `None` (also on another drive).
fn out_inside(out: &Path, root: &Path) -> Option<String> {
    let rel = qfs::relpath(out, root).ok()?.replace(std::path::MAIN_SEPARATOR, "/");
    (rel != "." && rel != ".." && !rel.starts_with("../")).then_some(rel)
}

/// The compiled `FORBIDDEN` patterns.
struct Forbidden(Vec<(&'static str, Pattern)>);

impl Forbidden {
    fn new() -> Forbidden {
        Forbidden(FORBIDDEN.iter().map(|p| (*p, Pattern::new(p, false))).collect())
    }
    /// The pattern that `rel` hits.
    fn hit(&self, rel: &str) -> Option<&'static str> {
        let low = rel.to_lowercase();
        low.split('/').find_map(|part| self.0.iter().find(|(_, p)| p.matches(part)).map(|(text, _)| *text))
    }
}

/// (version, files) of one plugin folder; what is wrong goes to `problems`.
fn check_plugin(folder: &Path, name: &str, no: &Forbidden, problems: &mut Vec<String>) -> Result<(String, Vec<String>), QErr> {
    let manifest = match read_object(&folder.join("MANIFEST.json")) {
        Ok(m) => m,
        Err(why) => {
            problems.push(format!("{name}: MANIFEST.json missing or unreadable ({why}); run qdev build-manifest --write"));
            return Ok(("None".to_owned(), Vec::new()));
        }
    };
    let plugin = read_object(&folder.join(".claude-plugin").join("plugin.json")).unwrap_or_else(|why| {
        problems.push(format!("{name}: .claude-plugin/plugin.json missing or unreadable ({why})"));
        Value::Null
    });
    let (version, pversion) = (manifest.get("version"), plugin.get("version").filter(|v| !v.is_null()));
    if version.and_then(Value::as_str).is_none_or(str::is_empty) {
        problems.push(format!("{name}: MANIFEST.json has no version"));
    } else if pversion.is_some() && pversion != version {
        problems.push(format!(
            "{name}: MANIFEST.json version {} differs from plugin.json {}",
            py_str(version),
            py_str(pversion)
        ));
    }
    let empty = pyjson::Map::new();
    let listed = manifest.get("files").and_then(Value::as_object).unwrap_or(&empty);
    let present = walk(folder, &SKIP_DIRS);
    for rel in &present {
        if let Some(why) = no.hit(rel) {
            problems.push(format!("{name}: {rel}: forbidden file ({why})"));
        } else if rel != "MANIFEST.json" && !listed.contains_key(rel) {
            problems.push(format!("{name}: {rel}: not in MANIFEST.json"));
        }
    }
    let mut rows: Vec<(&String, &Value)> = listed.iter().collect();
    rows.sort_by_key(|(rel, _)| *rel);
    for (rel, meta) in rows {
        let path = join(folder, rel);
        if !path.is_file() {
            problems.push(format!("{name}: {rel}: listed in MANIFEST.json but missing"));
        } else if meta.get("sha256").and_then(Value::as_str) != Some(&sha256_file(&path).map_err(at(&path))?) {
            problems.push(format!("{name}: {rel}: changed since MANIFEST.json; run qdev build-manifest --write"));
        } else if present.binary_search(rel).is_err() {
            problems.push(format!("{name}: {rel}: listed in MANIFEST.json but never packed (built or cached file)"));
        }
    }
    Ok((py_str(version), present))
}

// ---- run bits ----

/// Must this path be executable: the launcher `boot/q` of a plugin? As it is named in git (`plugins/<name>/boot/q`), in
/// a plugin zip (`<folder>/boot/q`) and in the `--all` zip (`<folder>/plugins/<name>/boot/q`).
pub fn is_run_entry(name: &str) -> bool {
    matches!(name.split('/').collect::<Vec<_>>().as_slice(), [_, "boot", "q"] | [.., "plugins", _, "boot", "q"])
}

/// Read a zip and return one line for every launcher entry (`is_run_entry`) that is not a Unix entry of mode 0100755.
/// Empty = fine, also when the zip holds no such entry. `Err` = not a readable zip.
pub fn check_run_bits(zip: &Path) -> Result<Vec<String>, QErr> {
    run_bit_problems(&mut Archive::open(zip).map_err(at(zip))?)
}

fn run_bit_problems(archive: &mut Archive) -> Result<Vec<String>, QErr> {
    let bad = |mode: Option<u32>| match mode {
        Some(RUN_MODE) => None,
        Some(m) => Some(format!("0{m:o}")),
        None => Some("no Unix mode".to_owned()),
    };
    let infos = archive.infos()?;
    let run = infos.iter().filter(|i| is_run_entry(&i.name));
    Ok(run.filter_map(|i| bad(i.mode.filter(|_| i.unix)).map(|m| format!("{}: run bit missing (mode {m}, not 0100755)", i.name))).collect())
}

// ---- writing ----

/// Deterministic zip: sorted names, fixed time, fixed modes, deflate level 9. It gets its name only after it was read
/// back. Returns (number of files, bytes).
fn write_zip(dest: &Path, job: &Job) -> Result<(usize, Vec<u8>), QErr> {
    let mut names: Vec<&String> = job.files.iter().filter(|f| !job.extra.contains_key(*f)).chain(job.extra.keys()).collect();
    names.sort();
    let mut members = Vec::with_capacity(names.len());
    for rel in names {
        let data = match job.extra.get(rel) {
            Some(d) => d.clone(),
            None => {
                let path = join(&job.base, rel);
                qfs::read_bytes(&path).map_err(at(&path))?
            }
        };
        let name = format!("{}/{rel}", job.prefix);
        let mode = Some(if is_run_entry(&name) { RUN_MODE } else { FILE_MODE });
        members.push(Member { name, data, deflate: true, mode });
    }
    let tmp = dest.with_file_name(format!("{}.zip.tmp", job.prefix));
    let finish = || {
        zipx::write(&tmp, &members)?;
        let bytes = qfs::read_bytes(&tmp)?;
        read_back(bytes.clone(), &members)?;
        std::fs::rename(&tmp, dest)?;
        Ok(bytes)
    };
    let result = finish().map_err(at(dest));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result.map(|bytes| (members.len(), bytes))
}

/// The written archive holds exactly `members`, and its launchers keep their run bit.
fn read_back(bytes: Vec<u8>, members: &[Member]) -> Result<(), QErr> {
    let mut archive = Archive::from_bytes(bytes)?;
    if !archive.names().iter().eq(members.iter().map(|m| &m.name)) {
        return Err(QErr::failed("read back: the entries are not the ones written"));
    }
    for m in members {
        if archive.read(&m.name)? != m.data {
            return Err(QErr::failed(format!("read back: {}: the content is not the one written", m.name)));
        }
    }
    let bad = run_bit_problems(&mut archive)?;
    if bad.is_empty() { Ok(()) } else { Err(QErr::failed(format!("read back: {}", bad.join("; ")))) }
}

/// Write SHA256SUMS.txt for every zip in `out`; how many it lists.
fn write_sums(out: &Path) -> Result<usize, QErr> {
    let names: Vec<String> = crate::repo_lib::list_dir(out).into_iter().filter(|n| n.ends_with(".zip")).collect();
    let mut text = String::new();
    for n in &names {
        text.push_str(&format!("{}  {n}\n", sha256_file(&out.join(n))?));
    }
    qfs::write_text_lf(&out.join(SUMS), &text)?;
    Ok(names.len())
}

/// The one version of all plugins; several → a problem line.
fn one_version(jobs: &[Job], problems: &mut Vec<String>) -> String {
    let mut versions: Vec<&str> = jobs.iter().map(Job::version).collect();
    versions.sort_unstable();
    versions.dedup();
    if versions.len() != 1 {
        let list = versions.join(", ");
        problems.push(format!("--all: plugins have different versions ({list}); one repository version is needed"));
    }
    versions.first().map_or("0", |v| *v).to_owned()
}

/// `qdev package …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let given = |name: &str| a.value(name).filter(|v| !v.is_empty());
    let root = crate::repo_lib::repo_root(a.value("root"));
    let pdir = root.join("plugins");
    if !pdir.is_dir() {
        out::line(&format!("package: no plugins/ folder in {}", root.display()));
        return Ok(2);
    }
    let mut names: Vec<String> = crate::repo_lib::list_dir(&pdir).into_iter().filter(|n| pdir.join(n).is_dir()).collect();
    if let Some(n) = a.values("plugin").iter().find(|n| !names.contains(n)) {
        out::line(&format!("package: unknown plugin '{n}' (have: {})", names.join(", ")));
        return Ok(2);
    }
    if !a.values("plugin").is_empty() {
        names = a.values("plugin").to_vec();
        names.sort();
        names.dedup();
    }
    let dist = given("out").map_or_else(|| root.join("dist"), |o| qfs::abspath(Path::new(o)));

    // everything is read and checked before the first byte is written
    let no = Forbidden::new();
    let (mut jobs, mut problems) = (Vec::new(), Vec::new());
    let licence = root.join("LICENSE");
    let licence = if licence.is_file() { Some(qfs::read_bytes(&licence).map_err(at(&licence))?) } else { None };
    if licence.is_none() {
        problems.push("repository: LICENSE missing; every plugin zip carries the repository LICENSE".to_owned());
    }
    for n in &names {
        let folder = pdir.join(n);
        let (version, files) = check_plugin(&folder, n, &no, &mut problems)?;
        let mut extra = Extra::new();
        // The plugins have no LICENSE of their own; the licence travels with each zip (Apache 2.0, section 4a).
        if let Some(text) = licence.as_ref().filter(|_| !files.iter().any(|f| f == "LICENSE")) {
            extra.insert("LICENSE".to_owned(), text.clone());
        }
        jobs.push(Job { prefix: format!("{n}-v{version}"), base: folder, files, extra });
    }
    if a.flag("all") {
        let version = one_version(&jobs, &mut problems);
        let mut files = walk(&root, &SKIP_ALL);
        if let Some(rel) = out_inside(&dist, &root) {
            files.retain(|f| !format!("{f}/").starts_with(&format!("{rel}/")));
        }
        for rel in &files {
            if let Some(why) = no.hit(rel) {
                problems.push(format!("repository: {rel}: forbidden file ({why})"));
            }
        }
        jobs.push(Job { prefix: format!("qkit-v{version}"), base: root.clone(), files, extra: Extra::new() });
    }
    if !problems.is_empty() {
        for p in &problems {
            out::line(&format!("REFUSED: {p}"));
        }
        out::line(&format!("package: REFUSED ({} problem(s)); nothing written", problems.len()));
        return Ok(1);
    }

    std::fs::create_dir_all(&dist).map_err(|e| at(&dist)(e.into()))?;
    for job in &jobs {
        let (count, bytes) = write_zip(&dist.join(format!("{}.zip", job.prefix)), job)?;
        let (name, size, sha) = (&job.prefix, bytes.len(), sha256_hex(&bytes));
        out::line(&format!("package: {name}.zip  {count} file(s)  {size} bytes  sha256 {sha}"));
    }
    let listed = write_sums(&dist)?;
    out::line(&format!("package: OK - {} zip(s), {SUMS} lists {listed}", jobs.len()));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_entries() {
        for yes in ["a-v1.0.0/boot/q", "plugins/a/boot/q", "k-v1.0.0/plugins/a/boot/q"] {
            assert!(is_run_entry(yes), "{yes}");
        }
        let no = ["q", "boot/q", "a/boot/q.exe", "a/boot/q/x", "a/boot/q-boot.sh", "a/bin/q", "k/plugins/a/bin/linux-x64/q"];
        for no in no.into_iter().chain(["k/plugins/a/hooks/boot/q", "k/docs/a/boot/q", "a/skills/x/boot/q"]) {
            assert!(!is_run_entry(no), "{no}");
        }
    }

    #[test]
    fn a_zip_without_the_run_bit_is_not_accepted() {
        let m = |name: &str, mode| Member { name: name.into(), data: b"x".to_vec(), deflate: true, mode: Some(mode) };
        let good = [m("a/boot/q", RUN_MODE), m("a/boot/q-boot.sh", FILE_MODE)];
        assert!(read_back(zipx::to_bytes(&good).unwrap(), &good).is_ok());
        for mode in [FILE_MODE, 0o755, 0o100_775] {
            let bad = [m("a/boot/a", RUN_MODE), m("a/boot/q", mode)];
            let e = read_back(zipx::to_bytes(&bad).unwrap(), &bad).unwrap_err();
            assert!(e.msg.contains("a/boot/q: run bit missing"), "{}", e.msg);
        }
        // the mode bytes alone are not enough: the host code must say Unix (byte 5 of the central directory entry)
        let one = [m("a/boot/q", RUN_MODE)];
        let mut bytes = zipx::to_bytes(&one).unwrap();
        let central = bytes.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
        bytes[central + 5] = 0;
        assert!(read_back(bytes, &one).unwrap_err().msg.contains("run bit missing"));
        // other entries, other content
        assert!(read_back(zipx::to_bytes(&good).unwrap(), &good[..1]).is_err());
        let other = [Member { data: b"y".to_vec(), ..one[0].clone() }];
        assert!(read_back(zipx::to_bytes(&one).unwrap(), &other).unwrap_err().msg.contains("content"));
    }

    #[test]
    fn out_folder() {
        let root = qfs::abspath(Path::new("repo-x"));
        assert_eq!(out_inside(&root.join("dist").join("v2"), &root), Some("dist/v2".to_owned()));
        assert_eq!(out_inside(&qfs::abspath(Path::new("dist")), &root), None);
        assert_eq!(out_inside(&root, &root), None);
        assert_eq!(out_inside(root.parent().unwrap(), &root), None);
    }

    #[test]
    fn forbidden_names() {
        let no = Forbidden::new();
        assert_eq!(no.hit("a/.ENV"), Some(".env"));
        assert_eq!(no.hit("dist/a.txt"), Some("dist"));
        assert_eq!(no.hit("keys/ID_RSA.pub"), Some("id_rsa*"));
        assert_eq!(no.hit("a/environment.md"), None);
    }
}
