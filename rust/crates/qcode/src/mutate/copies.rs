//! Copies of a project for `q code mutate`. The one rule: nothing in the project itself is written. So links are made
//! to lead into the copy, what holds the path of the project stays out, and every write is checked against the copy.

use qlib::fs;
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Names that no copy needs. `.git` is a folder, or in a worktree a file with the path of the real repository.
const LEAVE: [&str; 9] =
    [".git", "__pycache__", ".pytest_cache", ".mypy_cache", ".ruff_cache", ".tox", ".hg", ".svn", ".qkb"];
/// The start of the name of a copy; the folder that holds the logs has it too.
pub const PREFIX: &str = "q-mutate-";
/// Files that a build tool leaves in its folder, with the full path of the project inside.
const BUILT: [&str; 2] = ["CMakeCache.txt", "meson-private"];

/// What becomes of a folder of the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    Copied,
    /// Installed packages: the copy points to the ones of the project.
    Linked,
    /// Caches, and folders named with `--skip`.
    Left,
    /// A build folder that writes to the real project.
    Built,
}

/// `top` = the folder stands directly in the project folder: only there `--skip` counts.
pub fn fate(parent: &Path, name: &str, top: bool, skip: &[String]) -> Fate {
    let at = parent.join(name);
    if LEAVE.contains(&name)
        || name.starts_with(PREFIX)
        || top && skip.iter().any(|s| s.trim_end_matches(['/', '\\']) == name)
    {
        return Fate::Left;
    }
    if name == "target" && parent.join("Cargo.toml").is_file() {
        return Fate::Left;
    }
    if name == "node_modules" || at.join("pyvenv.cfg").is_file() {
        return Fate::Linked;
    }
    if built(&at) { Fate::Built } else { Fate::Copied }
}

/// Does a build tool keep this folder, with the path of the project in it?
pub fn built(dir: &Path) -> bool {
    BUILT.iter().any(|f| dir.join(f).exists())
}

/// The first folder on the way to `rel` that is not copied. Such a file is never changed.
pub fn not_copied(root: &Path, rel: &str, skip: &[String]) -> Option<(String, Fate)> {
    let mut at = PathBuf::new();
    let folders = rel.rsplit_once('/')?.0;
    folders.split('/').enumerate().find_map(|(i, name)| {
        let fate = fate(&root.join(&at), name, i == 0, skip);
        at.push(name);
        (fate != Fate::Copied).then(|| (fs::as_posix(&at), fate))
    })
}

/// The path of a file below `base`, without links: the same path in a copy is never a link back into the project.
pub fn below(base: &Path, path: &Path) -> Option<String> {
    let real = fs::realpath(path);
    real.is_file().then(|| real.strip_prefix(base).ok().map(fs::as_posix)).flatten()
}

/// A link; without the right to make one (Windows) the caller copies.
fn link(to: &Path, at: &Path, folder: bool) -> bool {
    #[cfg(unix)]
    {
        let _ = folder;
        std::os::unix::fs::symlink(to, at).is_ok()
    }
    #[cfg(windows)]
    {
        folder && std::os::windows::fs::symlink_dir(to, at).is_ok()
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (to, at, folder);
        false
    }
}

/// Does a relative link that stands `depth` folders below the project folder stay inside on its way?
fn stays_inside(target: &Path, depth: usize) -> bool {
    let mut depth = i64::try_from(depth).unwrap_or(0);
    target.components().all(|c| {
        match c {
            Component::ParentDir => depth -= 1,
            Component::Normal(_) => depth += 1,
            _ => {}
        }
        depth >= 0
    })
}

/// The error of a file says which file.
fn at_file(path: &Path) -> impl Fn(std::io::Error) -> std::io::Error {
    move |e| std::io::Error::new(e.kind(), format!("{}: {e}", path.display()))
}

pub struct Copier<'a> {
    /// The project folder as it was given (absolute), and without links.
    given: PathBuf,
    real: PathBuf,
    skip: &'a [String],
    /// Bytes that may still be copied.
    left: u64,
    /// Build folders that stayed out.
    pub built: Vec<String>,
}

impl<'a> Copier<'a> {
    pub fn new(root: &Path, skip: &'a [String], max: u64) -> Self {
        Copier { given: fs::abspath(root), real: fs::realpath(root), skip, left: max, built: Vec::new() }
    }

