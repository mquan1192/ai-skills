//! Source text with comments and strings blanked, for the scan patterns: same length, same line breaks, so that a byte
//! offset in the result is the offset in the file. A small lexer per language, not a parser.

use crate::mask_lang::{self, Keep};
use qlib::re::flags;
use qlib::re_static;

struct Mask<'a> {
    b: &'a [u8],
    out: Vec<u8>,
}

fn word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c >= 0x80
}

impl Mask<'_> {
    fn at(&self, i: usize) -> u8 {
        self.b.get(i).copied().unwrap_or(0)
    }

    fn starts(&self, i: usize, s: &[u8]) -> bool {
        self.b.get(i..).is_some_and(|r| r.starts_with(s))
    }

    fn blank(&mut self, from: usize, to: usize) {
        let to = to.min(self.out.len());
        for c in self.out.get_mut(from..to).unwrap_or_default() {
            if *c != b'\n' && *c != b'\r' {
                *c = b' ';
            }
        }
    }

    /// The index after the first `end` at or after `i`; the end of the text when there is none.
    fn after(&self, i: usize, end: &[u8]) -> usize {
        let rest = self.b.get(i..).unwrap_or_default();
        rest.windows(end.len()).position(|w| w == end).map_or(self.b.len(), |p| i + p + end.len())
    }

    /// The index after a quoted literal whose body starts at `i`; `lines` = it may hold a line break.
    fn quoted(&self, mut i: usize, quote: u8, lines: bool) -> usize {
        while i < self.b.len() {
            match self.at(i) {
                b'\\' => i += 2,
                b'\n' if !lines => return i,
                c if c == quote => return i + 1,
                _ => i += 1,
            }
        }
        self.b.len()
    }

    fn line_end(&self, i: usize) -> usize {
        self.b.get(i..).unwrap_or_default().iter().position(|c| *c == b'\n').map_or(self.b.len(), |p| i + p)
    }

    /// `/* … */`, nested in Rust.
    fn block_comment(&self, start: usize, nested: bool) -> usize {
        if !nested {
            return self.after(start + 2, b"*/");
        }
        let (mut i, mut depth) = (start + 2, 1);
        while i < self.b.len() && depth > 0 {
            if self.starts(i, b"/*") {
                depth += 1;
                i += 2;
            } else if self.starts(i, b"*/") {
                depth -= 1;
                i += 2;
            } else {
                i += 1;
            }
        }
        i
    }

    /// The start of the word that ends before `i`.
    fn word_start(&self, i: usize) -> usize {
        (0..i).rev().take_while(|k| word(self.at(*k))).last().unwrap_or(i)
    }

    fn prefix(&self, i: usize) -> &[u8] {
        self.b.get(self.word_start(i)..i).unwrap_or_default()
    }

    /// The literal that starts at the double quote `i`.
    fn string(&self, i: usize, lang: &str) -> usize {
        match lang {
            "rust" => {
                let hashes = (0..i).rev().take_while(|k| self.at(*k) == b'#').count();
                if [&b"r"[..], b"br", b"cr"].contains(&self.prefix(i - hashes)) {
                    let mut end = vec![b'"'];
                    end.resize(hashes + 1, b'#');
                    return self.after(i + 1, &end);
                }
                self.quoted(i + 1, b'"', true)
            }
            "cpp" if [&b"R"[..], b"u8R", b"uR", b"UR", b"LR"].contains(&self.prefix(i)) => {
                let open = self.after(i + 1, b"(");
                let delimiter = self.b.get(i + 1..open.saturating_sub(1)).unwrap_or_default();
                let end = [&b")"[..], delimiter, b"\""].concat();
                self.after(open, &end)
            }
            _ => self.quoted(i + 1, b'"', false),
        }
    }

    /// The literal that starts at the single quote `i`; `i + 1` when it is a lifetime or a digit separator.
    fn single(&self, i: usize, lang: &str) -> usize {
        match lang {
            "rust" if self.at(i + 1) != b'\\' => {
                let rest = self.b.get(i + 1..).unwrap_or_default();
                let width = match rest.first() {
                    Some(c) if *c >= 0xf0 => 4,
                    Some(c) if *c >= 0xe0 => 3,
                    Some(c) if *c >= 0xc0 => 2,
                    _ => 1,
                };
                if rest.get(width) == Some(&b'\'') { i + width + 2 } else { i + 1 }
            }
            "cpp" if self.prefix(i).first().is_some_and(u8::is_ascii_digit) && word(self.at(i + 1)) => i + 1,
            _ => self.quoted(i + 1, b'\'', false),
        }
    }

    fn run(mut self, lang: &str) -> Vec<u8> {
        let mut i = 0;
        while i < self.b.len() {
            let end = match self.at(i) {
                b'/' if self.at(i + 1) == b'/' => self.line_end(i),
                b'/' if self.at(i + 1) == b'*' => self.block_comment(i, lang == "rust"),
                b'"' => self.string(i, lang),
                b'`' if lang == "go" => self.after(i + 1, b"`"),
                b'\'' => self.single(i, lang),
                _ => {
                    i += 1;
                    continue;
                }
            };
            if end > i + 1 {
                self.blank(i, end);
            }
            i = end.max(i + 1);
        }
        self.out
    }
}

