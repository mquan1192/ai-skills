//! `fnmatch` and `glob` (C-ORD-4). `*` crosses `/`; `[!x]`; `fnmatch` folds case on Windows (`normcase`),
//! `fnmatchcase` never. `glob` is the non-recursive form, the only one in the tree (6 files; `**` = `*`).

use std::path::{Path, PathBuf};

/// `fnmatch.translate(pat)` for the `regex` crate: anchored, `.` matches newlines.
pub fn translate(pat: &str) -> String {
    let cs: Vec<char> = pat.chars().collect();
    let mut out = String::from("(?s)\\A(?:");
    let mut i = 0;
    while let Some(&c) = cs.get(i) {
        i += 1;
        match c {
            '*' => {
                while cs.get(i) == Some(&'*') {
                    i += 1;
                }
                out.push_str(".*");
            }
            '?' => out.push('.'),
            '[' => {
                let mut j = i;
                if cs.get(j) == Some(&'!') {
                    j += 1;
                }
                if cs.get(j) == Some(&']') {
                    j += 1;
                }
                while cs.get(j).is_some_and(|c| *c != ']') {
                    j += 1;
                }
                if j >= cs.len() {
                    out.push_str("\\[");
                    continue;
                }
                let stuff: Vec<char> = cs.get(i..j).map(<[char]>::to_vec).unwrap_or_default();
                i = j + 1;
                out.push('[');
                for (k, ch) in stuff.iter().enumerate() {
                    match (k, ch) {
                        (0, '!') => out.push('^'),
                        (0, '^') => out.push_str("\\^"),
                        (_, '\\' | '[' | ']' | '&' | '~' | '^') => {
                            out.push('\\');
                            out.push(*ch);
                        }
                        (_, ch) => out.push(*ch),
                    }
                }
                out.push(']');
            }
            c => out.push_str(&regex::escape(&c.to_string())),
        }
    }
    out.push_str(")\\z");
    out
}

/// A compiled `fnmatch` pattern.
pub struct Pattern {
    re: Option<regex::Regex>,
    fold: bool,
}

impl Pattern {
    /// `fold` = the `fnmatch.fnmatch` behaviour (normcase on Windows).
    pub fn new(pat: &str, fold: bool) -> Pattern {
        let fold = fold && cfg!(windows);
        let p = if fold { crate::fs::normcase(pat) } else { pat.to_owned() };
        Pattern { re: regex::Regex::new(&translate(&p)).ok(), fold }
    }
    pub fn matches(&self, name: &str) -> bool {
        let n = if self.fold { crate::fs::normcase(name) } else { name.to_owned() };
        self.re.as_ref().is_some_and(|r| r.is_match(&n))
    }
}

/// `fnmatch.fnmatch(name, pat)`.
pub fn fnmatch(name: &str, pat: &str) -> bool {
    Pattern::new(pat, true).matches(name)
}

/// `fnmatch.fnmatchcase(name, pat)`.
pub fn fnmatchcase(name: &str, pat: &str) -> bool {
    Pattern::new(pat, false).matches(name)
}

fn has_magic(s: &str) -> bool {
    s.contains(['*', '?', '['])
}

fn is_sep(c: char) -> bool {
    c == '/' || (cfg!(windows) && c == '\\')
}

/// `glob.glob(pattern)` without `recursive`: OS order (callers sort where Python sorted), names that start with
/// `.` only for a component that starts with `.`, joined with the native separator as `os.path.join` does.
pub fn glob(pattern: &str) -> Vec<PathBuf> {
    let split = pattern.rfind(is_sep);
    let (dir, base) = match split {
        Some(i) => (pattern.get(..=i).unwrap_or(""), pattern.get(i + 1..).unwrap_or("")),
        None => ("", pattern),
    };
    if !has_magic(pattern) {
        let p = PathBuf::from(pattern);
        return if std::fs::symlink_metadata(&p).is_ok() { vec![p] } else { vec![] };
    }
    // the folder part without its trailing separators (but keep a root such as "/" or a bare drive)
    let dir_trim = {
        let t = dir.trim_end_matches(is_sep);
        if t.is_empty() || (cfg!(windows) && t.ends_with(':')) { dir } else { t }
    };
    let dirs: Vec<PathBuf> = if dir_trim.is_empty() {
        vec![PathBuf::new()]
    } else if has_magic(dir_trim) {
        glob(dir_trim)
    } else {
        vec![PathBuf::from(dir_trim)]
    };
    let mut out = Vec::new();
    for d in dirs {
        if base.is_empty() {
            if d.is_dir() {
                out.push(d);
            }
            continue;
        }
        if !has_magic(base) {
            let p = d.join(base);
            if std::fs::symlink_metadata(&p).is_ok() {
                out.push(p);
            }
            continue;
        }
        let pat = Pattern::new(base, true);
        let list = if d.as_os_str().is_empty() { Path::new(".") } else { d.as_path() };
        let Ok(rd) = std::fs::read_dir(list) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') && !base.starts_with('.') {
                continue;
            }
            if pat.matches(&name) {
                out.push(if d.as_os_str().is_empty() { PathBuf::from(name) } else { d.join(name) });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_rules() {
        assert!(fnmatchcase("a/b.md", "*.md")); // `*` crosses `/`
        assert!(fnmatchcase("x1", "x[!a-c]"));
        assert!(!fnmatchcase("xb", "x[!a-c]"));
        assert!(fnmatchcase("[", "["));
        assert!(fnmatchcase("a]", "a[]]"));
        assert!(fnmatchcase("a~", "a[~]"));
        assert!(!fnmatchcase("A.MD", "*.md"));
        assert_eq!(fnmatch("A.MD", "*.md"), cfg!(windows));
    }

    #[test]
    fn listing() -> Result<(), crate::err::QErr> {
        let d = crate::fs::temp_dir("qlib-glob-")?;
        std::fs::create_dir_all(d.join("p1/hooks"))?;
        std::fs::create_dir_all(d.join("p2/hooks"))?;
        std::fs::write(d.join("p1/hooks/hooks.json"), "{}")?;
        std::fs::write(d.join("p2/hooks/hooks.json"), "{}")?;
        std::fs::write(d.join(".hidden.json"), "{}")?;
        let pat = d.join("*").join("hooks").join("hooks.json");
        let mut got = glob(&pat.to_string_lossy());
        got.sort();
        assert_eq!(got, vec![d.join("p1").join("hooks").join("hooks.json"), d.join("p2").join("hooks").join("hooks.json")]);
        assert!(glob(&d.join("*.json").to_string_lossy()).is_empty());
        assert_eq!(glob(&d.join(".*.json").to_string_lossy()).len(), 1);
        std::fs::remove_dir_all(&d)?;
        Ok(())
    }
}
