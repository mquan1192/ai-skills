//! What the three package installers (`flow`, `kb`, `design`) share: where the plugin files and `bin/` come from,
//! the MANIFEST check, the hook command, and the run / report loop of their Python `run()`.

use super::{InstallError, Op, Package, Plan, Res, SHARED, Src};
use super::{apply, content_sha, describe, describe_rollback, list_backups, read_bytes, rollback, strings_folder};
use crate::env::{self, Machine, Target};
use qlib::fs as qfs;
use qlib::hash::sha256_hex;
use qlib::i18n::{Folder, Strings};
use qlib::out;
use qlib::pyjson::{Map, Value};
use qlib::time::Clock;
use qlib::{config, pyjson};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A plugin folder that this run installs from.
#[derive(Debug, Clone)]
pub struct Plugin {
    pub root: PathBuf,
    pub name: String,
    pub version: String,
}

fn plugin_json(root: &Path) -> Option<Map<String, Value>> {
    config::read_json(&root.join(".claude-plugin").join("plugin.json")).0
}

fn version_of(root: &Path) -> Option<String> {
    plugin_json(root)?.get("version")?.as_str().map(str::to_owned)
}

/// Folder of q-core. `source` = a repository (`<source>/plugins/q-core`) or the portable bundle with its zips
/// unpacked (`<source>/plugins/q-core-v4.0.0`); else the folder above the running
/// executable that holds `bin/SHA256SUMS` (the Linux binary sits one folder deeper).
fn core_root(source: Option<&str>) -> Res<PathBuf> {
    if let Some(s) = source {
        let plugins = qfs::abspath(Path::new(s)).join("plugins");
        let repo = plugins.join("q-core");
        let unpacked = |e: &std::fs::DirEntry| e.file_name().to_string_lossy().starts_with("q-core-v");
        let found = std::fs::read_dir(&plugins).into_iter().flatten().flatten().find(unpacked);
        return Ok(found.filter(|_| !repo.is_dir()).map_or(repo, |e| e.path()));
    }
    Machine::current().root().ok_or_else(|| InstallError::new("setup.bin_missing", &[]))
}

/// The plugin `name` (`q-flow`): in the repository, next to q-core in a downloaded kit (`q-flow-v4.0.0`) or in the
/// plugin cache of Claude Code (`…/q-core/4.0.0` → `…/q-flow/4.0.0`). Plugins that come from a claude.ai account
/// (`…/synced/<account>/<folder>`) can have a UUID as folder name: the `name` in their `plugin.json` decides.
pub fn plugin(name: &str, source: Option<&str>) -> Res<Plugin> {
    let core = core_root(source)?;
    let missing = || InstallError::new("setup.plugin_missing", &[("name", name)]);
    let near = core.parent().ok_or_else(missing)?;
    let version = version_of(&core).unwrap_or_default();
    let mut places = vec![near.join(name), near.join(format!("{name}-v{version}"))];
    if let Some(up) = near.parent() {
        places.push(up.join(name).join(&version));
    }
    let known = places.into_iter().find(|p| p.join(".claude-plugin").join("plugin.json").is_file());
    let root = known.or_else(|| sibling(near, name, &version)).ok_or_else(missing)?;
    let info = plugin_json(&root).ok_or_else(missing)?;
    let text = |k: &str| info.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    Ok(Plugin { name: text("name"), version: text("version"), root })
}

/// The folder in `near` whose `plugin.json` has this name; the one of `version` first.
fn sibling(near: &Path, name: &str, version: &str) -> Option<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(near).ok()?.flatten().map(|e| e.path()).collect();
    dirs.sort();
    let text = |d: &Path, k: &str| plugin_json(d)?.get(k)?.as_str().map(str::to_owned);
    dirs.retain(|d| text(d, "name").as_deref() == Some(name));
    let same = dirs.iter().find(|d| text(d, "version").as_deref() == Some(version));
    same.or(dirs.first()).cloned()
}

