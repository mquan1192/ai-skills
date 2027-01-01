//! Files and paths with Python's behaviour. Source: `open`, `pathlib`,
//! `os.path`, `shutil`, `tempfile`.

use crate::err::QErr;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

/// `open(path, "rb").read()`.
pub fn read_bytes(path: &Path) -> Result<Vec<u8>, QErr> {
    Ok(fs::read(path)?)
}

/// Strict UTF-8 decode; the error says `UnicodeDecodeError` (a `ValueError` in Python).
pub fn decode(b: Vec<u8>) -> Result<String, QErr> {
    String::from_utf8(b).map_err(|e| QErr::failed(format!("UnicodeDecodeError: {e}")))
}

/// Universal newlines: `\r\n` and a lone `\r` become `\n`.
pub fn universal_newlines(s: &str) -> String {
    if !s.contains('\r') {
        return s.to_owned();
    }
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// `open(path, encoding="utf-8").read()` / `Path.read_text(encoding="utf-8")`: strict UTF-8, universal
/// newlines, a BOM kept as U+FEFF.
pub fn read_text(path: &Path) -> Result<String, QErr> {
    Ok(universal_newlines(&decode(read_bytes(path)?)?))
}

/// Same with `encoding="utf-8-sig"`: a leading BOM dropped.
pub fn read_text_sig(path: &Path) -> Result<String, QErr> {
    let s = read_text(path)?;
    Ok(s.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(s))
}

/// `open(path, "wb").write(b)`.
pub fn write_bytes(path: &Path, b: &[u8]) -> Result<(), QErr> {
    Ok(fs::write(path, b)?)
}

/// `open(path, "w", encoding="utf-8", newline="\n").write(s)`: bytes as they are.
pub fn write_text_lf(path: &Path, s: &str) -> Result<(), QErr> {
    write_bytes(path, s.as_bytes())
}

/// Text as Python's text layer writes it without `newline=`: `\n` → `\r\n` on Windows, as is elsewhere.
pub fn native_eol(s: &str) -> String {
    if cfg!(windows) { s.replace('\n', "\r\n") } else { s.to_owned() }
}

/// `open(path, "w", encoding="utf-8").write(s)`.
pub fn write_text_native(path: &Path, s: &str) -> Result<(), QErr> {
    write_bytes(path, native_eol(s).as_bytes())
}

/// `open(path, "ab").write(b)`.
pub fn append_bytes(path: &Path, b: &[u8]) -> Result<(), QErr> {
    let mut f = fs::OpenOptions::new().create(true).append(true).open(path)?;
    f.write_all(b)?;
    Ok(())
}

/// `open(path, "a", encoding="utf-8").write(s)`.
pub fn append_text_native(path: &Path, s: &str) -> Result<(), QErr> {
    append_bytes(path, native_eol(s).as_bytes())
}

/// `open(path, "a", encoding="utf-8", newline="\n").write(s)`.
pub fn append_text_lf(path: &Path, s: &str) -> Result<(), QErr> {
    append_bytes(path, s.as_bytes())
}

/// `tempfile.mkstemp(prefix=…, dir=folder)` + write + `os.replace`. The temporary file is
/// `<prefix><8 hex>` in the same folder and is removed on any error. On POSIX it is created with mode 0o600, as
/// `mkstemp` does, so the file at `path` ends up private whatever it was before. No fsync, as in Python: a caller
/// that must survive a power cut (the installer) syncs the file itself.
pub fn atomic_write_with(path: &Path, data: &[u8], prefix: &str) -> Result<(), QErr> {
    atomic_replace(path, data, prefix, None)
}

/// Like `atomic_write`, but a file that others may read stays readable for them: the permissions of `path` are kept.
pub fn atomic_rewrite(path: &Path, data: &[u8]) -> Result<(), QErr> {
    let mode = fs::metadata(path)?.permissions();
    atomic_replace(path, data, ".tmp-", Some(mode))
}

fn atomic_replace(path: &Path, data: &[u8], prefix: &str, mode: Option<fs::Permissions>) -> Result<(), QErr> {
    let folder = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut tmp = None;
    for _ in 0..16 {
        let cand = folder.join(format!("{prefix}{}", crate::rand::token_hex(4)?));
        match opts.open(&cand) {
            Ok(mut f) => {
                let mut r = f.write_all(data);
                drop(f);
                if let (Ok(()), Some(m)) = (&r, mode) {
                    r = fs::set_permissions(&cand, m);
                }
                if let Err(e) = r {
                    let _ = fs::remove_file(&cand);
                    return Err(e.into());
                }
                tmp = Some(cand);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    let tmp = tmp.ok_or_else(|| QErr::failed("cannot create a temporary file"))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        QErr::from(e)
    })
}

/// `atomic_write_with(path, data, ".tmp-")` (the prefix of the tree's `mkstemp` sites).
pub fn atomic_write(path: &Path, data: &[u8]) -> Result<(), QErr> {
    atomic_write_with(path, data, ".tmp-")
}

/// One folder of `os.walk`: the folder, its sub-folder names (prune by removing), its file names.
pub struct WalkDir<'a> {
    pub dir: &'a Path,
    pub dirs: &'a mut Vec<String>,
    pub files: &'a [String],
}

/// `os.walk(top)` (top-down, OS order, errors ignored, links to folders listed but not entered).
/// The callback may remove names from `dirs` to prune, as Python code does with `dirnames[:] = …`.
pub fn walk<F: FnMut(WalkDir<'_>)>(top: &Path, f: &mut F) {
    let Ok(rd) = fs::read_dir(top) else { return };
    let mut dirs = Vec::new();
    let mut links = Vec::new();
    let mut files = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let p = e.path();
        if p.is_dir() {
            if e.file_type().is_ok_and(|t| t.is_symlink()) {
                links.push(name.clone());
            }
            dirs.push(name);
        } else {
            files.push(name);
        }
    }
    f(WalkDir { dir: top, dirs: &mut dirs, files: &files });
    for d in dirs {
        if !links.contains(&d) {
            walk(&top.join(&d), f);
        }
    }
}

