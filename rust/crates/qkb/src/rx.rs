//! Short calls on `re_static!` patterns and small `pathlib` / `str` helpers shared by the engine modules (RS-09).
//!
//! A static pattern that does not compile counts as "no match"; `tests::statics_compile` proves that none is broken.

use qlib::re::{Match, StaticRe};

/// `bool(pattern.search(text))`.
pub fn hit(re: &'static StaticRe, text: &str) -> bool {
    re.get().is_some_and(|r| r.is_match(text))
}

/// `pattern.search(text)`.
pub fn search<'a>(re: &'static StaticRe, text: &'a str) -> Option<Match<'a>> {
    re.get().and_then(|r| r.search(text))
}

/// `pattern.match(text)`.
pub fn start<'a>(re: &'static StaticRe, text: &'a str) -> Option<Match<'a>> {
    re.get().and_then(|r| r.match_start(text))
}

/// `pattern.fullmatch(text)`.
pub fn full<'a>(re: &'static StaticRe, text: &'a str) -> Option<Match<'a>> {
    re.get().and_then(|r| r.fullmatch(text))
}

/// `list(pattern.finditer(text))`.
pub fn all<'a>(re: &'static StaticRe, text: &'a str) -> Vec<Match<'a>> {
    re.get().map_or_else(Vec::new, |r| r.find_iter(text))
}

/// `pattern.sub(literal, text)`; `with` holds no back-reference.
pub fn cut(re: &'static StaticRe, with: &str, text: &str) -> String {
    re.get().map_or_else(|| text.to_owned(), |r| r.sub_fn(text, 0, |_| with.to_owned()))
}

/// `pattern.split(text)` for a pattern without groups.
pub fn split<'a>(re: &'static StaticRe, text: &'a str) -> Vec<&'a str> {
    re.get().map_or_else(|| vec![text], |r| r.split(text, 0))
}

/// `PurePosixPath(p).name`.
pub fn name(p: &str) -> &str {
    p.split('/').rfind(|c| !c.is_empty() && *c != ".").unwrap_or("")
}

/// `PurePosixPath(p).suffix`.
pub fn suffix(p: &str) -> &str {
    let n = name(p);
    match n.rfind('.') {
        Some(i) if i > 0 && i + 1 < n.len() => n.get(i..).unwrap_or(""),
        _ => "",
    }
}

/// `PurePosixPath(p).suffix.casefold()`.
pub fn suffix_fold(p: &str) -> String {
    qlib::text::casefold(suffix(p))
}

/// `PurePosixPath(p).stem`.
pub fn stem(p: &str) -> &str {
    let n = name(p);
    n.strip_suffix(suffix(p)).unwrap_or(n)
}

/// `PurePosixPath(p).as_posix()`: no empty and no `.` parts; `.` when nothing is left.
pub fn tidy(p: &str) -> String {
    let parts: Vec<&str> = p.split('/').filter(|c| !c.is_empty() && *c != ".").collect();
    let body = parts.join("/");
    match (p.starts_with('/'), body.is_empty()) {
        (true, _) => format!("/{body}"),
        (false, true) => ".".to_owned(),
        (false, false) => body,
    }
}

/// `PurePosixPath(p).parent.as_posix()`.
pub fn parent(p: &str) -> String {
    let t = tidy(p);
    match t.rsplit_once('/') {
        Some(("", _)) => "/".to_owned(),
        Some((head, _)) => head.to_owned(),
        None => ".".to_owned(),
    }
}

/// `(PurePosixPath(a) / b).as_posix()`.
pub fn join(a: &str, b: &str) -> String {
    if b.starts_with('/') { tidy(b) } else { tidy(&format!("{a}/{b}")) }
}

/// `posixpath.dirname(p)`.
pub fn dirname(p: &str) -> &str {
    match p.rfind('/') {
        Some(i) => {
            let head = p.get(..=i).unwrap_or("");
            let cut = head.trim_end_matches('/');
            if cut.is_empty() { head } else { cut }
        }
        None => "",
    }
}

/// `posixpath.basename(p)`.
pub fn basename(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or("")
}

/// `posixpath.normpath(p)`, the same on every system.
pub fn normpath(p: &str) -> String {
    if p.is_empty() {
        return ".".to_owned();
    }
    let rooted = p.starts_with('/');
    let lead = if p.starts_with("//") && !p.starts_with("///") { "//" } else if rooted { "/" } else { "" };
    let mut parts: Vec<&str> = Vec::new();
    for c in p.split('/') {
        match c {
            "" | "." => {}
            ".." if parts.last().is_some_and(|l| *l != "..") => {
                parts.pop();
            }
            ".." if rooted => {}
            c => parts.push(c),
        }
    }
    let out = format!("{lead}{}", parts.join("/"));
    if out.is_empty() { ".".to_owned() } else { out }
}

/// `value.replace("\\", "/")`.
pub fn slashes(p: &str) -> String {
    p.replace('\\', "/")
}

/// `value.replace("\\", "/").strip("/")`.
pub fn bare(p: &str) -> String {
    slashes(p).trim_matches('/').to_owned()
}

/// `\w` for one character.
pub fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// Byte offsets where `word` occurs in `text`, overlaps included.
pub fn places<'a>(word: &'a str, text: &'a str) -> impl Iterator<Item = usize> + 'a {
    let step = word.chars().next().map_or(1, char::len_utf8);
    let mut from = 0;
    std::iter::from_fn(move || {
        let at = from + text.get(from..).filter(|_| !word.is_empty())?.find(word)?;
        from = at + step;
        Some(at)
    })
}

/// Append `value` unless it is there: `if x not in out: out.append(x)`, `dict.fromkeys`.
pub fn push_new(out: &mut Vec<String>, value: String) {
    if !out.contains(&value) {
        out.push(value);
    }
}

/// `list(dict.fromkeys(items))`, for long lists.
pub fn unique(items: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    items.into_iter().filter(|x| seen.insert(x.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_like_pathlib() {
        assert_eq!((name("a/b.tar.gz"), suffix("a/b.tar.gz"), stem("a/b.tar.gz")), ("b.tar.gz", ".gz", "b.tar"));
        assert_eq!((suffix("a/.env"), suffix("a/b."), stem("x/.env")), ("", "", ".env"));
        assert_eq!((tidy("./a//b/."), tidy(""), tidy("/a/")), ("a/b".into(), ".".into(), "/a".into()));
        assert_eq!((parent("a/b"), parent("a"), parent(".")), ("a".into(), ".".into(), ".".into()));
        assert_eq!((join(".", "x.md"), join("a", "../x")), ("x.md".into(), "a/../x".into()));
        assert_eq!((dirname("a/b"), dirname("a"), dirname("/a"), basename("a/b")), ("a", "", "/", "b"));
        assert_eq!((normpath("a/../../b"), normpath("a/./b//c/.."), normpath("a/..")), ("../b".into(), "a/b".into(), ".".into()));
        assert_eq!((normpath("/../a"), normpath("//a")), ("/a".into(), "//a".into()));
        assert_eq!(unique(vec!["b".into(), "a".into(), "b".into()]), ["b", "a"]);
    }
}