/// Every file of `bin/`, checked against `bin/SHA256SUMS`, for `<project>/.claude/qkit/bin/`. A listed binary of
/// another machine may be absent (each machine downloads only its own); the one of this machine must be there.
pub fn bin_files(source: Option<&str>) -> Res<Vec<(Src, String)>> {
    let bin = core_root(source)?.join("bin");
    let sums = bin.join("SHA256SUMS");
    if !sums.is_file() {
        return Err(InstallError::new("setup.bin_missing", &[]));
    }
    let raw = read_bytes(&sums)?;
    let text = String::from_utf8_lossy(&raw).into_owned();
    let own = Machine::current().own_binary();
    if let Some(name) = own.filter(|o| !env::sums(&text).any(|(_, n)| n == *o)) {
        return Err(InstallError::new("setup.bin_bad", &[("path", name)]));
    }
    let mut out = vec![(Src::Bytes(raw), format!("{SHARED}bin/SHA256SUMS"))];
    for (want, name) in env::sums(&text) {
        let bad = || InstallError::new("setup.bin_bad", &[("path", name)]);
        // the same rule as for a project path: nothing outside bin/
        let path = super::safe_join(&bin, name)?;
        let absent = path.symlink_metadata().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
        if absent && env::is_binary(name) && own != Some(name) {
            continue;
        }
        let data = read_bytes(&path).map_err(|_| bad())?;
        if sha256_hex(&data) != want {
            return Err(bad());
        }
        out.push((Src::Bytes(data), format!("{SHARED}bin/{name}")));
    }
    if out.len() < 2 {
        return Err(InstallError::new("setup.bin_bad", &[("path", "SHA256SUMS")]));
    }
    Ok(out)
}

/// One line for the dry run when the kit lacks the binary of a platform it is published for: it would be missing on
/// that platform. `files` = what the install writes, `target` = a project whose own copy may already have it.
pub fn missing_note(files: &[(Src, String)], target: Option<&Path>, strings: &Strings) -> Option<String> {
    let dest = |name: &str| format!("{SHARED}bin/{name}");
    let (src, _) = files.iter().find(|(_, d)| *d == dest(env::SUMS))?;
    let raw = src.read().ok()?;
    let text = String::from_utf8_lossy(&raw);
    let there = |name: &str, want: &str| {
        let copy = |t: &Path| super::disk_sha(t, &dest(name)).ok().flatten();
        files.iter().any(|(_, d)| *d == dest(name)) || target.and_then(copy).is_some_and(|h| h == want)
    };
    let lacks = |t: &Target| env::sums(&text).any(|(want, n)| n == t.file() && !there(n, want));
    let missing: Vec<Target> = Target::ALL.into_iter().filter(lacks).collect();
    let word = match missing.as_slice() {
        [] => return None,
        [one] => one.name(),
        _ => "all",
    };
    let paths: Vec<String> = missing.iter().map(|t| format!("bin/{}", t.file())).collect();
    Some(strings.t("setup.bin_other", &[("path", &paths.join(", ")), ("target", word)]))
}

impl Plugin {
    pub fn path(&self, rel: &str) -> PathBuf {
        rel.split('/').fold(self.root.clone(), |p, part| p.join(part))
    }

    pub fn file(&self, rel: &str, dest: &str) -> (Src, String) {
        (Src::Path(self.path(rel)), dest.to_owned())
    }

    /// The plugin when its folder is found, else only its name: enough to list, undo and uninstall, which the copy
    /// of `q` inside a project can do too.
    pub fn or_name(name: &str, source: Option<&str>) -> Plugin {
        plugin(name, source).unwrap_or_else(|_| Plugin {
            root: PathBuf::new(),
            name: name.to_owned(),
            version: qlib::VERSION.to_owned(),
        })
    }

    /// Every file below `src_rel`, with its place below `dest_rel`.
    pub fn tree(&self, src_rel: &str, dest_rel: &str) -> Vec<(Src, String)> {
        walk(&self.path(src_rel)).iter().map(|r| self.file(&format!("{src_rel}/{r}"), &format!("{dest_rel}/{r}"))).collect()
    }

    /// The files of one skill of a folder install: `SKILL.md` gets the folder name as its front matter `name`, so
    /// the command stays `/flow-card`, `/kb-search`, `/design-web`. Second value: a name line was found.
    pub fn skill(&self, skill: &str, folder: &str, dest: &str) -> Res<(Vec<(Src, String)>, bool)> {
        let mut found = false;
        let mut files = self.tree(&format!("skills/{skill}"), dest);
        for (src, rel) in &mut files {
            if *rel == format!("{dest}/SKILL.md") {
                let text = String::from_utf8(src.read()?).map_err(|_| InstallError::raw(format!("{rel}: not valid UTF-8")))?;
                let new = rename_skill(&text, folder);
                found = new.is_some();
                *src = Src::Bytes(new.unwrap_or(text).into_bytes());
            }
        }
        Ok((files, found))
    }