/// The first `start`, `start/..`, … that holds `name`; `None` at the root.
pub fn find_up(start: &Path, name: &str) -> Option<PathBuf> {
    let mut cur = Some(start);
    while let Some(d) = cur {
        if d.join(name).exists() {
            return Some(d.to_path_buf());
        }
        cur = d.parent();
    }
    None
}

/// Split a Windows path into (drive or UNC prefix, rest). Posix: ("", path).
fn split_prefix(p: &str) -> (String, String) {
    if !cfg!(windows) {
        return (String::new(), p.to_owned());
    }
    let b = p.as_bytes();
    if b.len() >= 2 && b.get(1) == Some(&b':') && b.first().is_some_and(u8::is_ascii_alphabetic) {
        return (p.get(..2).unwrap_or("").to_owned(), p.get(2..).unwrap_or("").to_owned());
    }
    if p.starts_with("\\\\") {
        // a network path: server, then share
        let parts: Vec<&str> = p.get(2..).unwrap_or("").splitn(3, '\\').collect();
        if parts.len() >= 2 {
            let pre = format!("\\\\{}\\{}", parts.first().unwrap_or(&""), parts.get(1).unwrap_or(&""));
            let rest = parts.get(2).map(|r| format!("\\{r}")).unwrap_or_default();
            return (pre, rest);
        }
    }
    (String::new(), p.to_owned())
}

/// `os.path.normpath` (Windows: `/` → `\`).
pub fn normpath(p: &str) -> String {
    let sep = if cfg!(windows) { '\\' } else { '/' };
    let p = if cfg!(windows) { p.replace('/', "\\") } else { p.to_owned() };
    if p.is_empty() {
        return ".".into();
    }
    let (prefix, rest) = split_prefix(&p);
    let rooted = rest.starts_with(sep);
    // Posix keeps exactly two leading slashes.
    let lead = if !cfg!(windows) && rest.starts_with("//") && !rest.starts_with("///") { "//" } else if rooted { if cfg!(windows) { "\\" } else { "/" } } else { "" };
    let mut parts: Vec<&str> = Vec::new();
    for c in rest.split(sep) {
        match c {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|l| *l != "..") {
                    parts.pop();
                } else if !rooted {
                    parts.push("..");
                }
            }
            c => parts.push(c),
        }
    }
    let body = parts.join(if cfg!(windows) { "\\" } else { "/" });
    let out = format!("{prefix}{lead}{body}");
    if out.is_empty() { ".".into() } else { out }
}

