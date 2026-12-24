//! Port of tools/portable/install_all.py @d6d3214655f6: install the plugins of the portable bundle.
//!
//! The bundle (`qkit-v<version>-portable`) is a folder with `bin/`, the plugin zips and `SHA256SUMS.txt`. Per plugin:
//! check the zip, unpack it once into `plugins/`, run its installer in this process. q-write has no installer: its two
//! skill folders are copied. 4.0.0 needs no Python and no `install-all.cmd`: the project gets its own copy of `q`.

use qlib::err::{QErr, finish};
use qlib::hash::sha256_hex;
use qlib::pyjson::{self, Value};
use qlib::re_static;
use qlib::{fs as qfs, out, zipx};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const USAGE: &str = "Usage (with the q of the unzipped bundle folder):
  q setup all --target <project folder>                       dry run, all plugins, writes nothing
  q setup all --target <project folder> q-kb q-flow           dry run, only these plugins
  q setup all --target <project folder> [<plugin> ...] --apply              install or update
  q setup all --target <project folder> [<plugin> ...] --uninstall [--apply]  remove (dry run without --apply)
  q setup all --list                                          the plugins of this bundle
Plugin names: the zips <plugin>-v<version>.zip of the bundle; \"all\" or no name = every plugin.
With exactly one plugin, every other option is passed on to its installer unchanged, for example
  q setup all --target <project folder> q-flow --mode team --init-data";

/// The plugins with a folder installer, in install order; every other one is used as a Claude Code plugin.
const ORDER: [&str; 4] = ["q-kb", "q-flow", "q-design", "q-write"];
const CORE: &str = "q-core";
/// q-write: (skill folder in the plugin, folder in `.claude/skills/`).
const COPY: &str = "q-write";
const COPY_SKILLS: [(&str, &str); 2] = [("edit", "writing-style-check"), ("digest", "digest")];
const OWN: [&str; 3] = ["--apply", "--uninstall", "--list"];
const SUMS: &str = "SHA256SUMS.txt";
/// The most that one plugin zip may hold unpacked. The largest plugin has a few MB.
const MAX_UNPACKED: u64 = 200_000_000;

re_static!(NAME_LINE, r"\A(---\r?\nname:[ \t]*)([a-z0-9-]+)([ \t]*\r?\n)");

/// plugin → (zip name, SHA-256 from SHA256SUMS.txt)
type Zips = BTreeMap<String, (String, String)>;
type Hashes = BTreeMap<String, String>;

/// The bundle: the folder above the running `q` that holds SHA256SUMS.txt.
fn bundle_dir(given: Option<&str>) -> Result<PathBuf, QErr> {
    if let Some(d) = given {
        return Ok(qfs::abspath(Path::new(d)));
    }
    let exe = qfs::realpath(&qlib::proc::self_exe()?);
    let found = exe.ancestors().skip(1).find(|d| d.join(SUMS).is_file()).map(Path::to_path_buf);
    found.ok_or_else(|| QErr::code(2, format!("install-all: no {SUMS} above this q; run the q of the portable bundle")))
}

fn bundle_zips(bundle: &Path) -> Result<Zips, QErr> {
    let text = std::fs::read(bundle.join(SUMS))
        .map_err(|_| QErr::code(2, format!("install-all: cannot read {SUMS} in {}", bundle.display())))?;
    let mut found = Zips::new();
    for line in String::from_utf8_lossy(&text).lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if let [sha, zip] = parts.as_slice()
            && let Some((name, _)) = zip.strip_suffix(".zip").and_then(|z| z.rsplit_once("-v"))
        {
            found.insert(name.to_owned(), ((*zip).to_owned(), sha.to_lowercase()));
        }
    }
    Ok(found)
}

fn has_installer(name: &str) -> bool {
    ORDER.contains(&name)
}

fn ordered<'a>(names: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut l: Vec<String> = names.cloned().collect();
    l.sort_by_key(|n| (ORDER.iter().position(|o| o == n).unwrap_or(ORDER.len()), n.clone()));
    l.dedup();
    l
}

#[derive(Default)]
struct Given {
    target: String,
    chosen: Vec<String>,
    apply: bool,
    uninstall: bool,
    list: bool,
    rest: Vec<String>,
}

