//! Port of tools/package.py @82c058775ba2 (RS-16): one zip per plugin for people who install without the plugin
//! system, plus SHA256SUMS.txt.
//!
//! `qdev package [--root <repo>] [--out <folder>] [--plugin <name> ...] [--all]
//!  [--portable <python-embed zip> --portable-sha256 <sha256>] [--qexe <q.exe build>]`
//!
//! Each plugin in `plugins/` becomes `<out>/<plugin>-v<version>.zip` (default out: `<repo>/dist`), one folder
//! `<plugin>-v<version>/` inside; `--all` also writes `<out>/qkit-v<version>.zip` with the whole repository.
//! `SHA256SUMS.txt` lists every zip in `<out>`. Every plugin is checked first (MANIFEST.json, forbidden files); one
//! problem and nothing is written: exit 1, one `REFUSED:` line each. The same files give the same bytes.
//!
//! New in 4.0 (04-crate-contracts § 7, with the layout of the P6 design: start files in `boot/`, `bin/` built at run
//! time from the release files):
//! - the launcher `boot/q` of a plugin is written with mode 0100755, every other entry with 0100644 (as before);
//! - every zip is read back before it gets its final name: entries, contents, run bit;
//! - the `bin/` of a plugin with a `boot/` folder is never packed.
//!
//! `--portable` (3.x bundle with the Windows embeddable Python) and `--qexe` (3.x Go router) work as in 3.1.

use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::glob::Pattern;
use qlib::hash::{sha256_file, sha256_hex};
use qlib::pyjson::{self, Value};
use qlib::zipx::{self, Archive, Member};
use qlib::{fs as qfs, out, re, re_static};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Names (matched against every path part, lower case) that never go into a zip.
const FORBIDDEN: [&str; 17] = [
    ".env", ".env.*", "*.pem", "*.key", "*.p12", "*.pfx", "id_rsa*", "id_ed25519*", "*.kdbx", "*.local.txt",
    "*.local.json", "*.log", ".ds_store", "thumbs.db", "desktop.ini", ".probe", "dist",
];
/// Folder names left out (and every cargo `target` folder, see `walk`).
const SKIP_DIRS: [&str; 2] = [".git", "__pycache__"];
const SKIP_ALL: [&str; 4] = [".git", "__pycache__", ".probe", "dist"];

const FILE_MODE: u32 = 0o100_644;
const RUN_MODE: u32 = 0o100_755;

const QCORE: &str = "q-core";
const QEXE_REL: &str = "go/bin/q.exe";
const GOROUTER: &str = "lib/aiskills/gorouter.py";
const SUMS: &str = "SHA256SUMS.txt";

const EMBED_NEED: [&str; 3] = ["python.exe", "sqlite3.dll", "_sqlite3.pyd"];
const MIN_PORTABLE_MINOR: u64 = 10;
const FTS5_PROBE: &str = "import sqlite3,sys
c=sqlite3.connect(':memory:')
c.execute('CREATE VIRTUAL TABLE t USING fts5(x)')
print('%d.%d.%d %s' % (sys.version_info[:3] + (sqlite3.sqlite_version,)))
";
const BUNDLE_CMD: &str = r#"@echo off
rem Installs the plugins of this folder into a project with the Python in the python folder next to this file.
rem Nothing is installed on the machine and no admin rights are needed. Examples:
rem   install-all.cmd --target "<project folder>"            dry run, all plugins
rem   install-all.cmd --target "<project folder>" q-kb q-flow    dry run, two plugins
rem   add --apply to write; --uninstall --apply removes; --list shows the plugins
setlocal
if not defined AI_SKILLS_PYTHON set "AI_SKILLS_PYTHON=%~dp0python\python.exe"
"%~dp0python\python.exe" -I -B "%~dp0install_all.py" %*
exit /b %ERRORLEVEL%
"#;
const BUNDLE_TXT: &str = r#"Q Kit {version} - portable bundle (Windows x64)

