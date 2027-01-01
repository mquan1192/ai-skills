//! Comments and literals of Java, Kotlin and PHP → spaces. The code inside a string, `"${name()}"` in Kotlin and
//! `"{$order->id()}"` in PHP, stays: it holds calls. A string with code becomes a bracket, `[ (name()) ]`, so that brackets
//! still match. Line ends stay, and every byte keeps its place.
//!
//! Which literals exist, and where they end, was compared with the scanners of tree-sitter-kotlin and tree-sitter-php.

use super::util::is_word;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Java,
    Kotlin,
    Php,
}

/// Strings inside the code of strings, deeper than this, are read as plain text.
const MAX_DEPTH: usize = 40;

struct Blank<'a> {
    text: &'a str,
    /// Only whole characters are replaced, each by as many ASCII bytes as it had.
    out: Vec<u8>,
    kind: Kind,
}

pub fn blank(text: &str, kind: Kind) -> String {
    let mut b = Blank { text, out: text.as_bytes().to_vec(), kind };
    let start = if kind == Kind::Php { b.html(0) } else { 0 };
    b.code(start, 0);
    String::from_utf8(b.out).unwrap_or_default()
}

fn word_byte(b: Option<u8>) -> bool {
    b.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80)
}

impl Blank<'_> {
    fn at(&self, i: usize) -> Option<u8> {
        self.text.as_bytes().get(i).copied()
    }

    fn starts(&self, i: usize, what: &str) -> bool {
        self.text.as_bytes().get(i..).is_some_and(|t| t.starts_with(what.as_bytes()))
    }

    /// The place of `what` at or after `i`.
    fn find(&self, i: usize, what: &str) -> Option<usize> {
        self.text.get(i..).and_then(|t| t.find(what)).map(|k| i + k)
    }

    fn put(&mut self, i: usize, b: u8) {
        if let Some(slot) = self.out.get_mut(i) {
            *slot = b;
        }
    }

    fn wipe(&mut self, from: usize, to: usize) {
        for b in self.out.iter_mut().take(to).skip(from) {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    }

    fn line_end(&self, i: usize) -> usize {
        self.find(i, "\n").unwrap_or(self.text.len())
    }

    /// Code from `i` to the end of the text, or to the `}` that closes the code of a string (`depth` > 0): its place.
    fn code(&mut self, mut i: usize, depth: usize) -> usize {
        let php = self.kind == Kind::Php;
        let mut braces = 0_usize;
        while let Some(c) = self.at(i) {
            let next = self.at(i + 1);
            i = match c {
                b'}' if depth > 0 && braces == 0 => return i,
                b'{' => {
                    braces += 1;
                    i + 1
                }
                b'}' => {
                    braces = braces.saturating_sub(1);
                    i + 1
                }
                b'/' if next == Some(b'/') => self.line_comment(i),
                b'#' if php && next != Some(b'[') => self.line_comment(i),
                b'/' if next == Some(b'*') => self.block_comment(i),
                b'?' if php && next == Some(b'>') => {
                    let from = self.html(i + 2);
                    self.put(i, b';');
                    self.put(i + 1, b' ');
                    from
                }
                b'"' => self.string(i, i, depth),
                b'$' if self.kind == Kind::Kotlin => {
                    let mut quote = i;
                    while self.at(quote) == Some(b'$') {
                        quote += 1;
                    }
                    if self.at(quote) == Some(b'"') { self.string(i, quote, depth) } else { quote }
                }
                b'\'' => self.plain(i),
                b'`' if php => self.string(i, i, depth),
                b'`' if self.kind == Kind::Kotlin => self.quoted_name(i),
                b'<' if php && self.starts(i, "<<<") => self.heredoc(i, depth),
                _ => i + 1,
            };
        }
        i
    }

    /// Text outside `<?php … ?>`: the place where code begins.
    fn html(&mut self, i: usize) -> usize {
        let mut k = i;
        let end = loop {
            let Some(open) = self.find(k, "<?") else { break self.text.len() };
            let tag = self.text.as_bytes().get(open + 2..open + 5).unwrap_or_default();
            if tag.eq_ignore_ascii_case(b"php") {
                break open + 5;
            }
            if tag.first() == Some(&b'=') {
                break open + 3;
            }
            if tag.first().is_some_and(u8::is_ascii_whitespace) {
                break open + 2;
            }
            k = open + 2;
        };
        self.wipe(i, end);
        end
    }

    fn line_comment(&mut self, i: usize) -> usize {
        let mut end = self.line_end(i);
        if self.kind == Kind::Php {
            // the end of the code ends the comment as well
            end = self.text.get(i..end).and_then(|t| t.find("?>")).map_or(end, |k| i + k);
        }
        self.wipe(i, end);
        end
    }

    fn block_comment(&mut self, i: usize) -> usize {
        let (mut depth, mut k) = (1_usize, i + 2);
        while depth > 0 && self.at(k).is_some() {
            if self.starts(k, "*/") {
                depth -= 1;
                k += 2;
            } else if self.kind == Kind::Kotlin && self.starts(k, "/*") {
                depth += 1;
                k += 2;
            } else {
                k += 1;
            }
        }
        self.wipe(i, k);
        k
    }

    /// `'…'`: a character, or a string of PHP without code.
    fn plain(&mut self, i: usize) -> usize {
        let mut k = i + 1;
        while let Some(c) = self.at(k) {
            match c {
                b'\\' => k += 1,
                b'\'' => {
                    self.wipe(i + 1, k);
                    return k + 1;
                }
                // a quote that nothing closes must not swallow the file
                b'\n' if self.kind != Kind::Php => break,
                _ => {}
            }
            k += 1;
        }
        let k = k.min(self.text.len());
        self.wipe(i, k);
        k
    }

    /// Where code begins in a string at `k`: the place of its `{`.
    fn opens(&self, k: usize, dollars: usize) -> Option<usize> {
        match self.kind {
            Kind::Java => None,
            Kind::Php => {
                if self.starts(k, "{$") {
                    Some(k)
                } else {
                    self.starts(k, "${").then_some(k + 1)
                }
            }
            Kind::Kotlin => {
                let run = (0..dollars).all(|d| self.at(k + d) == Some(b'$'));
                (run && self.at(k + dollars) == Some(b'{')).then_some(k + dollars)
            }
        }
    }

    /// The code inside a string whose `{` stands at `open`: the place after its `}`.
    fn inner(&mut self, open: usize, depth: usize) -> usize {
        self.put(open, b'(');
        let end = self.code(open + 1, depth + 1);
        if self.at(end) == Some(b'}') {
            self.put(end, b')');
        }
        end + 1
    }

    /// A string with `"` or a backtick; `i` is its first byte, which in Kotlin can be a `$` in front of the quote.
    fn string(&mut self, i: usize, quote: usize, depth: usize) -> usize {
        let mark = self.at(quote).unwrap_or(b'"');
        let triple = self.kind != Kind::Php && self.starts(quote, "\"\"\"");
        // `$$"…$${code}…"`
        let dollars = (quote - i).max(1);
        let raw = triple && self.kind == Kind::Kotlin;
        let open = if triple { 3 } else { 1 };
        let lines = triple || self.kind == Kind::Php;
        let mut k = quote + open;
        let mut plain_from = k;
        let mut code = false;
        let mut end = None;
        while let Some(c) = self.at(k) {
            if c == b'\\' && !raw {
                k += 2;
            } else if c == mark && (!triple || self.starts(k, "\"\"\"")) {
                let mut close = k + open;
                // `""""` ends a raw string that ends with a quote
                while raw && self.at(close) == Some(b'"') {
                    close += 1;
                }
                end = Some(close);
                break;
            } else if c == b'\n' && !lines {
                break;
            } else if let Some(brace) = self.opens(k, dollars).filter(|_| depth < MAX_DEPTH) {
                self.wipe(plain_from, brace);
                k = self.inner(brace, depth);
                plain_from = k;
                code = true;
            } else {
                k += 1;
            }
        }
        let k = k.min(self.text.len());
        let Some(end) = end else {
            self.wipe(plain_from, k);
            self.wipe(i, quote + open);
            return k;
        };
        self.wipe(plain_from, end - open);
        self.wipe(i, quote);
        if code {
            self.wipe(quote, quote + open);
            self.wipe(end - open, end);
            self.put(quote, b'[');
            self.put(end - 1, b']');
        }
        end
    }

    /// `` `a name with spaces` `` → one word.
    fn quoted_name(&mut self, i: usize) -> usize {
        let line = self.line_end(i);
        let Some(end) = self.find(i + 1, "`").filter(|e| *e < line) else { return i + 1 };
        let name: Vec<(usize, char)> = self.text.get(i + 1..end).unwrap_or("").char_indices().collect();
        for (k, c) in name {
            if !is_word(c) {
                for b in 0..c.len_utf8() {
                    self.put(i + 1 + k + b, b'_');
                }
            }
        }
        // a name does not begin with a digit
        let digit = self.at(i + 1).is_some_and(|b| b.is_ascii_digit());
        self.put(i, if digit { b'_' } else { b' ' });
        self.put(end, b' ');
        end + 1
    }

    /// `<<<EOT … EOT`, `<<<'EOT' … EOT`
    fn heredoc(&mut self, i: usize, depth: usize) -> usize {
        let mut k = i + 3;
        while matches!(self.at(k), Some(b' ' | b'\t')) {
            k += 1;
        }
        let quote = self.at(k).filter(|q| matches!(q, b'"' | b'\''));
        k += usize::from(quote.is_some());
        let from = k;
        while word_byte(self.at(k)) {
            k += 1;
        }
        let tag = self.text.get(from..k).unwrap_or("").to_owned();
        let line = self.line_end(k);
        let tail = self.text.get(k + usize::from(quote.is_some())..line).unwrap_or("x");
        if tag.is_empty() || !tail.trim().is_empty() {
            return i + 3;
        }
        let (mut k, mut plain_from, mut new_line) = (line, i, false);
        while let Some(c) = self.at(k) {
            if new_line {
                let mut t = k;
                while matches!(self.at(t), Some(b' ' | b'\t')) {
                    t += 1;
                }
                // `EOTX` is text
                if self.starts(t, &tag) && !word_byte(self.at(t + tag.len())) {
                    let end = t + tag.len();
                    self.wipe(plain_from, end);
                    self.put(i, b'[');
                    self.put(end - 1, b']');
                    return end;
                }
            }
            new_line = c == b'\n';
            if quote != Some(b'\'') {
                if c == b'\\' && self.at(k + 1) != Some(b'\n') {
                    k += 2;
                    continue;
                }
                if let Some(brace) = self.opens(k, 1).filter(|_| depth < MAX_DEPTH) {
                    self.wipe(plain_from, brace);
                    k = self.inner(brace, depth);
                    plain_from = k;
                    continue;
                }
            }
            k += 1;
        }
        self.wipe(plain_from, k.min(self.text.len()));
        self.wipe(i, i + 3);
        self.text.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `want` has one space for every run of spaces; what is kept must stand where it stood.
    fn check(kind: Kind, cases: &[(&str, &str)]) {
        for (text, want) in cases {
            let got = blank(text, kind);
            let short: Vec<String> = got.split('\n').map(|l| l.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ")).collect();
            assert_eq!(short.join("\n"), *want, "{text}");
            assert_eq!(got.len(), text.len(), "{text}");
            let moved = got.bytes().zip(text.bytes()).any(|(g, t)| (g.is_ascii_alphanumeric() || t == b'\n') && g != t);
            assert!(!moved, "{text}\n{got}");
        }
    }

    #[test]
    fn java() {
        check(Kind::Java, &[
            ("a /* x /* y */ b // \"c\nd", "a b\nd"),
            ("f(\"a\\\"b\", '\\'', '\"') + g", "f(\" \", ' ', ' ') + g"),
            ("\"\"\"\n  a \"b\" ${c()}\n\"\"\"; x", "\"\"\"\n\n\"\"\"; x"),
            ("\"open\nnext()", "\nnext()"),
        ]);
    }

    #[test]
    fn kotlin() {
        check(Kind::Kotlin, &[
            ("/* a /* b */ c */ d", "d"),
            ("\"a $b ${c(\"d\")} e\" + f", "[ (c(\" \")) ] + f"),
            ("\"\"\"a\\\"\"\"\" + b", "\"\"\" \"\"\" + b"),
            ("$$\"${no()} $${yes()}\"", "[ (yes())]"),
            ("fun `a b-c`() = `1 x`", "fun a_b_c () = _1_x"),
            ("'\"' + \"}\"", "' ' + \" \""),
        ]);
    }

    #[test]
    fn php() {
        check(Kind::Php, &[
            ("<b>f()</b><?php g(); ?> h() <?= $i ?>", "g(); ; $i ;"),
            ("<?php // a ?> b", ";"),
            ("<?php # a\n#[B] c", "\n#[B] c"),
            ("<?php \"a {$b->c('d')} $e\"", "[ ($b->c(' ')) ]"),
            ("<?php 'a\n{$b}' . x", "'\n' . x"),
            ("<?php f(<<<EOT\n EOTX {$a->b()}\n  EOT); g()", "f([\n($a->b())\n]); g()"),
            ("<?php <<<'X'\n{$a()}\nX;", "[\n\n];"),
        ]);
    }

    #[test]
    fn deep_and_open_strings_end() {
        for kind in [Kind::Java, Kind::Kotlin, Kind::Php] {
            for text in ["\"${".repeat(3000), "\"{$".repeat(3000), "/* /*".repeat(500), "`a".to_owned(), "<<<A\n{$".to_owned(), "\"é\\".to_owned(), "'é".to_owned()] {
                let text = format!("<?php {text}");
                assert_eq!(blank(&text, kind).len(), text.len());
            }
        }
    }
}