/// `os.path.abspath`: joined with the current folder and normalised; links are not resolved and no `\\?\` is
/// added. Never `fs::canonicalize` for this.
pub fn abspath(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    let full = if p.is_absolute() {
        s.into_owned()
    } else {
        let cwd = std::env::current_dir().unwrap_or_default();
        if cfg!(windows) && (s.starts_with('\\') || s.starts_with('/')) {
            // rooted on the current drive
            let (drive, _) = split_prefix(&cwd.to_string_lossy());
            format!("{drive}{s}")
        } else {
            cwd.join(p).to_string_lossy().into_owned()
        }
    };
    PathBuf::from(normpath(&full))
}

/// `os.path.realpath`: links resolved where the path exists, the rest appended; no `\\?\` prefix.
pub fn realpath(p: &Path) -> PathBuf {
    let abs = abspath(p);
    let mut existing = abs.clone();
    let mut tail: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(c) = fs::canonicalize(&existing) {
            let mut out = strip_verbatim(&c);
            for t in tail.iter().rev() {
                out.push(t);
            }
            return PathBuf::from(normpath(&out.to_string_lossy()));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(par), Some(name)) => {
                tail.push(name.to_owned());
                existing = par.to_path_buf();
            }
            _ => return abs,
        }
    }
}

fn strip_verbatim(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(r) = s.strip_prefix("\\\\?\\UNC\\") {
        PathBuf::from(format!("\\\\{r}"))
    } else if let Some(r) = s.strip_prefix("\\\\?\\") {
        PathBuf::from(r)
    } else {
        p.to_path_buf()
    }
}

/// `os.path.normcase`: lower case and `\` on Windows; unchanged elsewhere.
pub fn normcase(p: &str) -> String {
    if cfg!(windows) { p.replace('/', "\\").to_lowercase() } else { p.to_owned() }
}

/// `os.path.relpath(path, start)`; `Err` where Python raises `ValueError` (other drive).
pub fn relpath(path: &Path, start: &Path) -> Result<String, QErr> {
    let a = abspath(path).to_string_lossy().into_owned();
    let b = abspath(start).to_string_lossy().into_owned();
    let (pa, ra) = split_prefix(&a);
    let (pb, rb) = split_prefix(&b);
    if normcase(&pa) != normcase(&pb) {
        return Err(QErr::failed(format!("path is on mount '{pa}', start on mount '{pb}'")));
    }
    let sep = if cfg!(windows) { '\\' } else { '/' };
    let xa: Vec<&str> = ra.split(sep).filter(|c| !c.is_empty()).collect();
    let xb: Vec<&str> = rb.split(sep).filter(|c| !c.is_empty()).collect();
    let common = xa.iter().zip(xb.iter()).take_while(|(x, y)| normcase(x) == normcase(y)).count();
    let mut parts: Vec<&str> = vec![".."; xb.len().saturating_sub(common)];
    parts.extend(xa.iter().skip(common));
    if parts.is_empty() {
        return Ok(".".into());
    }
    Ok(parts.join(if cfg!(windows) { "\\" } else { "/" }))
}

/// `PurePath.as_posix()`: `\` → `/` on Windows.
pub fn as_posix(p: &Path) -> String {
    let s = p.to_string_lossy();
    if cfg!(windows) { s.replace('\\', "/") } else { s.into_owned() }
}

/// `shutil.copytree(src, dst, dirs_exist_ok=…)` for plain files and folders (links copied as their target).
pub fn copy_tree(src: &Path, dst: &Path, dirs_exist_ok: bool) -> Result<(), QErr> {
    if dst.exists() && !dirs_exist_ok {
        return Err(QErr::failed(format!("FileExistsError: {}", dst.display())));
    }
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        if e.path().is_dir() {
            copy_tree(&e.path(), &to, true)?;
        } else {
            fs::copy(e.path(), &to)?;
        }
    }
    Ok(())
}