    /// Files of `rels` whose SHA-256 differs from `MANIFEST.json`, or that are missing or not listed (a git clone
    /// with CRLF line ends still matches). None: no readable `MANIFEST.json`.
    pub fn check(&self, rels: &[String]) -> Option<Vec<String>> {
        let data = config::read_json(&self.root.join("MANIFEST.json")).0?;
        let listed = data.get("files")?.as_object()?;
        let bad = |rel: &String| {
            let want = listed.get(rel).and_then(|e| e.get("sha256")).and_then(Value::as_str);
            let Ok(b) = read_bytes(&self.path(rel)) else { return true };
            want.is_none_or(|w| w != sha256_hex(&b) && w != content_sha(&b, None))
        };
        let seen: BTreeSet<&String> = rels.iter().collect();
        Some(seen.into_iter().filter(|r| bad(r)).cloned().collect())
    }

    /// Source paths ("/" separators, relative to the plugin) below the given folders or files.
    pub fn sources(&self, tops: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        for top in tops {
            if self.path(top).is_dir() {
                out.extend(walk(&self.path(top)).into_iter().map(|r| format!("{top}/{r}")));
            } else {
                out.push((*top).to_owned());
            }
        }
        out
    }
}

/// `\A(---\r?\nname:[ \t]*)([a-z0-9-]+)([ \t]*\r?\n)` with the name replaced.
fn rename_skill(text: &str, name: &str) -> Option<String> {
    let rest = text.strip_prefix("---")?;
    let rest = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix('\n'))?;
    let after = rest.strip_prefix("name:")?.trim_start_matches([' ', '\t']);
    let tail = after.trim_start_matches(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if tail.len() == after.len() {
        return None;
    }
    let end = tail.trim_start_matches([' ', '\t']);
    if !(end.starts_with('\n') || end.starts_with("\r\n")) {
        return None;
    }
    Some(format!("{}{name}{tail}", text.get(..text.len() - after.len())?))
}

/// Relative paths ("/") of the files below `folder` that a package installs: no caches and no Python file, which
/// 4.0.0 does not install any more.
pub fn walk(folder: &Path) -> Vec<String> {
    let mut l = walk_all(folder);
    l.retain(|n| !n.ends_with(".py"));
    l
}

/// The same with the Python files.
pub fn walk_all(folder: &Path) -> Vec<String> {
    let mut out = Vec::new();
    qfs::walk(folder, &mut |w| {
        w.dirs.retain(|d| d != "__pycache__");
        w.dirs.sort();
        let mut names: Vec<&String> = w.files.iter().filter(|n| !n.ends_with(".pyc")).collect();
        names.sort();
        let base = w.dir.strip_prefix(folder).map(qfs::as_posix).unwrap_or_default();
        for n in names {
            out.push(if base.is_empty() { n.clone() } else { format!("{base}/{n}") });
        }
    });
    out
}

/// One line that both shells of Claude Code can run. For PowerShell the `sh` part is a block comment `<# … #>`; for
/// `sh` everything after the `#` is a comment. PowerShell needs the space before `<#`: inside a word it opens nothing.
fn both_shells(sh: &str, powershell: &str) -> String {
    const OPEN: &str = r"echo \' ' <#' >/dev/null; ";
    const CLOSE: &str = " #> | Out-Null; ";
    format!("{OPEN}{sh}{CLOSE}{powershell}")
}

/// The command of a hook entry in `.claude/settings.json`. It is silent and ends with 0 when the binary of the
/// machine is not there. The `*` branch names `linux-arm64` only when this `q` is the arm64 one.
pub fn hook_command(args: &str) -> String {
    let linux = if cfg!(all(target_os = "linux", target_arch = "aarch64")) { "linux-arm64" } else { "linux-x64" };
    let sh = format!(
        "f=\"${{CLAUDE_PROJECT_DIR}}/.claude/qkit/bin\"; case \"${{OSTYPE:-}}\" in msys*|cygwin*) f=\"$f/q.exe\" ;; \
         darwin*) exit 0 ;; *) f=\"$f/{linux}/q\" ;; esac; [ -x \"$f\" ] || exit 0; exec \"$f\" hook {args}"
    );
    let powershell = format!(
        "$f = \"$env:CLAUDE_PROJECT_DIR\\.claude\\qkit\\bin\\q.exe\"; if (Test-Path -LiteralPath $f) {{ & $f hook {args} }}; \
         exit 0"
    );
    both_shells(&sh, &powershell)
}