This folder holds an official Python {python} (Windows embeddable package from python.org, SQLite {sqlite} with
FTS5) and the plugin zips {zips}.
The plugin zips are the same files as the single zips of the release (SHA256SUMS.txt). Nothing is installed on
the machine and no admin rights are needed.

Install into a project (a dry run first; nothing is written without --apply):
  install-all.cmd --target <project folder>                 all plugins
  install-all.cmd --target <project folder> q-kb q-flow     only some plugins
  install-all.cmd --target <project folder> --apply         write
  install-all.cmd --target <project folder> --uninstall --apply
With one plugin name, other options go to that plugin's installer unchanged, for example
  install-all.cmd --target <project folder> q-flow --mode team --init-data
q-write has no installer: its two skill folders (edit, digest) are copied into <project>\.claude\skills\.

Keep this folder where it is: the project then starts python\python.exe from here. To use the same Python for
the hooks and in a new terminal, set it for your user (no admin rights):
  setx AI_SKILLS_PYTHON "<this folder>\python\python.exe"
The hooks also need bash (Git for Windows); see the README of the repository, section on requirements.

Embeddable zip: {embed}
SHA-256: {sha}
"#;
const NOTICES_TXT: &str = r#"Third-party software in this bundle

python/
  The files of the Windows embeddable package of Python {python} from python.org, unchanged:
  {embed}, SHA-256 {sha}.
  Python is distributed under the PSF License Agreement (Python Software Foundation). The full licence text, with
  the licences of the components built into this Python (for example SQLite {sqlite}), is in python/LICENSE.txt.
  Copyright (c) 2001 Python Software Foundation; All Rights Reserved.

Third-party software inside a plugin zip is listed in the THIRD-PARTY-NOTICES.md of that zip. In the q-core zip, go/bin/q.exe
contains the Go standard library (BSD licence; the full text is in that file).

Everything else in this bundle (the plugin zips, install-all.cmd, install_all.py, PORTABLE.txt) is part of
Q Kit and under the licence in the LICENSE file of each plugin.
"#;

