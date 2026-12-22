//! Text differences. Source: `difflib` (4 files). A port of `SequenceMatcher` of Python 3.12 (with its "popular
//! element" rule for 200 elements or more), so ratios and hunks are those of Python; `similar` is not used.

use crate::err::QErr;
use std::collections::HashMap;
use std::hash::Hash;

/// What to do to turn `a[a0..a1]` into `b[b0..b1]` (`get_opcodes`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tag {
    Equal,
    Replace,
    Delete,
    Insert,
}

/// One opcode: tag, `i1`, `i2`, `j1`, `j2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Op {
    pub tag: Tag,
    pub a0: usize,
    pub a1: usize,
    pub b0: usize,
    pub b1: usize,
}

/// `SequenceMatcher(None, a, b)`.
pub struct Matcher<'a, T> {
    a: &'a [T],
    b: &'a [T],
    b2j: HashMap<&'a T, Vec<usize>>,
}

impl<'a, T: Eq + Hash> Matcher<'a, T> {
    pub fn new(a: &'a [T], b: &'a [T]) -> Self {
        let mut b2j: HashMap<&T, Vec<usize>> = HashMap::new();
        for (j, x) in b.iter().enumerate() {
            b2j.entry(x).or_default().push(j);
        }
        if b.len() >= 200 {
            let limit = b.len() / 100 + 1;
            b2j.retain(|_, at| at.len() <= limit);
        }
        Matcher { a, b, b2j }
    }

    fn same(&self, i: usize, j: usize) -> bool {
        matches!((self.a.get(i), self.b.get(j)), (Some(x), Some(y)) if x == y)
    }

    /// `find_longest_match(alo, ahi, blo, bhi)`: `(i, j, size)`.
    fn longest(&self, alo: usize, ahi: usize, blo: usize, bhi: usize) -> (usize, usize, usize) {
        let (mut i0, mut j0, mut size) = (alo, blo, 0);
        let mut j2len: HashMap<usize, usize> = HashMap::new();
        for i in alo..ahi {
            let mut next = HashMap::new();
            let at = self.a.get(i).and_then(|x| self.b2j.get(x)).map_or(&[][..], Vec::as_slice);
            for &j in at {
                if j < blo {
                    continue;
                }
                if j >= bhi {
                    break;
                }
                let k = j.checked_sub(1).and_then(|p| j2len.get(&p)).copied().unwrap_or(0) + 1;
                next.insert(j, k);
                if k > size {
                    (i0, j0, size) = (i + 1 - k, j + 1 - k, k);
                }
            }
            j2len = next;
        }
        // popular elements are not in b2j, but extend a match on both sides
        while i0 > alo && j0 > blo && self.same(i0 - 1, j0 - 1) {
            (i0, j0, size) = (i0 - 1, j0 - 1, size + 1);
        }
        while i0 + size < ahi && j0 + size < bhi && self.same(i0 + size, j0 + size) {
            size += 1;
        }
        (i0, j0, size)
    }

    /// `get_matching_blocks()`, adjacent blocks joined, with the final `(len(a), len(b), 0)`.
    pub fn matching_blocks(&self) -> Vec<(usize, usize, usize)> {
        let mut queue = vec![(0, self.a.len(), 0, self.b.len())];
        let mut found = Vec::new();
        while let Some((alo, ahi, blo, bhi)) = queue.pop() {
            let (i, j, k) = self.longest(alo, ahi, blo, bhi);
            if k > 0 {
                found.push((i, j, k));
                if alo < i && blo < j {
                    queue.push((alo, i, blo, j));
                }
                if i + k < ahi && j + k < bhi {
                    queue.push((i + k, ahi, j + k, bhi));
                }
            }
        }
        found.sort_unstable();
        let mut out = Vec::new();
        let (mut i1, mut j1, mut k1) = (0, 0, 0);
        for (i2, j2, k2) in found {
            if i1 + k1 == i2 && j1 + k1 == j2 {
                k1 += k2;
            } else {
                if k1 > 0 {
                    out.push((i1, j1, k1));
                }
                (i1, j1, k1) = (i2, j2, k2);
            }
        }
        if k1 > 0 {
            out.push((i1, j1, k1));
        }
        out.push((self.a.len(), self.b.len(), 0));
        out
    }

    /// `get_opcodes()`.
    pub fn opcodes(&self) -> Vec<Op> {
        let (mut i, mut j) = (0, 0);
        let mut out = Vec::new();
        for (ai, bj, size) in self.matching_blocks() {
            let tag = match (i < ai, j < bj) {
                (true, true) => Some(Tag::Replace),
                (true, false) => Some(Tag::Delete),
                (false, true) => Some(Tag::Insert),
                (false, false) => None,
            };
            if let Some(tag) = tag {
                out.push(Op { tag, a0: i, a1: ai, b0: j, b1: bj });
            }
            (i, j) = (ai + size, bj + size);
            if size > 0 {
                out.push(Op { tag: Tag::Equal, a0: ai, a1: i, b0: bj, b1: j });
            }
        }
        out
    }