/// One hook group with one command. A `PreToolUse` hook that cannot start (Windows without Git Bash) must not block
/// the tool call; exit 2 of a hook that runs still blocks.
pub fn hook_group(event: &str, matcher: Option<&str>, args: &str) -> Value {
    let mut entry = Map::new();
    entry.insert("type".into(), Value::from("command"));
    entry.insert("command".into(), Value::from(hook_command(args)));
    entry.insert("timeout".into(), Value::from(10));
    if event == "PreToolUse" {
        entry.insert("onFailure".into(), Value::from("continue"));
    }
    let mut group = Map::new();
    if let Some(m) = matcher {
        group.insert("matcher".into(), Value::from(m));
    }
    group.insert("hooks".into(), Value::Array(vec![Value::Object(entry)]));
    Value::Object(group)
}

/// True when the q-core plugin is on for this project: `enabledPlugins` of the user, project and local settings, the
/// nearest scope that names q-core decides. The router then gives the prompt line, so a folder install leaves out
/// its own UserPromptSubmit hook.
pub fn router_on(target: &Path) -> bool {
    plugins_on(target).contains("q-core")
}

/// The plugins that `enabledPlugins` turns on for this project, the nearest scope decides. A plugin synced from
/// claude.ai is not seen.
pub fn plugins_on(target: &Path) -> BTreeSet<String> {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let user = env(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|h| Path::new(&h).join(".claude"));
    let home = env("CLAUDE_CONFIG_DIR").map(PathBuf::from).or(user);
    let mut on = BTreeSet::new();
    let project = target.join(".claude");
    let places = [
        home.map(|h| h.join("settings.json")),
        Some(project.join("settings.json")),
        Some(project.join("settings.local.json")),
    ];
    for path in places.into_iter().flatten() {
        let data = config::read_json(&path).0.unwrap_or_default();
        for (key, value) in data.get("enabledPlugins").and_then(Value::as_object).into_iter().flatten() {
            let name = key.split('@').next().unwrap_or("");
            match value.as_bool() {
                Some(true) => {
                    on.insert(name.to_owned());
                }
                Some(false) => {
                    on.remove(name);
                }
                None => {}
            }
        }
    }
    on
}

/// The language for the messages of an installer and the one it writes (`None` = nothing chosen yet).
pub fn languages(target: &Path, file: Option<&str>, given: Option<&str>) -> (config::Config, Option<String>, String) {
    let cfg = config::load(target, file, &Map::new(), &[], config::COMMON_FILE);
    let set = cfg.source("language").is_some_and(|s| s != "default");
    let chosen = given.or_else(|| cfg.get_str("language").filter(|_| set)).map(str::to_owned);
    let shown = config::resolve_language(chosen.as_deref().or_else(|| cfg.get_str("language")), None);
    (cfg, chosen, shown)
}

pub fn strings(table: &'static [(&'static str, &'static str)], language: &str) -> Strings {
    Strings::new(vec![Folder::Embedded(table), strings_folder()], language)
}

/// The core tables in the language of the project at `target`.
pub fn strings_here(target: &Path) -> Strings {
    let (_, _, shown) = languages(&qfs::abspath(target), None, None);
    Strings::new(vec![strings_folder()], &shown)
}

/// `os.path.basename(os.path.normpath(target)) or "project"`.
pub fn project_name(target: &Path) -> String {
    target.file_name().map_or_else(|| "project".to_owned(), |n| n.to_string_lossy().into_owned())
}

/// JSON text the installers write: two spaces, UTF-8, final newline.
pub fn dump(v: &Value) -> String {
    pyjson::dumps(v, pyjson::Opts::utf8().indent(2)) + "\n"
}

/// `--list-backups` / `--rollback STAMP`. None: neither was given.
pub fn undo(target: &Path, package: &Package, list: bool, stamp: Option<&str>, strings: &Strings) -> Res<Option<i32>> {
    if list {
        list_backups(target, &package.state_dir)?.iter().for_each(|s| out::line(s));
        return Ok(Some(0));
    }
    let Some(stamp) = stamp else { return Ok(None) };
    describe_rollback(&rollback(target, package, stamp)?, strings).iter().for_each(|l| out::line(l));
    out::line(&strings.t("rollback.done", &[("stamp", stamp)]));
    Ok(Some(0))
}