re_static!(EMBED_DLL, r"^python3(\d+)\.dll$");
re_static!(QEXE_BLOCK, r"QEXE_SHA256 = \{(.*?)\n\}", re::flags::S);
re_static!(QEXE_SHA, r#""([0-9a-f]{64})""#);

static OPTS: &[Opt] = &[
    Opt::value("root").help("the repository (default: the one around the current folder)"),
    Opt::value("out").help("output folder (default: <root>/dist)"),
    Opt::append("plugin").help("only this plugin (repeat for more)"),
    Opt::flag("all").help("also zip the whole repository"),
    Opt::value("portable").help("Windows embeddable Python zip: also write qkit-v<version>-portable.zip (3.x)"),
    Opt::value("portable-sha256").help("expected SHA-256 of the --portable zip (required with it)"),
    Opt::value("qexe").help("q.exe build of plugins/q-core/go: goes into the q-core zip as go/bin/q.exe (3.x)"),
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
    /// The version in the zip name, as Python cut it out.
    fn version(&self) -> &str {
        self.prefix.rsplit_once("-v").map_or("", |(_, v)| v)
    }
}

/// The name Python gives the exception.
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
fn walk(folder: &Path, skip: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    qfs::walk(folder, &mut |w| {
        let rel = w.dir.strip_prefix(folder).map(qfs::as_posix).unwrap_or_default();
        let full = |n: &str| if rel.is_empty() { n.to_owned() } else { format!("{rel}/{n}") };
        let cargo = w.files.iter().any(|f| f == "Cargo.toml");
        let boot = w.dirs.iter().any(|d| d == "boot") && w.dir.join(".claude-plugin").join("plugin.json").is_file();
        w.dirs.retain(|d| !(skip.contains(&d.as_str()) || cargo && d == "target" || boot && d == "bin"));
        found.extend(w.files.iter().filter(|n| !n.ends_with(".pyc")).map(|n| full(n)));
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
            problems.push(format!("{name}: MANIFEST.json missing or unreadable ({why}); run tools/build_manifest.py --write"));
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
            problems.push(format!("{name}: {rel}: changed since MANIFEST.json; run tools/build_manifest.py --write"));
        } else if present.binary_search(rel).is_err() {
            problems.push(format!("{name}: {rel}: listed in MANIFEST.json but never packed (built or cached file)"));
        }
    }
    Ok((py_str(version), present))
}

// ---- run bits (04-crate-contracts § 7) ----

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

// ---- --portable (3.x) ----

/// What is known of the embeddable Python.
struct Embed {
    entries: BTreeMap<String, Vec<u8>>,
    python: String,
    sqlite: String,
    note: Option<&'static str>,
}

/// The files of a Windows embeddable Python zip, or what is wrong with it.
fn read_embed(path: &Path, want_sha: &str, no: &Forbidden) -> Result<Embed, Vec<String>> {
    let data = read(path).map_err(|why| vec![format!("--portable: cannot read {} ({why})", path.display())])?;
    let got = sha256_hex(&data);
    if got != want_sha {
        let name = crate::repo_lib::base_name(path);
        return Err(vec![format!("--portable: SHA-256 of {name} is {got}, not the --portable-sha256 value; nothing used")]);
    }
    let unreadable = |_| vec![format!("--portable: {} is not a readable zip (BadZipFile)", path.display())];
    let mut archive = Archive::from_bytes(data).map_err(unreadable)?;
    let (mut entries, mut problems) = (BTreeMap::new(), Vec::new());
    for info in archive.infos().map_err(unreadable)?.into_iter().filter(|i| !i.is_dir()) {
        let name = info.name;
        if name.contains(['\\', ':']) || name.split('/').any(|p| p.is_empty() || p == "..") {
            problems.push(format!("--portable: unsafe name in the embeddable zip: {}", qlib::text::repr(&name)));
        } else if no.hit(&name).is_some() {
            problems.push(format!("--portable: forbidden file in the embeddable zip: {}", qlib::text::repr(&name)));
        } else {
            let bytes = archive.read(&name).map_err(unreadable)?;
            entries.insert(name, bytes);
        }
    }
    let mut top: Vec<String> = entries.keys().filter(|n| !n.contains('/')).map(|n| n.to_lowercase()).collect();
    top.sort();
    top.dedup();
    let dll = |n: &String| EMBED_DLL.try_get().ok()?.match_start(n)?.group_str(1).parse::<u64>().ok();
    match top.iter().filter_map(dll).collect::<Vec<u64>>().as_slice() {
        [minor] => {
            if *minor < MIN_PORTABLE_MINOR {
                problems.push(format!("--portable: Python 3.{minor} is too old; 3.{MIN_PORTABLE_MINOR} or later is needed"));
            }
            if !top.contains(&format!("python3{minor}._pth")) {
                problems.push(format!("--portable: python3{minor}._pth missing (not an embeddable package?)"));
            }
        }
        _ => problems.push("--portable: expected one python3NN.dll at the top of the embeddable zip".to_owned()),
    }
    for need in EMBED_NEED {
        if !top.iter().any(|n| n == need) {
            problems.push(format!("--portable: {need} missing in the embeddable zip"));
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let unknown = || "?".to_owned();
    if !cfg!(windows) {
        let note = Some("Python version and FTS5 not checked (python.exe runs only on Windows)");
        return Ok(Embed { entries, python: unknown(), sqlite: unknown(), note });
    }
    let (python, sqlite) = probe_embed(&entries).map_err(|e| vec![format!("--portable: {e}")])?;
    Ok(Embed { entries, python, sqlite, note: None })
}

/// Start python.exe once from a temporary copy: (Python version, SQLite version).
fn probe_embed(entries: &BTreeMap<String, Vec<u8>>) -> Result<(String, String), String> {
    let no_start = |why: &str| format!("python.exe of the embeddable zip did not start ({why})");
    let tmp = qfs::temp_dir("package-embed-").map_err(|_| no_start("OSError"))?;
    let run = || {
        for (name, data) in entries {
            let dest = join(&tmp, name);
            if let Some(d) = dest.parent() {
                std::fs::create_dir_all(d).map_err(|e| no_start(io_name(&e)))?;
            }
            std::fs::write(&dest, data).map_err(|e| no_start(io_name(&e)))?;
        }
        let opts = qlib::proc::Opts { cwd: Some(tmp.clone()), timeout: Some(Duration::from_secs(60)), ..Default::default() };
        let got = qlib::proc::run(&tmp.join("python.exe"), &["-I", "-S", "-B", "-c", FTS5_PROBE], &opts)
            .map_err(|_| no_start("OSError"))?;
        if got.timed_out {
            return Err(no_start("TimeoutExpired"));
        }
        let text = String::from_utf8_lossy(&got.stdout).into_owned();
        let code = got.code.unwrap_or(-1);
        match text.split_whitespace().collect::<Vec<_>>().as_slice() {
            [python, sqlite] if code == 0 => Ok(((*python).to_owned(), (*sqlite).to_owned())),
            _ => Err(format!("python.exe of the embeddable zip has no SQLite FTS5 (exit {code})")),
        }
    };
    let result = run();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

/// The files of the portable bundle; `zips` = (name, bytes) of the plugin zips just written.
fn bundle_extra(zips: &[(String, Vec<u8>)], version: &str, embed: Embed, name: &str, sha: &str, install_all: Vec<u8>) -> Extra {
    let sums: String = zips.iter().map(|(n, d)| format!("{}  {n}\n", sha256_hex(d))).collect();
    let list = zips.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ");
    let fields = [
        ("version", version),
        ("python", &embed.python),
        ("sqlite", &embed.sqlite),
        ("embed", name),
        ("sha", sha),
        ("zips", &list),
    ];
    let crlf = |t: &str| t.replace('\n', "\r\n").into_bytes();
    let text = |t: &str| crlf(&qlib::i18n::format_fields(t, &fields).unwrap_or_default());
    let mut extra: Extra = [
        (SUMS.to_owned(), sums.into_bytes()),
        ("install-all.cmd".to_owned(), crlf(BUNDLE_CMD)),
        ("install_all.py".to_owned(), install_all),
        ("PORTABLE.txt".to_owned(), text(BUNDLE_TXT)),
        ("THIRD-PARTY-NOTICES.txt".to_owned(), text(NOTICES_TXT)),
    ]
    .into();
    extra.extend(zips.iter().cloned());
    extra.extend(embed.entries.into_iter().map(|(n, d)| (format!("python/{n}"), d)));
    extra
}

// ---- --qexe (3.x) ----

/// (SHA-256, bytes) of the `--qexe` build, checked against QEXE_SHA256 of q-core's gorouter.py.
fn read_qexe(root: &Path, path: &Path) -> Result<(String, Vec<u8>), String> {
    let cannot = |p: &Path, why: &str| format!("--qexe: cannot read {} ({why})", p.display());
    let src = join(root, &format!("plugins/{QCORE}/{GOROUTER}"));
    let text = String::from_utf8(read(&src).map_err(|w| cannot(&src, w))?).map_err(|_| cannot(&src, "UnicodeDecodeError"))?;
    let block = QEXE_BLOCK.try_get().ok().and_then(|r| r.search(&text)).map_or("", |m| m.group_str(1));
    let known = QEXE_SHA.try_get().map(|r| r.findall(block)).unwrap_or_default();
    let data = read(path).map_err(|w| cannot(path, w))?;
    let digest = sha256_hex(&data);
    if !known.contains(&digest.as_str()) {
        return Err(format!("--qexe: SHA-256 {digest} is not in QEXE_SHA256 of {QCORE} {GOROUTER}"));
    }
    Ok((digest, data))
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
fn write_sums(out: &Path, extra_line: &str) -> Result<usize, QErr> {
    let names: Vec<String> = crate::repo_lib::list_dir(out).into_iter().filter(|n| n.ends_with(".zip")).collect();
    let mut text = String::new();
    for n in &names {
        text.push_str(&format!("{}  {n}\n", sha256_file(&out.join(n))?));
    }
    text.push_str(extra_line);
    qfs::write_text_lf(&out.join(SUMS), &text)?;
    Ok(names.len())
}

/// The one version of all plugins; several → a problem line that starts with `what`.
fn one_version(jobs: &[Job], what: &str, tail: &str, problems: &mut Vec<String>) -> String {
    let mut versions: Vec<&str> = jobs.iter().map(Job::version).collect();
    versions.sort_unstable();
    versions.dedup();
    if versions.len() != 1 {
        problems.push(format!("{what}: plugins have different versions ({}); one {tail} is needed", versions.join(", ")));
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
    let portable = match (given("portable"), given("portable-sha256")) {
        (Some(p), Some(s)) => Some((qfs::abspath(Path::new(p)), s.trim().to_lowercase())),
        (None, None) => None,
        _ => {
            out::line("package: --portable and --portable-sha256 go together");
            return Ok(2);
        }
    };

    // everything is read and checked before the first byte is written
    let no = Forbidden::new();
    let (mut jobs, mut problems) = (Vec::new(), Vec::new());
    let (mut built, mut notes, mut qexe_sha) = (Extra::new(), Vec::new(), None);
    if let Some(path) = given("qexe").map(|p| qfs::abspath(Path::new(p))) {
        if names.iter().any(|n| n == QCORE) {
            match read_qexe(&root, &path) {
                Ok((sha, data)) => {
                    qexe_sha = Some(sha);
                    built.insert(QEXE_REL.to_owned(), data);
                }
                Err(why) => problems.push(why),
            }
        } else {
            problems.push(format!("--qexe: the {QCORE} plugin is not part of this run"));
        }
    }
    let licence = root.join("LICENSE");
    let licence = if licence.is_file() { Some(qfs::read_bytes(&licence).map_err(at(&licence))?) } else { None };
    if licence.is_none() {
        problems.push("repository: LICENSE missing; every plugin zip carries the repository LICENSE".to_owned());
    }
    for n in &names {
        let folder = pdir.join(n);
        let (version, files) = check_plugin(&folder, n, &no, &mut problems)?;
        let mut extra = if n == QCORE { built.clone() } else { Extra::new() };
        // The plugins have no LICENSE of their own; the licence travels with each zip (Apache 2.0, section 4a).
        if let Some(text) = licence.as_ref().filter(|_| !files.iter().any(|f| f == "LICENSE")) {
            extra.insert("LICENSE".to_owned(), text.clone());
        }
        jobs.push(Job { prefix: format!("{n}-v{version}"), base: folder, files, extra });
    }
    if a.flag("all") {
        let version = one_version(&jobs, "--all", "repository version", &mut problems);
        let mut files = walk(&root, &SKIP_ALL);
        if let Some(rel) = out_inside(&dist, &root) {
            files.retain(|f| !format!("{f}/").starts_with(&format!("{rel}/")));
        }
        for rel in &files {
            if let Some(why) = no.hit(rel) {
                problems.push(format!("repository: {rel}: forbidden file ({why})"));
            }
        }
        let extra = built.iter().map(|(rel, d)| (format!("plugins/{QCORE}/{rel}"), d.clone())).collect();
        jobs.push(Job { prefix: format!("qkit-v{version}"), base: root.clone(), files, extra });
    }
    let mut bundle = None;
    if let Some((path, sha)) = portable {
        let embed = read_embed(&path, &sha, &no).map_err(|bad| problems.extend(bad)).ok();
        let version = one_version(jobs.get(..names.len()).unwrap_or(&[]), "--portable", "bundle version", &mut problems);
        let script = join(&root, "tools/portable/install_all.py");
        if !script.is_file() {
            problems.push("--portable: tools/portable/install_all.py missing".to_owned());
        } else if let Some(embed) = embed {
            notes.extend(embed.note.map(|n| format!("package: --portable: {n}")));
            let script = qfs::read_bytes(&script).map_err(at(&script))?;
            bundle = Some((version, embed, crate::repo_lib::base_name(&path), sha, script));
        }
    }
    if !problems.is_empty() {
        for p in &problems {
            out::line(&format!("REFUSED: {p}"));
        }
        out::line(&format!("package: REFUSED ({} problem(s)); nothing written", problems.len()));
        return Ok(1);
    }
    notes.iter().for_each(|n| out::line(n));

    std::fs::create_dir_all(&dist).map_err(|e| at(&dist)(e.into()))?;
    let write = |job: &Job| {
        let (count, bytes) = write_zip(&dist.join(format!("{}.zip", job.prefix)), job)?;
        let (name, size, sha) = (&job.prefix, bytes.len(), sha256_hex(&bytes));
        out::line(&format!("package: {name}.zip  {count} file(s)  {size} bytes  sha256 {sha}"));
        Ok::<_, QErr>(bytes)
    };
    let mut written = Vec::new();
    for job in &jobs {
        let bytes = write(job)?;
        if bundle.is_some() && written.len() < names.len() {
            written.push((format!("{}.zip", job.prefix), bytes));
        }
    }
    let mut count = jobs.len();
    if let Some((version, embed, name, sha, script)) = bundle {
        written.sort();
        let extra = bundle_extra(&written, &version, embed, &name, &sha, script);
        write(&Job { prefix: format!("qkit-v{version}-portable"), base: dist.clone(), files: Vec::new(), extra })?;
        count += 1;
    }
    let core = jobs.iter().find(|j| j.prefix.starts_with(&format!("{QCORE}-v"))).map_or("", |j| j.prefix.as_str());
    let line = qexe_sha.map(|sha| format!("{sha}  {core}/{QEXE_REL}\n")).unwrap_or_default();
    let listed = write_sums(&dist, &line)?;
    out::line(&format!("package: OK - {count} zip(s), {SUMS} lists {listed}"));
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
        assert!(re::force_all(&[&EMBED_DLL, &QEXE_BLOCK, &QEXE_SHA]).is_empty());
    }

    /// The texts of the bundle use the plugin names of 3.x, never the 2.x ones, and every field is filled.
    #[test]
    fn bundle_texts() {
        let old = re::Re::new(r"(?<![\w.-])(kb|flow|design|review|code|writing-style)(?![\w-])", 0).unwrap();
        for t in [BUNDLE_CMD, BUNDLE_TXT, NOTICES_TXT] {
            assert!(!old.is_match(t));
        }
        let embed = Embed { entries: BTreeMap::new(), python: "3.12.10".into(), sqlite: "3.49.1".into(), note: None };
        let zips = [("a-v1.0.0.zip".to_owned(), b"z".to_vec())];
        let x = bundle_extra(&zips, "1.0.0", embed, "embed.zip", "ab", Vec::new());
        let text = |n: &str| String::from_utf8(x[n].clone()).unwrap();
        for need in ["Q Kit 1.0.0 ", "3.12.10", "SQLite 3.49.1", "a-v1.0.0.zip.\r\n", "q-kb q-flow", "q-write has no installer"] {
            assert!(text("PORTABLE.txt").contains(need), "{need}");
        }
        for need in ["3.12.10", "embed.zip, SHA-256 ab.", "THIRD-PARTY-NOTICES.md of that zip", "go/bin/q.exe", "BSD"] {
            assert!(text("THIRD-PARTY-NOTICES.txt").contains(need), "{need}");
        }
        assert_eq!(text(SUMS), format!("{}  a-v1.0.0.zip\n", sha256_hex(b"z")));
        assert!(!text("install-all.cmd").replace("\r\n", "").contains('\n'));
    }
}