/// `tempfile.mkdtemp(prefix=…)`: a new folder in the system temp folder, closed to other users (POSIX); the caller
/// removes it.
pub fn temp_dir(prefix: &str) -> Result<PathBuf, QErr> {
    let base = std::env::temp_dir();
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut new = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut new, 0o700);
    for _ in 0..16 {
        let p = base.join(format!("{prefix}{}", crate::rand::token_hex(4)?));
        match new.create(&p) {
            Ok(()) => return Ok(p),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    Err(QErr::failed("cannot create a temporary folder"))
}

/// `os.path.islink` (Windows: also true for a junction, which `realpath` would resolve anyway).
pub fn is_link(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_files() -> Result<(), QErr> {
        let d = temp_dir("qlib-fs-")?;
        let p = d.join("a.txt");
        write_bytes(&p, b"\xef\xbb\xbfa\r\nb\rc\n")?;
        assert_eq!(read_text(&p)?, "\u{feff}a\nb\nc\n");
        assert_eq!(read_text_sig(&p)?, "a\nb\nc\n");
        write_text_native(&p, "x\ny")?;
        assert_eq!(read_bytes(&p)?, if cfg!(windows) { b"x\r\ny".to_vec() } else { b"x\ny".to_vec() });
        atomic_write(&p, b"z")?;
        assert_eq!(read_bytes(&p)?, b"z");
        write_bytes(&p, b"\xff")?;
        assert!(read_text(&p).is_err());
        fs::create_dir_all(d.join("s/t"))?;
        let mut seen = Vec::new();
        walk(&d, &mut |w: WalkDir<'_>| {
            seen.push(w.dir.to_path_buf());
            w.dirs.retain(|x| x != "t");
        });
        assert_eq!(seen.len(), 2); // d and d/s; d/s/t pruned
        assert_eq!(find_up(&d.join("s"), "a.txt"), Some(d.clone()));
        fs::remove_dir_all(&d)?;
        Ok(())
    }

    /// `tempfile.mkstemp` creates its file with mode 0o600, and `os.replace` keeps that mode: a state file written
    /// through `atomic_write` is private on POSIX, also when it replaces a file that was open to other users.
    #[cfg(unix)]
    #[test]
    fn atomic_write_is_private_on_posix() -> Result<(), QErr> {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).map(|m| m.permissions().mode() & 0o777);
        let d = temp_dir("qlib-fs-mode-")?;
        assert_eq!(mode(&d)?, 0o700);
        let p = d.join("state.json");
        atomic_write_with(&p, b"{}", ".state-")?;
        assert_eq!(mode(&p)?, 0o600);
        fs::set_permissions(&p, fs::Permissions::from_mode(0o644))?;
        atomic_write(&p, b"{\"a\": 1}")?;
        assert_eq!(mode(&p)?, 0o600);
        assert_eq!(read_bytes(&p)?, b"{\"a\": 1}");
        fs::remove_dir_all(&d)?;
        Ok(())
    }

    #[test]
    fn path_strings() -> Result<(), QErr> {
        if cfg!(windows) {
            assert_eq!(normpath("C:/a/./b/../c//"), "C:/a/c".replace('/', "\\"));
            assert_eq!(normpath("a/../.."), "..");
            assert_eq!(normcase("C:/A/B"), "c:/a/b".replace('/', "\\"));
            assert_eq!(relpath(Path::new(&"C:/x/y/z".replace('/', "\\")), Path::new(&"C:/x/q".replace('/', "\\")))?, "..\\y\\z");
            assert!(relpath(Path::new(&"C:/x".replace('/', "\\")), Path::new(&"D:/x".replace('/', "\\"))).is_err());
            assert_eq!(as_posix(Path::new("a\\b")), "a/b");
        } else {
            assert_eq!(normpath("/a/./b/../c//"), "/a/c");
            assert_eq!(normpath("//a"), "//a");
            assert_eq!(relpath(Path::new("/x/y/z"), Path::new("/x/q"))?, "../y/z");
        }
        assert!(abspath(Path::new("a")).is_absolute());
        assert!(!realpath(Path::new(".")).to_string_lossy().starts_with("\\\\?\\"));
        Ok(())
    }
}
