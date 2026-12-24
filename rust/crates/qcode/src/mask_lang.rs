//! Blanks comments and strings for the languages of `q-lang`, so that a scan pattern sees code only.
//! The result has the same bytes count and the same line breaks as the source: an offset in it is an offset
//! in the file. String delimiters stay, the text between them goes; code inside an interpolation stays.
//! This is a scanner, not a parser: a string left open on its line is read as plain code, so one odd quote
//! (JSX text, a preprocessor line) spoils its own line at most. In HTML and its templates the text of `<script>` and
//! `<style>` goes too: it is another language.

/// What is blanked: `Code` = comments and string text; `NoComment` = comments only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keep {
    Code,
    NoComment,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum L {
    Py,
    Ts,
    Cs,
    Java,
    Kt,
    Swift,
    Php,
    Sql,
    Zig,
    Html,
    Css,
}

fn lang_of(lang: &str) -> Option<L> {
    Some(match lang {
        "python" => L::Py,
        "typescript" | "javascript" => L::Ts,
        "html" => L::Html,
        "css" => L::Css,
        "csharp" => L::Cs,
        "java" => L::Java,
        "kotlin" => L::Kt,
        "swift" => L::Swift,
        "php" => L::Php,
        "sql" => L::Sql,
        "zig" => L::Zig,
        _ => return None,
    })
}

/// Is this one of the languages this module reads?
pub fn knows(lang: &str) -> bool {
    lang_of(lang).is_some()
}

/// Interpolations nest (`"${f("${x}")}"`); deeper ones are read as string text.
const MAX_DEPTH: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Esc {
    /// No escape at all.
    None,
    /// A backslash takes the next character.
    Back,
    /// The closing quote written twice is one quote.
    Double,
}

struct Lit {
    /// Offset of the first byte of the text.
    body: usize,
    close: Vec<u8>,
    esc: Esc,
    /// Swift `#"…"#`: number of `#` that an escape needs.
    hashes: usize,
    multiline: bool,
    /// Opening and closing of an interpolation.
    hole: Option<(Vec<u8>, u8)>,
    /// The hole opening written twice is text (`{{`).
    hole_doubles: bool,
    /// False for a quoted identifier: the text stays.
    blank: bool,
}

impl Lit {
    fn new(body: usize, close: &[u8], esc: Esc, multiline: bool) -> Lit {
        Lit { body, close: close.to_vec(), esc, hashes: 0, multiline, hole: None, hole_doubles: false, blank: true }
    }
    fn hole(mut self, open: &[u8], close: u8) -> Lit {
        self.hole = Some((open.to_vec(), close));
        self
    }
}

struct Scan<'a> {
    b: &'a [u8],
    out: Vec<u8>,
    lang: L,
    keep: Keep,
    /// Last byte of code that is not white space, and the last word: they tell a regex from a division.
    prev: u8,
    word: (usize, usize),
    /// Set by the first string that never ends: from there on, interpolations are read as text. Without it,
    /// a broken file would be read again from every quote, at every depth.
    broken: bool,
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

/// Same length and line breaks as `src`; an unknown language gives `src` back.
pub fn mask(lang: &str, src: &str, keep: Keep) -> String {
    let Some(l) = lang_of(lang) else { return src.to_owned() };
    let mut s = Scan { b: src.as_bytes(), out: src.as_bytes().to_vec(), lang: l, keep, prev: 0, word: (0, 0), broken: false };
    match l {
        L::Php => s.php_file(),
        L::Html => s.html_file(),
        _ => {
            let _ = s.code(0, None, 0);
        }
    }
    String::from_utf8(s.out).unwrap_or_else(|_| src.to_owned())
}

