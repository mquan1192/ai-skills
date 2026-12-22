//! The added lines of a unified diff, as `git diff` or `q review change-set --patch` writes it.

use std::collections::BTreeMap;

/// New file path -> line number (from 1) -> text of the added line.
pub type Added = BTreeMap<String, BTreeMap<usize, String>>;

/// A path in quotes, as git writes one with special characters: `"b/caf\303\251.rs"`.
fn unquote(s: &str) -> String {
    let Some(body) = s.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else { return s.to_owned() };
    let mut out = Vec::new();
    let mut it = body.bytes().peekable();
    while let Some(c) = it.next() {
        if c != b'\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some(d @ b'0'..=b'7') => {
                let mut n = u32::from(d - b'0');
                for _ in 0..2 {
                    if let Some(d) = it.next_if(|d| (b'0'..=b'7').contains(d)) {
                        n = n * 8 + u32::from(d - b'0');
                    }
                }
                out.push(u8::try_from(n).unwrap_or(b'?'));
            }
            Some(b't') => out.push(b'\t'),
            Some(b'n') => out.push(b'\n'),
            Some(x) => out.push(x),
            None => {}
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `(old count, new start, new count)` of `@@ -a,b +c,d @@`.
fn hunk(line: &str) -> Option<(usize, usize, usize)> {
    let mut words = line.strip_prefix("@@ -")?.split(' ');
    let pair = |w: &str| -> Option<(usize, usize)> {
        let (a, b) = w.split_once(',').unwrap_or((w, "1"));
        Some((a.parse().ok()?, b.parse().ok()?))
    };
    let (_, old) = pair(words.next()?)?;
    let (start, new) = pair(words.next()?.strip_prefix('+')?)?;
    Some((old, start, new))
}

/// Every file that the patch leaves in place, with its added lines (an empty map when it only removes lines).
pub fn parse(body: &str) -> Added {
    let mut out = Added::new();
    let mut file: Option<String> = None;
    let (mut old, mut new, mut at) = (0usize, 0usize, 0usize);
    for line in body.split('\n') {
        if old > 0 || new > 0 {
            match line.as_bytes().first() {
                Some(b'+') => {
                    if let Some(map) = file.as_ref().and_then(|f| out.get_mut(f)) {
                        map.insert(at, line.get(1..).unwrap_or("").trim_end_matches('\r').to_owned());
                    }
                    at += 1;
                    new = new.saturating_sub(1);
                }
                Some(b'-') => old = old.saturating_sub(1),
                Some(b'\\') => {}
                _ => {
                    at += 1;
                    old = old.saturating_sub(1);
                    new = new.saturating_sub(1);
                }
            }
        } else if let Some(name) = line.strip_prefix("+++ ") {
            let name = unquote(name.trim_end_matches('\r').split('\t').next().unwrap_or(""));
            file = (name != "/dev/null").then(|| name.strip_prefix("b/").unwrap_or(&name).to_owned());
            if let Some(f) = &file {
                out.entry(f.clone()).or_default();
            }
        } else if let Some((o, start, n)) = hunk(line) {
            (old, at, new) = (o, start, n);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn added_lines_with_their_numbers() {
        let p = parse(
            "diff --git a/x.rs b/x.rs\n--- a/x.rs\n+++ b/x.rs\n@@ -1,3 +1,4 @@ fn a\n one\n-two\n+++ two\n+three\n four\n\
             @@ -10 +12 @@\n-x\n+y\n\\ No newline at end of file\n--- a/gone.rs\n+++ /dev/null\n@@ -1 +0,0 @@\n-z\n\
             --- /dev/null\n+++ \"b/caf\\303\\251.rs\"\n@@ -0,0 +1 @@\n+new\r\n",
        );
        let x: Vec<(usize, &str)> = p["x.rs"].iter().map(|(n, s)| (*n, s.as_str())).collect();
        assert_eq!(x, [(2, "++ two"), (3, "three"), (12, "y")]);
        assert_eq!(p["café.rs"][&1], "new");
        assert_eq!(p.len(), 2);
        assert!(parse("not a patch\n").is_empty());
    }
}