    /// Copy the project into `dst`. `Ok(false)` = too large.
    pub fn copy(&mut self, dst: &Path) -> std::io::Result<bool> {
        let real = self.real.clone();
        self.folder(&real, dst, dst, 0)
    }

    /// Where a link of the project has to lead in the copy: what it finds inside the project, it finds inside the copy.
    fn aim(&self, from: &Path, to: &Path, depth: usize) -> PathBuf {
        let Ok(target) = std::fs::read_link(from) else { return from.to_path_buf() };
        let inside = |p: &Path| {
            [&self.given, &self.real].into_iter().find_map(|r| p.strip_prefix(r).ok()).map(|rest| to.join(rest))
        };
        if target.is_absolute() {
            if let Some(path) = inside(&target) {
                return path;
            }
        } else if stays_inside(&target, depth) {
            return target;
        }
        // it leaves the project; `realpath` of a link without a target ends at the target too
        let real = fs::realpath(from);
        inside(&real).unwrap_or(real)
    }

    fn folder(&mut self, src: &Path, dst: &Path, to: &Path, depth: usize) -> std::io::Result<bool> {
        std::fs::create_dir_all(dst).map_err(at_file(dst))?;
        for entry in std::fs::read_dir(src).map_err(at_file(src))? {
            let entry = entry?;
            let (from, name) = (entry.path(), entry.file_name());
            let (at, name) = (dst.join(&name), name.to_string_lossy().into_owned());
            if name == ".git" {
                continue;
            }
            let (folder, linked) = (from.is_dir(), entry.file_type()?.is_symlink());
            if folder {
                match fate(src, &name, depth == 0, self.skip) {
                    Fate::Left => continue,
                    Fate::Built => {
                        self.built.push(from.strip_prefix(&self.real).map(fs::as_posix).unwrap_or(name));
                        continue;
                    }
                    Fate::Linked if link(&fs::realpath(&from), &at, true) => continue,
                    Fate::Linked | Fate::Copied => {}
                }
            }
            if linked && link(&self.aim(&from, to, depth), &at, folder) || linked && !from.exists() {
                continue;
            }
            // no right to make links: a link to a folder above itself has no end
            if linked && folder && from.starts_with(fs::realpath(&from)) {
                continue;
            }
            if folder {
                if !self.folder(&from, &at, to, depth + 1)? {
                    return Ok(false);
                }
            } else if from.is_file() {
                let info = std::fs::metadata(&from)?;
                if info.len() > self.left {
                    return Ok(false);
                }
                self.left -= info.len();
                std::fs::copy(&from, &at).map_err(at_file(&from))?;
                writable(&at)?;
            }
        }
        Ok(true)
    }
}

/// The mode is copied along: a file that is read-only in the project can be changed and removed in the copy.
fn writable(file: &Path) -> std::io::Result<()> {
    let mut rights = std::fs::metadata(file)?.permissions();
    if !rights.readonly() {
        return Ok(());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        rights.set_mode(rights.mode() | 0o200);
    }
    #[cfg(not(unix))]
    #[allow(clippy::permissions_set_readonly_false)] // the warning is about Unix, and this line is not for it
    rights.set_readonly(false);
    std::fs::set_permissions(file, rights)
}

/// Write a file of a copy; `copy` is its path without links, as it was when the copy was made. A path that leads out of
/// the copy is an error, whatever the reason: also when a test has put a link in place of the whole copy.
/// `later`: seconds that make this version newer than the one before; Python tells a compiled file by the whole second
/// and the size of its source.
pub fn write_in(copy: &Path, rel: &str, body: &str, later: Option<u64>) -> std::io::Result<()> {
    let file = copy.join(rel);
    if !fs::realpath(&file).starts_with(copy) {
        return Err(std::io::Error::other(format!("{rel} leads out of the copy, nothing was written")));
    }
    let write = || {
        std::fs::write(&file, body)?;
        let Some(later) = later else { return Ok(()) };
        std::fs::File::options().write(true).open(&file)?.set_modified(SystemTime::now() + Duration::from_secs(later))
    };
    write().map_err(at_file(&file))
}

/// Folders of tools that build again only what has changed: without them each run would take as long as the first.
const KEPT: [&str; 7] = ["target", "obj", ".build", ".gradle", ".zig-cache", "zig-cache", ".cache"];