    /// `get_grouped_opcodes(n)`.
    pub fn grouped_opcodes(&self, n: usize) -> Vec<Vec<Op>> {
        let mut codes = self.opcodes();
        if codes.is_empty() {
            codes.push(Op { tag: Tag::Equal, a0: 0, a1: 1, b0: 0, b1: 1 });
        }
        if let Some(f) = codes.first_mut().filter(|f| f.tag == Tag::Equal) {
            (f.a0, f.b0) = (f.a0.max(f.a1.saturating_sub(n)), f.b0.max(f.b1.saturating_sub(n)));
        }
        if let Some(l) = codes.last_mut().filter(|l| l.tag == Tag::Equal) {
            (l.a1, l.b1) = (l.a1.min(l.a0 + n), l.b1.min(l.b0 + n));
        }
        let mut groups = Vec::new();
        let mut group: Vec<Op> = Vec::new();
        for mut op in codes {
            if op.tag == Tag::Equal && op.a1 - op.a0 > 2 * n {
                group.push(Op { a1: op.a1.min(op.a0 + n), b1: op.b1.min(op.b0 + n), ..op });
                groups.push(std::mem::take(&mut group));
                (op.a0, op.b0) = (op.a0.max(op.a1.saturating_sub(n)), op.b0.max(op.b1.saturating_sub(n)));
            }
            group.push(op);
        }
        if !matches!(group.as_slice(), [] | [Op { tag: Tag::Equal, .. }]) {
            groups.push(group);
        }
        groups
    }

    /// `ratio()`.
    #[allow(clippy::cast_precision_loss)]
    pub fn ratio(&self) -> f64 {
        let total = self.a.len() + self.b.len();
        if total == 0 {
            return 1.0;
        }
        let same: usize = self.matching_blocks().iter().map(|b| b.2).sum();
        2.0 * same as f64 / total as f64
    }
}

/// `_format_range_unified(start, stop)`.
fn range(start: usize, stop: usize) -> String {
    match stop - start {
        0 => format!("{start},0"),
        1 => format!("{}", start + 1),
        n => format!("{},{n}", start + 1),
    }
}

/// `list(difflib.unified_diff(a, b, fromfile, tofile, n=context, lineterm=lineterm))`.
pub fn unified_lines(a: &[&str], b: &[&str], fromfile: &str, tofile: &str, context: usize, lineterm: &str) -> Vec<String> {
    let mut out = Vec::new();
    for group in Matcher::new(a, b).grouped_opcodes(context) {
        let (Some(first), Some(last)) = (group.first(), group.last()) else { continue };
        if out.is_empty() {
            out.push(format!("--- {fromfile}{lineterm}"));
            out.push(format!("+++ {tofile}{lineterm}"));
        }
        out.push(format!("@@ -{} +{} @@{lineterm}", range(first.a0, last.a1), range(first.b0, last.b1)));
        for op in &group {
            let mut put = |mark: char, from: &[&str], lo: usize, hi: usize| {
                out.extend(from.get(lo..hi).unwrap_or_default().iter().map(|l| format!("{mark}{l}")));
            };
            if op.tag == Tag::Equal {
                put(' ', a, op.a0, op.a1);
            } else {
                put('-', a, op.a0, op.a1);
                put('+', b, op.b0, op.b1);
            }
        }
    }
    out
}

/// `"".join(difflib.unified_diff(a, b, fromfile, tofile, n=context))` of two line lists (lines keep their ends).
pub fn unified(a: &[&str], b: &[&str], fromfile: &str, tofile: &str, context: usize) -> Result<String, QErr> {
    Ok(unified_lines(a, b, fromfile, tofile, context, "\n").concat())
}

/// `difflib.SequenceMatcher(None, a, b).ratio()`.
pub fn ratio(a: &str, b: &str) -> Result<f64, QErr> {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    Ok(Matcher::new(&a, &b).ratio())
}

/// `difflib.get_close_matches(word, possibilities, n, cutoff)` (Python defaults: 3, 0.6), best first.
pub fn close_matches<'a>(word: &str, possibilities: &[&'a str], n: usize, cutoff: f64) -> Vec<&'a str> {
    let word: Vec<char> = word.chars().collect();
    let mut hits: Vec<(f64, &str)> = Vec::new();
    for x in possibilities {
        let chars: Vec<char> = x.chars().collect();
        let r = Matcher::new(&chars, &word).ratio();
        if r >= cutoff {
            hits.push((r, x));
        }
    }
    hits.sort_by(|p, q| q.0.total_cmp(&p.0).then_with(|| q.1.cmp(p.1)));
    hits.truncate(n);
    hits.into_iter().map(|h| h.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn like_python_difflib() {
        // Python 3.12.6
        assert!((ratio("abcd", "bcde").unwrap() - 0.75).abs() < 1e-12);
        assert!((ratio("", "").unwrap() - 1.0).abs() < 1e-12);
        assert_eq!(close_matches("appel", &["ape", "apple", "peach", "puppy"], 3, 0.6), vec!["apple", "ape"]);
        let a = ["one\n", "two\n", "three\n", "four\n", "five\n"];
        let b = ["one\n", "tree\n", "four\n", "five\n", "six\n"];
        assert_eq!(
            unified(&a, &b, "x", "y", 1).unwrap(),
            "--- x\n+++ y\n@@ -1,5 +1,5 @@\n one\n-two\n-three\n+tree\n four\n five\n+six\n"
        );
        assert_eq!(unified_lines(&["a"], &["b"], "", "", 0, ""), vec!["--- ", "+++ ", "@@ -1 +1 @@", "-a", "+b"]);
        assert_eq!(unified_lines(&["a", "c"], &["a", "b", "c"], "", "", 0, ""), vec!["--- ", "+++ ", "@@ -1,0 +2 @@", "+b"]);
        assert!(unified_lines(&["a"], &["a"], "", "", 3, "").is_empty());
        assert!(unified_lines(&[], &[], "", "", 3, "").is_empty());
    }
}