impl Scan<'_> {
    fn at(&self, i: usize) -> u8 {
        self.b.get(i).copied().unwrap_or(0)
    }
    fn has(&self, i: usize, s: &[u8]) -> bool {
        self.b.get(i..).is_some_and(|r| r.starts_with(s))
    }
    fn find(&self, from: usize, s: &[u8]) -> Option<usize> {
        self.b.get(from..)?.windows(s.len().max(1)).position(|w| w == s).map(|p| p + from)
    }
    fn run(&self, i: usize, c: u8) -> usize {
        self.b.get(i..).map_or(0, |r| r.iter().take_while(|&&x| x == c).count())
    }
    fn eol(&self, i: usize) -> usize {
        self.find(i, b"\n").unwrap_or(self.b.len())
    }
    fn wipe(&mut self, a: usize, z: usize) {
        if let Some(r) = self.out.get_mut(a..z.min(self.b.len())) {
            for c in r.iter_mut().filter(|c| **c != b'\n' && **c != b'\r') {
                *c = b' ';
            }
        }
    }

    /// PHP: the text outside `<?php … ?>` is not code. A piece without any tag (a hunk) is read as code.
    fn php_file(&mut self) {
        if self.find(0, b"<?").is_none() {
            let _ = self.code(0, None, 0);
            return;
        }
        let mut i = 0;
        while i < self.b.len() {
            let Some(open) = self.find(i, b"<?") else { break };
            self.wipe(i, open);
            let start = if self.has(open, b"<?php") { open + 5 } else if self.has(open, b"<?=") { open + 3 } else { open + 2 };
            self.prev = 0;
            i = self.code(start, None, 0);
        }
        self.wipe(i, self.b.len());
    }

    /// HTML and its template languages: comments, the text of `<script>` and `<style>`, and quoted attribute values.
    fn html_file(&mut self) {
        let mut comments: [(&[u8], &[u8], bool); 7] = [
            (b"<!--", b"-->", true),
            (b"{#", b"#}", true),
            (b"{{--", b"--}}", true),
            (b"{{!--", b"--}}", true),
            (b"<%--", b"--%>", true),
            (b"<%#", b"%>", true),
            (b"@*", b"*@", true),
        ];
        let mut i = 0;
        while i < self.b.len() {
            if let Some((open, close, closes)) = comments.iter_mut().find(|(open, ..)| self.has(i, open)) {
                // `{#if …}` of Svelte and `{{#if …}}` of Handlebars are no comment
                let block = *open == b"{#" && self.b.get(i + 2).is_some_and(u8::is_ascii_alphabetic);
                let end = if block || !*closes { None } else { self.find(i + open.len(), close) };
                let Some(end) = end else {
                    // none further on: the next opener need not search again
                    *closes = block;
                    i += open.len();
                    continue;
                };
                self.wipe(i, end + close.len());
                i = end + close.len();
                continue;
            }
            if self.at(i) == b'<' && self.at(i + 1).is_ascii_alphabetic() {
                let name = i + 1;
                i = self.tag(name);
                for raw in [&b"script"[..], b"style"] {
                    let is = |at: usize| {
                        self.b.get(at..at + raw.len()).is_some_and(|w| w.eq_ignore_ascii_case(raw)) && !is_word(self.at(at + raw.len()))
                    };
                    if is(name) && self.at(i.saturating_sub(2)) != b'/' {
                        let end = (i..self.b.len()).find(|&j| self.has(j, b"</") && is(j + 2)).unwrap_or(self.b.len());
                        self.wipe_raw_text(i, end);
                        i = end;
                    }
                }
                continue;
            }
            i += 1;
        }
    }

    /// Blanks the text of `<script>` or `<style>`, but keeps an output tag of a template that opens and closes on one
    /// line (`{{ … }}`, `{!! … !!}`, `<% … %>`): raw output inside a script is the worst place for it.
    fn wipe_raw_text(&mut self, from: usize, to: usize) {
        const TAGS: [(&[u8], &[u8]); 3] = [(b"{{", b"}}"), (b"{!!", b"!!}"), (b"<%", b"%>")];
        let (mut i, mut done) = (from, from);
        while i < to {
            let end = TAGS.iter().find(|(open, _)| self.has(i, open)).and_then(|(open, close)| {
                let line = self.b.get(i + open.len()..self.eol(i).min(to))?;
                line.windows(close.len()).position(|w| w == *close).map(|p| i + open.len() + p + close.len())
            });
            match end {
                Some(end) => {
                    self.wipe(done, i);
                    (i, done) = (end, end);
                }
                None => i += 1,
            }
        }
        self.wipe(done, to);
    }

    /// Reads a tag from its name to the byte after `>`; the text of quoted values goes with `Keep::Code`.
    fn tag(&mut self, mut i: usize) -> usize {
        while i < self.b.len() {
            match self.at(i) {
                b'>' => return i + 1,
                q @ (b'"' | b'\'') => {
                    let Some(end) = self.find(i + 1, &[q]) else { return i + 1 };
                    if self.keep == Keep::Code {
                        self.wipe(i + 1, end);
                    }
                    i = end + 1;
                }
                _ => i += 1,
            }
        }
        i
    }

    /// Reads code from `i`. With `close`, stops after the matching closing byte (an interpolation).
    /// `None` inside an interpolation that never closes is reported by returning the end of the text.
    fn code(&mut self, mut i: usize, close: Option<u8>, depth: usize) -> usize {
        let open = match close {
            Some(b')') => b'(',
            _ => b'{',
        };
        let mut level = 0usize;
        while i < self.b.len() {
            if self.lang == L::Php && close.is_none() && self.has(i, b"?>") {
                return i + 2;
            }
            if let Some(end) = self.comment(i) {
                self.wipe(i, end);
                i = end;
                continue;
            }
            if let Some(lit) = self.literal(i) {
                if let Some(end) = self.string(&lit, depth) {
                    self.prev = b'"';
                    i = end;
                } else {
                    i = lit.body;
                }
                continue;
            }
            let c = self.at(i);
            if is_word(c) {
                let n = self.b.get(i..).map_or(1, |r| r.iter().take_while(|&&x| is_word(x)).count());
                self.word = (i, i + n);
                self.prev = b'a';
                i += n;
                continue;
            }
            if let Some(cl) = close {
                if c == open {
                    level += 1;
                } else if c == cl {
                    if level == 0 {
                        return i + 1;
                    }
                    level -= 1;
                }
            }
            if !c.is_ascii_whitespace() {
                self.prev = c;
            }
            i += 1;
        }
        i
    }

    /// End of the comment that starts at `i`.
    fn comment(&self, i: usize) -> Option<usize> {
        let line = match self.lang {
            L::Py => self.at(i) == b'#',
            L::Sql => {
                self.has(i, b"--")
                    || (self.has(i, b"# ") && self.b.get(..i).is_none_or(|r| r.last().is_none_or(|&c| c == b'\n')))
            }
            L::Php => self.has(i, b"//") || (self.at(i) == b'#' && self.at(i + 1) != b'['),
            // Sass and Less; in plain CSS nobody writes two slashes outside `url(…)`
            L::Css => self.has(i, b"//") && i.checked_sub(1).is_none_or(|p| self.at(p) != b':'),
            _ => self.has(i, b"//"),
        };
        if line {
            let mut end = self.eol(i);
            if self.lang == L::Php {
                end = self.find(i, b"?>").map_or(end, |t| t.min(end));
            }
            return Some(end);
        }
        if matches!(self.lang, L::Py | L::Zig) || !self.has(i, b"/*") {
            return None;
        }
        let nested = matches!(self.lang, L::Kt | L::Swift | L::Sql);
        let mut level = 1usize;
        let mut j = i + 2;
        while j < self.b.len() {
            if self.has(j, b"*/") {
                j += 2;
                level -= 1;
                if level == 0 {
                    return Some(j);
                }
            } else if nested && self.has(j, b"/*") {
                level += 1;
                j += 2;
            } else {
                j += 1;
            }
        }
        Some(j)
    }

    /// The string, character or regex literal that starts at `i`.
    fn literal(&self, i: usize) -> Option<Lit> {
        let c = self.at(i);
        let quotes = |q: u8| self.run(i, q) >= 3;
        match self.lang {
            L::Py => {
                let mut q = i;
                while q < i + 2 && matches!(self.at(q), b'r' | b'R' | b'b' | b'B' | b'f' | b'F' | b'u' | b'U' | b't' | b'T') {
                    q += 1;
                }
                let k = self.at(q);
                if (k != b'"' && k != b'\'') || (q > i && self.word.1 == i && i > 0) {
                    return None;
                }
                let holes = self.b.get(i..q).is_some_and(|p| p.iter().any(|x| matches!(x, b'f' | b'F' | b't' | b'T')));
                let three = self.run(q, k) >= 3;
                let close = if three { vec![k; 3] } else { vec![k] };
                let mut lit = Lit::new(q + close.len(), &close, Esc::Back, three);
                if holes {
                    lit = lit.hole(b"{", b'}');
                    lit.hole_doubles = true;
                }
                Some(lit)
            }
            L::Ts => match c {
                b'"' | b'\'' => Some(Lit::new(i + 1, &[c], Esc::Back, false)),
                b'`' => Some(Lit::new(i + 1, b"`", Esc::Back, true).hole(b"${", b'}')),
                b'/' if self.regex_here() => self.regex_end(i).map(|e| Lit::new(i + 1, self.b.get(e..=e).unwrap_or(b"/"), Esc::Back, false)),
                _ => None,
            },
            L::Cs => {
                if c == b'\'' {
                    return Some(Lit::new(i + 1, b"'", Esc::Back, false));
                }
                let mut q = i;
                while matches!(self.at(q), b'$' | b'@') {
                    q += 1;
                }
                if self.at(q) != b'"' {
                    return None;
                }
                let pre = self.b.get(i..q).unwrap_or(&[]);
                let dollars = pre.iter().filter(|&&x| x == b'$').count();
                let n = self.run(q, b'"');
                let mut lit = if pre.contains(&b'@') {
                    Lit::new(q + 1, b"\"", Esc::Double, true)
                } else if n >= 3 {
                    Lit::new(q + n, &vec![b'"'; n], Esc::None, true)
                } else {
                    Lit::new(q + 1, b"\"", Esc::Back, false)
                };
                if dollars > 0 {
                    lit = lit.hole(&vec![b'{'; dollars], b'}');
                    lit.hole_doubles = dollars == 1 && n < 3;
                }
                Some(lit)
            }
            L::Java => match c {
                b'"' if quotes(b'"') => Some(Lit::new(i + 3, b"\"\"\"", Esc::Back, true)),
                b'"' | b'\'' => Some(Lit::new(i + 1, &[c], Esc::Back, false)),
                _ => None,
            },
            L::Kt => {
                if c == b'\'' {
                    return Some(Lit::new(i + 1, b"'", Esc::Back, false));
                }
                if c == b'`' {
                    // a name such as `it doesn't fail`: it stays, its quotes open nothing
                    let mut lit = Lit::new(i + 1, b"`", Esc::Back, false);
                    lit.blank = false;
                    return Some(lit);
                }
                let d = self.run(i, b'$');
                let q = i + d;
                if self.at(q) != b'"' {
                    return None;
                }
                let mut hole = vec![b'$'; d.max(1)];
                hole.push(b'{');
                Some(if self.run(q, b'"') >= 3 {
                    Lit::new(q + 3, b"\"\"\"", Esc::None, true).hole(&hole, b'}')
                } else {
                    Lit::new(q + 1, b"\"", Esc::Back, false).hole(&hole, b'}')
                })
            }
            L::Swift => {
                let h = self.run(i, b'#');
                let q = i + h;
                if h > 0 && self.at(q) == b'/' {
                    let mut close = vec![b'/'];
                    close.extend(std::iter::repeat_n(b'#', h));
                    return Some(Lit::new(q + 1, &close, Esc::Back, true));
                }
                if self.at(q) != b'"' {
                    return None;
                }
                let n = if self.run(q, b'"') >= 3 { 3 } else { 1 };
                let mut close = vec![b'"'; n];
                close.extend(std::iter::repeat_n(b'#', h));
                let mut hole = vec![b'\\'];
                hole.extend(std::iter::repeat_n(b'#', h));
                hole.push(b'(');
                let mut lit = Lit::new(q + n, &close, Esc::Back, n == 3).hole(&hole, b')');
                lit.hashes = h;
                Some(lit)
            }
            L::Php => match c {
                b'\'' => Some(Lit::new(i + 1, b"'", Esc::Back, true)),
                b'"' | b'`' => Some(Lit::new(i + 1, &[c], Esc::Back, true).hole(b"{$", b'}')),
                b'<' if self.has(i, b"<<<") => self.heredoc(i),
                _ => None,
            },
            L::Sql => match c {
                b'E' | b'e' if self.at(i + 1) == b'\'' && (i == 0 || self.word.1 != i) => {
                    Some(Lit::new(i + 2, b"'", Esc::Back, true))
                }
                b'\'' => Some(Lit::new(i + 1, b"'", Esc::Double, true)),
                b'"' | b'`' => {
                    let mut lit = Lit::new(i + 1, &[c], Esc::Double, false);
                    lit.blank = false;
                    Some(lit)
                }
                _ => None,
            },
            L::Css => match c {
                b'"' | b'\'' => Some(Lit::new(i + 1, &[c], Esc::Back, false)),
                // `url(//host/a.png)`: the address is no comment
                b'(' if self.prev == b'a' && self.b.get(self.word.0..self.word.1).is_some_and(|w| w.eq_ignore_ascii_case(b"url")) => {
                    let quoted = matches!(self.at(i + 1), b'"' | b'\'');
                    (!quoted).then(|| Lit::new(i + 1, b")", Esc::Back, false))
                }
                _ => None,
            },
            L::Html => None,
            L::Zig => match c {
                b'"' | b'\'' => Some(Lit::new(i + 1, &[c], Esc::Back, false)),
                b'\\' if self.at(i + 1) == b'\\' => Some(Lit::new(i + 2, b"\n", Esc::None, true)),
                _ => None,
            },
        }
    }

    fn regex_here(&self) -> bool {
        if self.prev == b'a' {
            let w = self.b.get(self.word.0..self.word.1).unwrap_or(&[]);
            return matches!(w, b"return" | b"typeof" | b"case" | b"in" | b"of" | b"delete" | b"void" | b"throw" | b"yield" | b"await");
        }
        self.prev == 0 || b"(,=:[!&|?{;+-*%~^>".contains(&self.prev)
    }

    /// Offset of the `/` that ends a regex literal on this line.
    fn regex_end(&self, i: usize) -> Option<usize> {
        let mut class = false;
        let mut j = i + 1;
        loop {
            match self.at(j) {
                0 | b'\n' => return None,
                b'\\' => j += 1,
                b'[' => class = true,
                b']' => class = false,
                b'/' if !class => return (j > i + 1).then_some(j),
                _ => {}
            }
            j += 1;
        }
    }

    fn heredoc(&self, i: usize) -> Option<Lit> {
        let mut j = i + 3;
        while matches!(self.at(j), b' ' | b'\t') {
            j += 1;
        }
        let q = matches!(self.at(j), b'"' | b'\'');
        j += usize::from(q);
        let n = self.b.get(j..)?.iter().take_while(|&&c| is_word(c)).count();
        let id = self.b.get(j..j + n).filter(|id| !id.is_empty())?;
        let mut line = self.eol(j) + 1;
        let body = line;
        // the closing name may be indented, and may be followed by `;`, `,` or `)`
        while line < self.b.len() {
            let ws = self.b.get(line..)?.iter().take_while(|&&c| c == b' ' || c == b'\t').count();
            if self.has(line + ws, id) && !is_word(self.at(line + ws + n)) {
                let close = self.b.get(line + ws..line + ws + n)?;
                let mut lit = Lit::new(body, close, Esc::None, true);
                // the name may also stand inside the text: the end is this offset
                lit.hashes = line + ws;
                return Some(lit);
            }
            line = self.eol(line) + 1;
        }
        None
    }

    /// Blanks the text of `lit`; `None` when it does not end (then nothing is a string).
    fn string(&mut self, lit: &Lit, depth: usize) -> Option<usize> {
        if self.lang == L::Php && lit.esc == Esc::None {
            self.text(lit, lit.body, lit.hashes);
            return Some(lit.hashes + lit.close.len());
        }
        if self.lang == L::Ts && lit.close == b"/" {
            let end = self.regex_end(lit.body - 1)?;
            self.text(lit, lit.body, end);
            return Some(end + 1);
        }
        let mut wipes: Vec<(usize, usize)> = Vec::new();
        let mut from = lit.body;
        let mut j = lit.body;
        loop {
            if j >= self.b.len() {
                if self.lang == L::Zig && lit.close == b"\n" {
                    wipes.push((from, j));
                    break;
                }
                self.broken = true;
                return None;
            }
            let c = self.at(j);
            if let Some((open, close)) = &lit.hole
                && self.has(j, open)
                && depth < MAX_DEPTH
                && !self.broken
            {
                if lit.hole_doubles && self.has(j + open.len(), open) {
                    j += 2 * open.len();
                    continue;
                }
                wipes.push((from, j));
                j = self.code(j + open.len(), Some(*close), depth + 1);
                if self.lang == L::Cs {
                    // `$$"""{{x}}"""`: as many closing braces as dollars
                    j += self.run(j, b'}').min(open.len() - 1);
                }
                from = j;
                continue;
            }
            if lit.esc == Esc::Back && c == b'\\' && self.run(j + 1, b'#') >= lit.hashes {
                j += 2 + lit.hashes;
                continue;
            }
            if self.has(j, &lit.close) {
                if lit.esc == Esc::Double && self.has(j + lit.close.len(), &lit.close) {
                    j += 2 * lit.close.len();
                    continue;
                }
                if lit.esc == Esc::None && self.has(j + 1, &lit.close) && self.lang != L::Zig {
                    j += 1;
                    continue;
                }
                wipes.push((from, j));
                j += lit.close.len();
                break;
            }
            if c == b'\n' && !lit.multiline {
                return None;
            }
            j += 1;
        }
        for (a, z) in wipes {
            self.text(lit, a, z);
        }
        Some(j)
    }

    fn text(&mut self, lit: &Lit, a: usize, z: usize) {
        if lit.blank && self.keep == Keep::Code {
            self.wipe(a, z);
        }
    }
}