/// The command line, or a usage message.
fn parse(argv: &[String], zips: &Zips) -> Result<Given, String> {
    let mut g = Given::default();
    let (mut target, mut chosen) = (None, Vec::new());
    let mut before = "";
    let mut it = argv.iter();
    while let Some(arg) = it.next() {
        let last = std::mem::replace(&mut before, arg.as_str());
        match arg.as_str() {
            "--target" => {
                let v = it.next().ok_or("--target needs a folder")?;
                before = v;
                target = Some(v.clone());
            }
            "--apply" => g.apply = true,
            "--uninstall" => g.uninstall = true,
            "--list" => g.list = true,
            "all" => chosen.extend(zips.keys().filter(|n| has_installer(n)).cloned()),
            a if a.starts_with("--target=") => target = a.split_once('=').map(|(_, v)| v.to_owned()),
            a if zips.contains_key(a) => chosen.push(a.to_owned()),
            a => {
                // a bare word is a plugin name unless it is the value of an option for the installer (--mode team)
                let value = last.starts_with('-') && !OWN.contains(&last) && !last.starts_with("--target=");
                if !a.starts_with('-') && !value {
                    let all = ordered(zips.keys()).join(", ");
                    return Err(format!("no plugin named {a}; the plugins are: {all}"));
                }
                g.rest.push(a.to_owned());
            }
        }
    }
    if g.list {
        g.chosen = ordered(zips.keys());
        return Ok(g);
    }
    g.target = target.filter(|t| !t.is_empty()).ok_or("--target <project folder> is required")?;
    let named = ordered(chosen.iter().filter(|n| !has_installer(n)));
    if let Some(first) = named.first() {
        let all = named.join(", ");
        return Err(format!("{all}: no folder installer; use it as a Claude Code plugin (/plugin install {first}@qkit)"));
    }
    g.chosen = if chosen.is_empty() {
        ordered(zips.keys().filter(|n| has_installer(n)))
    } else {
        ordered(chosen.iter())
    };
    if !g.rest.is_empty() {
        let rest = g.rest.join(" ");
        match g.chosen.as_slice() {
            [one] if one == COPY => return Err(format!("{one} has no installer; it takes no other options ({rest})")),
            [_] => {}
            _ => return Err(format!("options for an installer ({rest}) need exactly one plugin name")),
        }
    }
    Ok(g)
}

/// The problem of one plugin zip, if any.
fn check_zip(bundle: &Path, name: &str, zip: &str, want: &str) -> Option<String> {
    let path = bundle.join(zip);
    let Ok(data) = std::fs::read(&path) else { return Some(format!("{name}: {zip} is missing")) };
    if sha256_hex(&data) != want {
        return Some(format!("{name}: SHA-256 of {zip} differs from {SUMS}"));
    }
    let prefix = format!("{}/", zip.trim_end_matches(".zip"));
    let unsafe_name = |e: &String| {
        !e.starts_with(&prefix) || e.contains(['\\', ':']) || e.split('/').any(|p| p == "..")
    };
    let unreadable = || Some(format!("{name}: {zip} is not a readable zip"));
    let Ok(mut a) = zipx::Archive::from_bytes(data) else { return unreadable() };
    if a.names().iter().any(unsafe_name) {
        return Some(format!("{name}: unsafe name in {zip}"));
    }
    match a.infos() {
        Ok(l) if l.iter().any(zipx::Info::is_symlink) => Some(format!("{name}: symbolic link in {zip}")),
        Ok(l) if l.iter().fold(0, |n: u64, i| n.saturating_add(i.size)) > MAX_UNPACKED => {
            Some(format!("{name}: {zip} holds more than {} MB unpacked", MAX_UNPACKED / 1_000_000))
        }
        Ok(_) => None,
        Err(_) => unreadable(),
    }
}

/// `plugins/<plugin>-v<version>/` of the bundle; unpacked only when it is not there yet.
fn unpack(bundle: &Path, zip: &str) -> Result<PathBuf, QErr> {
    unpack_max(bundle, zip, MAX_UNPACKED)
}

fn unpack_max(bundle: &Path, zip: &str, max: u64) -> Result<PathBuf, QErr> {
    let stem = zip.trim_end_matches(".zip");
    let folder = bundle.join("plugins").join(stem);
    if folder.is_dir() {
        return Ok(folder);
    }
    let tmp = bundle.join("plugins").join(format!("{stem}.tmp"));
    let _ = std::fs::remove_dir_all(&tmp);
    let mut archive = zipx::Archive::open(&bundle.join(zip))?;
    // the sizes that `check_zip` added up are what the zip says about itself; this counts what comes out
    let mut left = max;
    for name in archive.names().iter().filter(|n| !n.ends_with('/')) {
        let data = archive.read_max(name, left).inspect_err(|_| drop(std::fs::remove_dir_all(&tmp)))?;
        left = left.saturating_sub(data.len() as u64);
        let to = name.split('/').fold(tmp.clone(), |p, part| p.join(part));
        if let Some(d) = to.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(&to, data)?;
    }
    std::fs::rename(tmp.join(stem), &folder)?;
    let _ = std::fs::remove_dir_all(&tmp);
    out::line(&format!("  unpacked {zip} -> plugins/{stem}/"));
    Ok(folder)
}