fn text(bytes: Vec<u8>) -> String {
    // literals start and end at ASCII bytes, so the result is UTF-8 again; the fallback never runs
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// `src` with comments, strings and character literals blanked. For the languages of `q-lang` the quotes stay.
pub fn code_only(lang: &str, src: &str) -> String {
    if mask_lang::knows(lang) {
        return mask_lang::mask(lang, src, Keep::Code);
    }
    text(Mask { b: src.as_bytes(), out: src.as_bytes().to_vec() }.run(lang))
}

re_static!(
    TEST_ATTR,
    r"#(!?)\[\s*(?:cfg\s*\(\s*(?:all\s*\(\s*)?test\b|(?:\w+\s*::\s*)*test\s*[\](])",
    flags::M
);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static qlib::re::StaticRe> {
    vec![&TEST_ATTR]
}

/// The index after the item that starts at `i`: after its `;`, or after its `{ … }`.
fn item_end(b: &[u8], mut i: usize) -> usize {
    let (mut round, mut curly) = (0i32, 0i32);
    while let Some(c) = b.get(i) {
        i += 1;
        match c {
            b'(' | b'[' => round += 1,
            b')' | b']' => round -= 1,
            b'{' => curly += 1,
            b'}' => {
                curly -= 1;
                if curly <= 0 {
                    return i;
                }
            }
            b';' if round <= 0 && curly == 0 => return i,
            _ => {}
        }
    }
    b.len()
}

/// `src` with comments blanked and strings kept: for a pattern that reads the text of a string. Only the languages of
/// `q-lang` have it; for the others the text comes back as it is.
pub fn no_comments(lang: &str, src: &str) -> String {
    mask_lang::mask(lang, src, Keep::NoComment)
}

/// `code` (the result of `code_only`) with the Rust test items blanked: `#[cfg(test)]`, `#[test]`, `#[x::test]`.
pub fn without_tests(code: &str) -> String {
    let mut m = Mask { b: code.as_bytes(), out: code.as_bytes().to_vec() };
    let Some(re) = TEST_ATTR.get() else { return code.to_owned() };
    for hit in re.find_iter(code) {
        let end = if hit.group_str(1) == "!" { code.len() } else { item_end(code.as_bytes(), hit.start()) };
        m.blank(hit.start(), end);
    }
    text(m.out)
}

/// Is the whole file test code, by its path below the project?
pub fn test_file(lang: &str, rel: &str) -> bool {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    match lang {
        "rust" => {
            rel.split('/').rev().skip(1).any(|d| d == "tests")
                || ["test.rs", "tests.rs"].contains(&name)
                || name.ends_with("_test.rs")
                || name.ends_with("_tests.rs")
        }
        "go" => name.ends_with("_test.go"),
        _ => mask_lang::test_file(lang, rel),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(lang: &str, src: &str) -> String {
        let out = code_only(lang, src);
        assert_eq!(out.len(), src.len());
        assert_eq!(out.matches('\n').count(), src.matches('\n').count());
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn rust_literals() {
        assert_eq!(kept("rust", "a /* x /* y */ z */ b // c\nd"), "a b d");
        assert_eq!(kept("rust", "f(\"a \\\" b\", 'c', '\\'', '\"', 'é', b'x') + g"), "f( , , , , , b ) + g");
        assert_eq!(kept("rust", "fn f<'a>(x: &'a str) -> &'static str { x }"), "fn f<'a>(x: &'a str) -> &'static str { x }");
        assert_eq!(kept("rust", "x = r#\"a \" b\"#; y = r\"\\\"; z = \"two\nlines\"; w"), "x = r# ; y = r ; z = ; w");
        assert_eq!(kept("rust", "\"tiếng Việt\" done 日本"), "done 日本");
        assert_eq!(kept("rust", "open \"never closed"), "open");
    }

    #[test]
    fn go_and_cpp_literals() {
        assert_eq!(kept("go", "a := `x // \" ` + \"y\" + 'z' // c"), "a := + +");
        assert_eq!(kept("cpp", "n = 1'000'000; c = 'x'; s = \"a//b\"; t"), "n = 1'000'000; c = ; s = ; t");
        assert_eq!(kept("cpp", "s = R\"x(a )\" \" b)x\"; t = u8R\"(q)\"; v"), "s = R ; t = u8R ; v");
        assert_eq!(kept("cpp", "#error don't\nint a;"), "#error don int a;");
    }

    #[test]
    fn test_items_go() {
        let left = |s: &str| without_tests(&code_only("rust", s)).split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(left("fn a() {}\n#[cfg(test)]\nmod t { fn b() { \"}\"; } }\nfn c() {}"), "fn a() {} fn c() {}");
        assert_eq!(left("#[tokio::test]\nasync fn a(x: [u8; 2]) { b(); }\nfn c() {}"), "fn c() {}");
        assert_eq!(left("#[cfg(test)] use x;\nfn c() {}"), "fn c() {}");
        assert_eq!(left("#[cfg(all(test, unix))]\nmod t {}\n#[cfg(not(test))]\nfn c() {}"), "#[cfg(not(test))] fn c() {}");
        assert_eq!(left("#![cfg(test)]\nfn c() {}"), "");
        assert_eq!(left("#[test_case(1)]\nfn c() {}"), "#[test_case(1)] fn c() {}");
    }

    #[test]
    fn test_paths() {
        assert!(test_file("rust", "a/tests/x.rs") && test_file("rust", "src/tests.rs") && test_file("go", "p/a_test.go"));
        assert!(!test_file("rust", "src/latest.rs") && !test_file("rust", "src/contests/a.rs") && !test_file("go", "a.go"));
    }

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }
}
