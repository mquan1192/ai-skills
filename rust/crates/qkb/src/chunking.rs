//! Port of plugins/q-kb/engine/scripts/chunking.py @b0714108a5eb (RS-09).
//!
//! Structure chunking: never cut inside a table or a code block when it fits. `split_span` works on one Markdown
//! section. Line numbers stay the original ones; a table cut into pieces repeats its header row and separator row in
//! `prefix`, which is stored with the chunk text but never counted in `start` / `stop`.

use crate::rx;
use qlib::re::StaticRe;
use qlib::re_static;
use qlib::text::strip;

// T-2: every line is matched without its line end, so `$` is the end of the text.
re_static!(pub FENCE, r"^ {0,3}(`{3,}|~{3,})(.*)$");
re_static!(TABLE_ROW, r"^ {0,3}\|");
re_static!(TABLE_SEPARATOR, r"^ {0,3}\|?\s*:?-{1,}:?\s*(\|\s*:?-{1,}:?\s*)*\|?\s*$");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 3] {
    [&FENCE, &TABLE_ROW, &TABLE_SEPARATOR]
}

/// Half-open 0-based line span of one chunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub start: usize,
    pub stop: usize,
    pub prefix: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Code,
    Table,
    Text,
}

/// `line.rstrip("\r\n")`.
pub fn no_eol(line: &str) -> &str {
    line.trim_end_matches(['\r', '\n'])
}

/// A code fence as `(character, length, rest of the line)`.
pub fn fence(line: &str) -> Option<(char, usize, String)> {
    let m = rx::start(&FENCE, line)?;
    let ticks = m.group_str(1);
    Some((ticks.chars().next()?, ticks.len(), m.group_str(2).to_owned()))
}

/// Does `line` close the fence `(character, length)`?
pub fn closes(line: &str, open: (char, usize)) -> bool {
    fence(line).is_some_and(|(c, n, rest)| c == open.0 && n >= open.1 && strip(&rest).is_empty())
}

fn blocks(lines: &[&str], start: usize, end: usize) -> Vec<(Kind, usize, usize)> {
    let raw = |i: usize| lines.get(i).copied().unwrap_or("");
    let line = |i: usize| no_eol(raw(i));
    let table = |i: usize| rx::hit(&TABLE_ROW, line(i)) && i + 1 < end && rx::hit(&TABLE_SEPARATOR, line(i + 1));
    let mut out = Vec::new();
    let mut i = start;
    while i < end {
        let mut j = i + 1;
        let kind = if let Some((c, n, _)) = fence(line(i)) {
            while j < end {
                j += 1;
                if closes(line(j - 1), (c, n)) {
                    break;
                }
            }
            Kind::Code
        } else if table(i) {
            j = i + 2;
            while j < end && rx::hit(&TABLE_ROW, raw(j)) {
                j += 1;
            }
            Kind::Table
        } else {
            if !strip(line(i)).is_empty() {
                while j < end && !strip(raw(j)).is_empty() && fence(line(j)).is_none() && !table(j) {
                    j += 1;
                }
            }
            Kind::Text
        };
        out.push((kind, i, j));
        i = j;
    }
    out
}

/// Pieces of one block longer than `size`.
fn cut(kind: Kind, first: usize, stop: usize, lines: &[&str], size: usize) -> Vec<Chunk> {
    let header = if kind == Kind::Table { lines.get(first..first + 2).unwrap_or_default().concat() } else { String::new() };
    let mut out = Vec::new();
    let mut i = first;
    while i < stop {
        let mut j = stop.min(i + size);
        if kind == Kind::Code && j < stop {
            // prefer the last blank line inside the window
            if let Some(k) = (i + 1..j).rev().find(|k| lines.get(*k).is_some_and(|l| strip(l).is_empty())) {
                j = k + 1;
            }
        }
        out.push(Chunk { start: i, stop: j, prefix: if i == first { String::new() } else { header.clone() } });
        i = j;
    }
    out
}

/// Chunks covering `[start, end)` once, in order.
pub fn split_span(lines: &[&str], start: usize, end: usize, chunk_lines: usize) -> Vec<Chunk> {
    let size = chunk_lines.max(1);
    let whole = |start, stop| Chunk { start, stop, prefix: String::new() };
    if end <= start {
        return Vec::new();
    }
    if end - start <= size {
        return vec![whole(start, end)];
    }
    let mut chunks = Vec::new();
    let mut current: Option<Chunk> = None;
    for (kind, first, stop) in blocks(lines, start, end) {
        if stop - first > size {
            chunks.extend(current.take());
            chunks.extend(cut(kind, first, stop, lines, size));
            continue;
        }
        match current.as_mut() {
            Some(c) if stop - c.start <= size => c.stop = stop,
            _ => {
                chunks.extend(current.take());
                current = Some(whole(first, stop));
            }
        }
    }
    chunks.extend(current);
    chunks
}