/// relative path → SHA-256 of `skills/<skill>/` as MANIFEST.json lists it.
fn skill_files(plugin: &Path, skill: &str) -> Result<Hashes, QErr> {
    let data = pyjson::load_file(&plugin.join("MANIFEST.json"))?;
    let pre = format!("skills/{skill}/");
    let files = data.get("files").and_then(Value::as_object);
    let row = |(k, v): (&String, &Value)| Some((k.strip_prefix(&pre)?.to_owned(), v.get("sha256")?.as_str()?.to_owned()));
    Ok(files.into_iter().flatten().filter_map(row).collect())
}

fn folder_files(folder: &Path) -> Result<Hashes, QErr> {
    let mut l = Vec::new();
    qfs::walk(folder, &mut |w| l.extend(w.files.iter().map(|f| w.dir.join(f))));
    let row = |p: PathBuf| -> Result<(String, String), QErr> {
        let rel = p.strip_prefix(folder).map(qfs::as_posix).unwrap_or_default();
        Ok((rel, sha256_hex(&qfs::read_bytes(&p)?)))
    };
    l.into_iter().map(row).collect()
}

/// SKILL.md with the front matter name set to the folder name.
fn renamed(md: &Path, folder: &str) -> Result<Vec<u8>, QErr> {
    let text = String::from_utf8(qfs::read_bytes(md)?).map_err(|_| QErr::failed("SKILL.md is not UTF-8"))?;
    let new = NAME_LINE.get().map(|re| re.sub_fn(&text, 1, |m| format!("{}{folder}{}", m.group_str(1), m.group_str(3))));
    Ok(new.unwrap_or(text).into_bytes())
}

/// q-write: copy or remove its skill folders. Exit code.
fn copy_skills(plugin: &Path, target: &Path, apply: bool, uninstall: bool) -> Result<i32, QErr> {
    let mut code = 0;
    for (skill, folder) in COPY_SKILLS {
        let mut want = skill_files(plugin, skill)?;
        let src = plugin.join("skills").join(skill);
        if folder_files(&src)? != want {
            let dir = plugin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            out::line(&format!("  STOP {COPY}: the unpacked skills/{skill}/ differs from MANIFEST.json"));
            out::line(&format!("  Delete the folder plugins/{dir}/ of this bundle, then run again."));
            return Ok(2);
        }
        let md = renamed(&src.join("SKILL.md"), folder)?;
        want.insert("SKILL.md".into(), sha256_hex(&md));
        let dest = target.join(".claude").join("skills").join(folder);
        let rel = format!(".claude/skills/{folder}/");
        let exists = dest.symlink_metadata().is_ok();
        let same = exists && dest.is_dir() && !qfs::is_link(&dest) && folder_files(&dest)? == want;
        let n = want.len();
        let line = match (uninstall, exists, same) {
            (true, false, _) => format!("{rel}: not installed"),
            (true, _, false) => format!("KEPT {rel}: its files differ from the plugin files (changed or added by you)"),
            (true, ..) if apply => {
                std::fs::remove_dir_all(&dest)?;
                format!("removed {rel} ({n} files)")
            }
            (true, ..) => format!("would remove {rel} ({n} files)"),
            (false, _, true) => format!("{rel}: already installed, same files"),
            (false, true, _) => {
                code = 2;
                format!("STOP {rel}: already there with other files; rename or remove it, then run again")
            }
            _ if apply => {
                qfs::copy_tree(&src, &dest, false)?;
                std::fs::write(dest.join("SKILL.md"), &md)?;
                format!("copied {rel} ({n} files)")
            }
            _ => format!("would copy {rel} ({n} files)"),
        };
        out::line(&format!("  {line}"));
    }
    Ok(code)
}

fn run_installer(name: &str, bundle: &Path, target: &Path, g: &Given) -> i32 {
    let show = |p: &Path| p.to_string_lossy().into_owned();
    let mut args = vec!["--source".to_owned(), show(bundle), "--target".to_owned(), show(target)];
    let mut flag = |on: bool, f: &str| args.extend(on.then(|| f.to_owned()));
    flag(!g.uninstall && name == "q-flow", "--folder");
    flag(g.uninstall, "--uninstall");
    flag(g.apply, "--apply");
    args.extend(g.rest.iter().cloned());
    finish(match name {
        "q-kb" => crate::kb::main(&args),
        "q-flow" => crate::flow::main(&args),
        _ => crate::design::main(&args),
    })
}