/// The files of a copy, without links, caches and build folders.
pub fn files(copy: &Path) -> BTreeSet<PathBuf> {
    let (mut out, mut open) = (BTreeSet::new(), vec![copy.to_path_buf()]);
    while let Some(dir) = open.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
            match entry.file_type() {
                // Cargo writes its lock file when there is none, and looks up every version again
                Ok(t) if t.is_file() => drop((name != "Cargo.lock").then(|| out.insert(path))),
                Ok(t) if t.is_dir() && !KEPT.contains(&name.as_str()) && fate(&dir, &name, false, &[]) == Fate::Copied => {
                    open.push(path);
                }
                _ => {}
            }
        }
    }
    out
}

/// Remove the files that runs have left in a copy. `false`: there was none.
pub fn tidy(copy: &Path, own: &BTreeSet<PathBuf>) -> bool {
    files(copy).difference(own).filter(|f| std::fs::remove_file(f).is_ok()).count() > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Lab;

    fn copied(lab: &Lab, skip: &[&str]) -> (Lab, Vec<String>) {
        let to = Lab::new(&[]);
        let skip: Vec<String> = skip.iter().map(|s| (*s).to_owned()).collect();
        let mut c = Copier::new(lab.path(), &skip, 10_000);
        assert!(c.copy(to.path()).unwrap());
        (to, c.built)
    }

    #[test]
    fn leaves_out_what_no_test_needs() {
        let lab = Lab::new(&[
            ("a.py", "x"),
            (".git/HEAD", "x"),
            ("target/x", "x"),
            ("Cargo.toml", ""),
            ("data/big", "x"),
            ("s/data/y", "x"),
            ("s/target/y", "x"),
            ("tmp/q-mutate-0/a.py", "x"),
            ("tmp/keep", "x"),
            ("build/CMakeCache.txt", ""),
            ("build/x.o", "x"),
        ]);
        let (to, built) = copied(&lab, &["data/"]);
        let has = |p: &str| to.path().join(p).exists();
        assert!(has("a.py") && has("Cargo.toml") && has("s/target/y") && has("s/data/y") && has("tmp/keep"));
        assert!(!has(".git") && !has("target") && !has("data") && !has("build") && !has("tmp/q-mutate-0"));
        assert_eq!(built, ["build"]);
        assert!(!Copier::new(lab.path(), &[], 1).copy(Lab::new(&[]).path()).unwrap(), "too large");
    }

    /// In a worktree and in a submodule `.git` is a file that names the real repository.
    #[test]
    fn the_file_of_a_worktree_stays_out() {
        let lab = Lab::new(&[
            (".git", "gitdir: /x/.git/worktrees/a"),
            ("sub/.git", "gitdir: ../.git/modules/sub"),
            ("sub/a.py", ""),
        ]);
        let (to, _) = copied(&lab, &[]);
        assert!(
            !to.path().join(".git").exists()
                && !to.path().join("sub/.git").exists()
                && to.path().join("sub/a.py").exists()
        );
    }

    #[test]
    fn a_file_in_a_folder_that_is_not_copied_has_a_reason() {
        let lab = Lab::new(&[
            ("node_modules/dep/index.js", ""),
            ("env/pyvenv.cfg", ""),
            ("env/lib/a.py", ""),
            ("venv/manager.py", ""),
            ("p/.tox/a.py", ""),
            ("lib/a.py", ""),
            ("out/CMakeCache.txt", ""),
            ("out/a.c", ""),
        ]);
        let why = |rel: &str| not_copied(lab.path(), rel, &["lib".to_owned()]);
        assert_eq!(why("node_modules/dep/index.js"), Some(("node_modules".to_owned(), Fate::Linked)));
        assert_eq!(why("env/lib/a.py"), Some(("env".to_owned(), Fate::Linked)));
        assert_eq!(why("venv/manager.py"), None, "a folder of the project that only has the name");
        assert_eq!(why("p/.tox/a.py"), Some(("p/.tox".to_owned(), Fate::Left)));
        assert_eq!(why("lib/a.py"), Some(("lib".to_owned(), Fate::Left)));
        assert_eq!(why("p/lib/a.py"), None);
        assert_eq!(why("out/a.c"), Some(("out".to_owned(), Fate::Built)));
        assert_eq!(why("a.py"), None);
    }

    #[test]
    fn relative_links_that_leave_on_their_way() {
        for (target, depth, inside) in
            [("a", 0, true), ("../a", 0, false), ("../a", 1, true), ("../../p/a", 1, false), ("a/../../b", 0, false)]
        {
            assert_eq!(stays_inside(Path::new(target), depth), inside, "{target} {depth}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn links_lead_into_the_copy() {
        use std::os::unix::fs::symlink;
        let away = Lab::new(&[("shared.txt", "s")]);
        let lab = Lab::new(&[("real/price.py", "x"), ("out/run.txt", "x"), ("d/keep", "")]);
        let at = |p: &str| lab.path().join(p);
        symlink(at("out"), at("logs")).unwrap();
        symlink("real", at("lib")).unwrap();
        symlink("../real", at("d/up")).unwrap();
        symlink(Path::new("..").join(lab.path().file_name().unwrap()).join("real"), at("round")).unwrap();
        symlink(away.path().join("shared.txt"), at("shared")).unwrap();
        symlink("nowhere", at("dangling")).unwrap();
        symlink("..", at("d/loop")).unwrap();
        let (to, _) = copied(&lab, &[]);
        let copy = fs::realpath(to.path());
        for p in ["logs/run.txt", "lib/price.py", "d/up/price.py", "round/price.py", "d/loop/real/price.py"] {
            assert!(fs::realpath(&copy.join(p)).starts_with(&copy) && copy.join(p).is_file(), "{p}");
        }
        assert_eq!(std::fs::read_to_string(copy.join("shared")).unwrap(), "s");
        assert!(fs::is_link(&copy.join("dangling")));
        assert_eq!(below(&fs::realpath(lab.path()), &at("lib/price.py")).as_deref(), Some("real/price.py"));
        assert_eq!(below(&fs::realpath(lab.path()), &away.path().join("shared.txt")), None);
    }

    #[cfg(unix)]
    #[test]
    fn nothing_is_written_through_a_link() {
        let lab = Lab::new(&[("node_modules/dep/index.js", "real"), ("ro.py", "x")]);
        std::fs::set_permissions(lab.path().join("ro.py"), std::os::unix::fs::PermissionsExt::from_mode(0o444))
            .unwrap();
        let (to, _) = copied(&lab, &[]);
        assert!(fs::is_link(&to.path().join("node_modules")));
        let to_real = fs::realpath(to.path());
        assert!(write_in(&to_real, "node_modules/dep/index.js", "broken", None).is_err());
        assert!(write_in(&to_real, "../x.py", "broken", None).is_err());
        assert_eq!(std::fs::read_to_string(lab.path().join("node_modules/dep/index.js")).unwrap(), "real");
        write_in(&to_real, "ro.py", "y", Some(3)).unwrap();
        assert!(!std::fs::metadata(to.path().join("ro.py")).unwrap().permissions().readonly());
        assert!(std::fs::metadata(lab.path().join("ro.py")).unwrap().permissions().readonly());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_place_of_the_copy_is_not_followed() {
        let (away, temp) = (Lab::new(&[("price.py", "real")]), Lab::new(&[("copy/price.py", "x")]));
        let copy = fs::realpath(&temp.path().join("copy"));
        std::fs::remove_dir_all(&copy).unwrap();
        std::os::unix::fs::symlink(away.path(), &copy).unwrap();
        assert!(write_in(&copy, "price.py", "broken", None).is_err());
        assert_eq!(std::fs::read_to_string(away.path().join("price.py")).unwrap(), "real");
    }

    #[test]
    fn what_a_run_leaves_is_removed() {
        let lab = Lab::new(&[("a.py", "")]);
        let own = files(lab.path());
        assert!(!tidy(lab.path(), &own));
        for f in ["out/x.txt", "a.log", "target/a.o", "build/CMakeCache.txt", "build/a.o", "__pycache__/a.pyc"] {
            lab.write(f, "x");
        }
        assert!(tidy(lab.path(), &own));
        let has = |p: &str| lab.path().join(p).exists();
        assert!(has("a.py") && has("target/a.o") && has("build/a.o") && has("__pycache__/a.pyc"));
        assert!(!has("out/x.txt") && !has("a.log"));
    }
}