/// Git on Windows records every new file without the run bit, and a Linux session that checks the project out then
/// skips the hooks. One line with the command, when `written` (project paths) names such a file and the project is in
/// a git work tree.
pub fn run_bit_note(target: &Path, written: &[String], strings: &Strings) -> Option<String> {
    let linux = |p: &&String| {
        p.rsplit_once("/bin/").is_some_and(|(_, n)| n == "q" || (env::is_binary(n) && n != Target::WindowsX64.file()))
    };
    let paths: Vec<&str> = written.iter().filter(linux).map(String::as_str).collect();
    let git = Machine::current().os == "windows" && !paths.is_empty() && qfs::find_up(target, ".git").is_some();
    git.then(|| strings.t("setup.run_bit", &[("path", &paths.join(" "))]))
}

/// How `run` ends a package's install.
pub struct Run<'a> {
    pub apply: bool,
    /// `--target` as typed, for the undo line.
    pub target_arg: &'a str,
    /// The words after `q setup plugin`.
    pub word: &'a str,
    /// Also apply when only copies in `pending/` would be written (q-flow).
    pub pending_counts: bool,
    /// Lines after the undo line: (string key of the backup line, key of the next step).
    pub backup_key: Option<&'a str>,
    pub next_key: Option<&'a str>,
}

/// Report the plan; with `--apply` carry it out. Exit code 0 done or dry run, 1 error, 2 stopped.
pub fn run(plan: &Plan, strings: &Strings, r: &Run<'_>) -> i32 {
    if !r.apply
        && let Some(note) = missing_note(&plan.package.files, Some(&plan.target), strings)
    {
        out::line(&note);
    }
    describe(plan, strings).iter().for_each(|l| out::line(l));
    if !plan.blocked.is_empty() {
        return 2;
    }
    if !r.apply {
        if plan.changes() > 0 {
            out::line(&strings.t("plan.dry_run", &[]));
        }
        return 0;
    }
    if plan.changes() == 0 && (plan.pending.is_empty() || !r.pending_counts) {
        return 0;
    }
    let stamp = match apply(plan, &Clock::system()) {
        Ok(s) => s,
        Err(e) => {
            if e.key == "error.write_failed" {
                out::line(&strings.t("apply.rolled_back", &[]));
            }
            out::line(&format!("  {}", e.message(strings)));
            return 1;
        }
    };
    let new = |f: &&super::FileItem| matches!(f.op, Op::Add | Op::Update | Op::Adopt);
    let written: Vec<String> = plan.files.iter().filter(new).map(|f| f.dest.clone()).collect();
    run_bit_note(&plan.target, &written, strings).iter().for_each(|l| out::line(l));
    let undo = format!("q setup plugin {} --target \"{}\" --rollback {stamp}", r.word, r.target_arg);
    out::line(&strings.t("apply.done", &[("count", &plan.changes().to_string()), ("command", &undo)]));
    if let Some(key) = r.backup_key {
        let path = format!("{}/{}/{stamp}/", plan.package.state_dir, super::BACKUP);
        out::line(&strings.t(key, &[("path", &path)]));
    }
    if let Some(key) = r.next_key {
        out::line(&strings.t(key, &[]));
    }
    0
}

/// Take the user's config files out of a plan that would remove them; returns their paths.
pub fn keep_configs(plan: &mut Plan, configs: &[&str]) -> Vec<String> {
    let mut kept = Vec::new();
    plan.files.retain(|f| {
        let keep = configs.contains(&f.dest.as_str()) && matches!(f.op, Op::Remove | Op::KeepOrphan);
        if keep {
            kept.push(f.dest.clone());
        }
        !keep
    });
    kept
}

/// The `path` field of a blocked line.
pub fn blocked_path(fields: &super::Fields) -> Option<&str> {
    fields.iter().find(|(k, _)| *k == "path").map(|(_, v)| v.as_str())
}

/// Two options that exclude each other (argparse `add_mutually_exclusive_group`).
pub fn exclusive(a: &qlib::args::Args, pairs: &[(&str, &str)]) -> Result<(), qlib::err::QErr> {
    match pairs.iter().find(|(x, y)| a.flag(x) && a.flag(y)) {
        Some((x, y)) => Err(qlib::err::QErr::usage(format!("argument --{y}: not allowed with argument --{x}"))),
        None => Ok(()),
    }
}

/// The message of an error that reached `main`: exit 1.
pub fn failed(e: &InstallError, strings: &Strings) -> i32 {
    out::line(&e.message(strings));
    1
}