/// `q setup all …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    if argv.iter().any(|a| a == "-h" || a == "--help") {
        out::line(USAGE);
        return Ok(0);
    }
    // hidden: --bundle DIR, the bundle folder when this q does not sit in it
    let (dir, argv) = match argv {
        [flag, dir, rest @ ..] if flag == "--bundle" => (Some(dir.as_str()), rest),
        _ => (None, argv),
    };
    let bundle = bundle_dir(dir)?;
    let zips = bundle_zips(&bundle)?;
    let g = match parse(argv, &zips) {
        Ok(g) => g,
        Err(msg) => {
            out::line(&format!("install-all: {msg}"));
            out::line(USAGE);
            return Ok(2);
        }
    };
    let zip_of = |n: &str| zips.get(n).cloned().unwrap_or_default();
    if g.list {
        g.chosen.iter().for_each(|n| out::line(&format!("{n:<14} {}", zip_of(n).0)));
        return Ok(0);
    }
    let target = qfs::abspath(Path::new(&g.target));
    if !target.is_dir() {
        out::line(&format!("install-all: the project folder does not exist: {}", target.display()));
        return Ok(2);
    }
    // the installers take the copy of q and the version from q-core
    let mut needed: Vec<&str> = g.chosen.iter().map(String::as_str).collect();
    if zips.contains_key(CORE) {
        needed.push(CORE);
    }
    let bad: Vec<String> = needed
        .iter()
        .filter_map(|n| {
            let (zip, sha) = zip_of(n);
            check_zip(&bundle, n, &zip, &sha)
        })
        .collect();
    if !bad.is_empty() {
        bad.iter().for_each(|p| out::line(&format!("STOP: {p}")));
        out::line("install-all: stopped before anything was unpacked or written");
        return Ok(2);
    }
    let mut steps = g.chosen.clone();
    if g.uninstall {
        steps.reverse();
    }
    let what = if g.uninstall { "remove" } else { "install" };
    let dry = if g.apply { "" } else { " (dry run, nothing written)" };
    out::line(&format!("install-all: {what}{dry} {} -> {}", steps.join(", "), target.display()));
    let left = ordered(zips.keys().filter(|n| !has_installer(n)));
    if !left.is_empty() {
        let l = left.join(", ");
        out::line(&format!("  Not here: {l} (no folder installer; use them as Claude Code plugins)"));
    }
    if zips.contains_key(CORE) {
        unpack(&bundle, &zip_of(CORE).0)?;
    }
    let mut done: Vec<String> = Vec::new();
    for name in &steps {
        out::line(&format!("== {name}"));
        let folder = unpack(&bundle, &zip_of(name).0)?;
        let code = if name == COPY {
            copy_skills(&folder, &target, g.apply, g.uninstall)?
        } else {
            run_installer(name, &bundle, &target, &g)
        };
        if code != 0 {
            let before = if done.is_empty() { "none".to_owned() } else { done.join(", ") };
            let dir = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            out::line(&format!("install-all: {name} ended with exit code {code}; stopped here. Done before it: {before}"));
            out::line(&format!(
                "  If it reported a file that differs from MANIFEST.json: delete the folder plugins/{dir}/ of this \
                 bundle, then run again."
            ));
            return Ok(if code == 1 { 1 } else { 2 });
        }
        done.push(name.clone());
    }
    if !g.apply {
        out::line("install-all: dry run only. Read the plans above, then run the same command with --apply.");
    } else if !g.uninstall {
        out::line("install-all: done. The project has its own copy of q (.claude/qkit/bin/); the bundle is not needed to run it.");
        out::line("  The hooks also need bash (Git for Windows). Open Claude Code again in the project.");
    } else {
        out::line("install-all: removed. What each plugin keeps is listed above (\"Kept\" lines).");
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpack_counts_the_bytes_of_all_members() {
        let dir = qfs::temp_dir("qsetup-unpack-").unwrap();
        let member = |n: &str| zipx::Member { name: format!("a-v1/{n}"), data: vec![0; 600], deflate: true, mode: None };
        zipx::write(&dir.join("a-v1.zip"), &[member("x"), member("y")]).unwrap();
        assert!(unpack_max(&dir, "a-v1.zip", 1199).unwrap_err().msg.contains("larger than the 599 bytes left"));
        assert!(!dir.join("plugins/a-v1").exists() && !dir.join("plugins/a-v1.tmp").exists());
        assert!(unpack_max(&dir, "a-v1.zip", 1200).unwrap().join("y").is_file());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