/// Blanks the test blocks of `code` (a result of `mask`): `test "…" { … }` in Zig. Other languages keep
/// their tests in files of their own: see `test_file`.
pub fn without_tests(lang: &str, code: &str) -> String {
    if lang != "zig" {
        return code.to_owned();
    }
    let mut out: Vec<u8> = code.as_bytes().to_vec();
    let mut inside: Option<usize> = None;
    for (at, line) in line_spans(code) {
        let word = line.strip_prefix("test").is_some_and(|r| r.starts_with([' ', '{', '"']));
        if inside.is_none() && word {
            inside = Some(at);
        }
        if let Some(start) = inside
            && (line.trim_end() == "}" || (word && line.trim_end().ends_with('}')))
        {
            if let Some(r) = out.get_mut(start..at + line.len()) {
                r.iter_mut().filter(|c| **c != b'\n' && **c != b'\r').for_each(|c| *c = b' ');
            }
            inside = None;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| code.to_owned())
}

fn line_spans(s: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut at = 0;
    s.split_inclusive('\n').map(move |l| {
        let start = at;
        at += l.len();
        (start, l)
    })
}

/// True when the path is a test file by the habits of the language.
pub fn test_file(lang: &str, rel: &str) -> bool {
    let rel = rel.replace('\\', "/");
    let mut parts: Vec<&str> = rel.split('/').collect();
    let name = parts.pop().unwrap_or("");
    let stem = name.split('.').next().unwrap_or("");
    let dir = |names: &[&str]| parts.iter().any(|p| names.iter().any(|n| p.eq_ignore_ascii_case(n)));
    if dir(&["test", "tests", "__tests__", "testdata"]) {
        return true;
    }
    match lang {
        "python" => name == "conftest.py" || stem.starts_with("test_") || stem.ends_with("_test"),
        "typescript" | "javascript" => name.contains(".test.") || name.contains(".spec.") || name.contains(".cy.") || dir(&["e2e", "cypress"]),
        "java" => stem.ends_with("Test") || stem.ends_with("Tests") || stem.ends_with("IT"),
        "kotlin" => {
            stem.ends_with("Test") || stem.ends_with("Tests") || stem.ends_with("Spec")
                || parts.iter().any(|p| p.ends_with("Test") && *p != "Test")
        }
        "csharp" => {
            stem.ends_with("Test") || stem.ends_with("Tests")
                || parts.iter().any(|p| p.ends_with(".Test") || p.ends_with(".Tests") || p.ends_with("Tests") || p.ends_with(".Specs"))
        }
        "swift" => stem.ends_with("Tests") || stem.ends_with("Test") || parts.iter().any(|p| p.ends_with("Tests")),
        "php" => stem.ends_with("Test") || stem.ends_with("TestCase"),
        "zig" => stem.starts_with("test_") || stem.ends_with("_test") || name == "tests.zig" || name == "test.zig",
        _ => false,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn strings_and_comments_go_code_stays() {
        // `·` in the expected text stands for one blanked byte
        let cases: &[(&str, &str, &str)] = &[
            ("python", "a = 'x#y'  # c\nb", "a = '···'  ···\nb"),
            ("python", "f\"{a['k']} and {{b}}\"", "f\"{a['·']}··········\""),
            ("python", "r'\\'' + \"\"\"a\n'b\"\"\"", "r'··' + \"\"\"·\n··\"\"\""),
            ("python", "it's = 1\nx = 'a'", "it's = 1\nx = '·'"),
            ("python", "surf'a'", "surf'·'"),
            ("typescript", "`a${f(`b${c}`)}d` // z", "`·${f(`·${c}`)}·` ····"),
            ("typescript", "x = /[/'\"]+/g; y = a / b / c", "x = /······/g; y = a / b / c"),
            ("typescript", "<p>Don't</p>\n<b>'x'</b>", "<p>Don't</p>\n<b>'·'</b>"),
            ("typescript", "return /'/.test(s)", "return /·/.test(s)"),
            ("csharp", "@\"a\\\" + $\"{x:N2}{{y}}\"", "@\"··\" + $\"{x:N2}·····\""),
            ("csharp", "\"\"\"a \"q\" b\"\"\" + 'x'", "\"\"\"·······\"\"\" + '·'"),
            ("csharp", "$$\"\"\"{a} {{b}}\"\"\";", "$$\"\"\"····{{b}}\"\"\";"),
            ("java", "\"\"\"\n a \"b\" \"\"\" + \"\\\"\" /* c */", "\"\"\"\n·······\"\"\" + \"··\" ·······"),
            ("kotlin", "\"${a(\"b\")} $c\" /* x /* y */ z */ d", "\"${a(\"·\")}···\" ················· d"),
            ("kotlin", "\"\"\"\\\"\"\" + 1", "\"\"\"·\"\"\" + 1"),
            ("kotlin", "fun `doesn't`() = 'x' // `", "fun `doesn't`() = '·' ····"),
            ("swift", "#/a\"b/# + 1 // c", "#/···/# + 1 ····"),
            ("swift", "\"\\(f(\"a\"))b\" + #\"x\\\"#", "\"\\(f(\"·\"))·\" + #\"··\"#"),
            ("swift", "\"\"\"\n a\"b\n\"\"\"", "\"\"\"\n····\n\"\"\""),
            ("php", "<p>it's</p><?php $a = \"x{$b['c']}\"; # d\n?>t", "<p>it's</p><?php $a = \"·{$b['·']}\"; ···\n?>·"),
            ("php", "$a = <<<EOT\n EOTX 'q\n EOT;\n$b", "$a = <<<EOT\n········\n EOT;\n$b"),
            ("php", "#[Pure] f(); // a ?> b", "#[Pure] f(); ·····?> b"),
            ("javascript", "`a${f('b')}` // c", "`·${f('·')}` ····"),
            ("css", "a { b: \"x\\\"y\"; /* c */ } // d", "a { b: \"····\"; ······· } ····"),
            ("css", "a{b:url(//h/x.png)}", "a{b:url(·········)}"),
            ("css", "@import \"https://h/x\";", "@import \"···········\";"),
            ("html", "<a b='<i>'>x</a><!-- y\n -->'z'", "<a b='···'>x</a>······\n····'z'"),
            ("html", "<script a>x('<b>')</script>{# c #}{#if d}", "<script a>········</script>·······{#if d}"),
            ("html", "<%# a %><%= b %>@* c *@{{-- d --}}", "········<%= b %>··················"),
            ("sql", "a = 'it''s -- x' -- c\nb \"c'd\" /* e */", "a = '··········' ····\nb \"c'd\" ·······"),
            ("sql", "x = E'a\\'b' and $$ y = 'z' $$", "x = E'····' and $$ y = '·' $$"),
            ("zig", "x = \\\\ab\"c\n;\n'\\'' // d", "x = \\\\····\n;\n'··' ····"),
        ];
        let mut bad: Vec<String> = Vec::new();
        for (lang, src, want) in cases {
            let got = mask(lang, src, Keep::Code);
            // the text before `<?php` is blanked too
            let want = if src.starts_with("<p>it's") { want.replacen("<p>it's</p>", &"·".repeat(11), 1) } else { (*want).to_owned() };
            if got != want.replace('·', " ") { bad.push(format!("{lang}\n  src {src:?}\n  got {got:?}\n want {:?}", want.replace('·', " "))); }
            assert_eq!(got.len(), src.len(), "{lang}: {src}");
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn no_comment_keeps_strings() {
        assert_eq!(mask("java", "f(\"YYYY // x\"); // y", Keep::NoComment), "f(\"YYYY // x\");     ");
        assert_eq!(mask("sql", "'a -- b' -- c", Keep::NoComment), "'a -- b'     ");
    }

    #[test]
    fn offsets_hold_for_wide_text() {
        let src = "x = '日本' # ghi chú\ny = 'Đ'\n";
        let got = mask("python", src, Keep::Code);
        assert_eq!(got.len(), src.len(), "byte length");
        assert_eq!(got.find("y ="), src.find("y ="), "offset of the second line");
    }

    #[test]
    fn odd_input_ends() {
        for lang in ["python", "typescript", "html", "css", "csharp", "java", "kotlin", "swift", "php", "sql", "zig"] {
            for src in ["", "<!--", "<a b='", "<script>", "url(", "\"", "'", "`${", "f\"{", "/*", "\"\\", "$\"{\"{", "<<<", "<?php \"{$", "\"\"\"", "E'", "#\"", "\\\\"] {
                let nested = src.repeat(200);
                assert_eq!(mask(lang, &nested, Keep::Code).len(), nested.len(), "{lang}: {src}");
            }
        }
    }

    #[test]
    fn test_code_is_told_apart() {
        let zig = "fn a() void {}\ntest \"x\" {\n    b();\n}\nfn c() void {}\n";
        assert_eq!(without_tests("zig", zig), "fn a() void {}\n          \n        \n \nfn c() void {}\n");
        for (lang, path, want) in [
            ("python", "src/app/test_io.py", true),
            ("python", "src/app/latest.py", false),
            ("typescript", "src/a.test.ts", true),
            ("java", "src/test/java/A.java", true),
            ("java", "src/main/java/Latest.java", false),
            ("csharp", "Shop.Tests/OrderSpecs.cs", true),
            ("kotlin", "okio/src/commonTest/kotlin/A.kt", true),
            ("swift", "Tests/AppTests/A.swift", true),
            ("php", "tests/OrderTest.php", true),
            ("php", "src/Order.php", false),
        ] {
            assert_eq!(test_file(lang, path), want, "{path}");
        }
    }
}
