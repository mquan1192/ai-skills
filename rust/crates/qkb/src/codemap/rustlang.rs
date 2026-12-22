//! Items of a Rust file: a scan of the item level. Function bodies and macro calls are skipped, macros are not
//! expanded, `mod x;` is not followed.

use super::scan::{Cursor, Style, Tok, blank};
use super::{Sym, clean_sig};
use std::collections::BTreeSet;

struct Scan<'a> {
    c: Cursor<'a>,
    syms: Vec<Sym>,
    uses: BTreeSet<String>,
}

/// Where an item stands.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Module,
    /// `trait` or `impl`.
    Methods,
}

/// The symbols, and true when the file was read only in part.
pub fn symbols(text: &str) -> (Vec<Sym>, bool) {
    let code = blank(text, Style::Rust);
    let s = scan(&code);
    (s.syms, s.c.partial)
}

/// The paths of `use`, and `self::x` for `mod x;`.
pub fn imports(text: &str) -> BTreeSet<String> {
    scan(&blank(text, Style::Rust)).uses
}

fn scan(code: &str) -> Scan<'_> {
    let mut s = Scan { c: Cursor::new(code), syms: Vec::new(), uses: BTreeSet::new() };
    while !s.c.at_end() {
        s.items("", Place::Module);
        if s.c.eat("}") {
            s.c.partial = true;
        }
    }
    s
}

fn join(qual: &str, name: &str) -> String {
    if qual.is_empty() { name.to_owned() } else { format!("{qual}::{name}") }
}

impl<'a> Scan<'a> {
    /// Items up to the `}` of the block (left for the caller) or the end.
    fn items(&mut self, qual: &str, place: Place) {
        while !self.c.at_end() && !self.c.is("}") {
            self.item(qual, place);
        }
    }

    fn block(&mut self, qual: &str, place: Place) {
        self.items(qual, place);
        if !self.c.eat("}") {
            self.c.partial = true;
        }
    }

    fn item(&mut self, qual: &str, place: Place) {
        let first = self.c.peek(0);
        while self.c.is("#") {
            self.c.i += 1;
            let inner = self.c.eat("!");
            if !self.c.is("[") {
                self.c.partial = true;
                return;
            }
            self.c.skip_group();
            if inner {
                return; // `#![…]` belongs to the file or the block
            }
        }
        let head = self.c.peek(0);
        if self.c.eat("pub") && self.c.is("(") {
            self.c.skip_group();
        }
        self.qualifiers();
        let word = self.c.peek(0);
        let next = self.c.peek(1);
        match word.text {
            "fn" => self.function(qual, place, first, head),
            "struct" | "enum" => self.data(qual, first, head),
            "union" if next.is_name() => self.data(qual, first, head),
            "trait" => {
                self.c.i += 1;
                let name = self.name();
                self.seek_body(true);
                let k = self.add(join(qual, name.text), "trait", name, first, head);
                self.scope(k, &join(qual, name.text), Place::Methods);
            }
            "impl" => self.implementation(qual, first, head),
            "mod" => {
                self.c.i += 1;
                let name = self.name();
                if self.c.eat(";") {
                    self.uses.insert(format!("self::{}", name.text));
                    return;
                }
                let k = self.add(join(qual, name.text), "namespace", name, first, head);
                self.scope(k, &join(qual, name.text), Place::Module);
            }
            "type" | "const" | "static" => {
                self.c.i += 1;
                self.c.eat("mut");
                let name = self.name();
                let alias = word.text == "type";
                let mut sig = None;
                while !self.c.at_end() && !self.c.is(";") && !self.c.is("}") {
                    if self.c.is("=") && !alias && sig.is_none() {
                        sig = Some(self.c.text_from(head.at));
                    }
                    self.c.skip();
                }
                let sig = sig.unwrap_or_else(|| self.c.text_from(head.at));
                self.need(";");
                if name.text != "_" {
                    let kind = if alias { "type" } else { "const" };
                    self.push(join(qual, name.text), kind, name, first, sig);
                }
            }
            "use" => {
                self.c.i += 1;
                self.use_tree("");
                self.need(";");
            }
            "extern" if next.text == "crate" => {
                self.c.i += 2;
                let name = self.name();
                self.uses.insert(name.text.to_owned());
                while !self.c.at_end() && !self.c.eat(";") {
                    self.c.i += 1;
                }
            }
            // `extern "C" { … }`, its ABI is read by `qualifiers`
            "{" if self.c.before().text == "\"" || self.c.before().text == "extern" => {
                self.c.i += 1;
                self.block(qual, place);
            }
            "macro_rules" if next.text == "!" => {
                self.c.i += 2;
                self.macro_definition(qual, first, head);
            }
            "macro" if next.is_name() => {
                self.c.i += 1;
                self.macro_definition(qual, first, head);
            }
            ";" => self.c.i += 1,
            _ => self.macro_call(),
        }
    }

    /// `const`, `async`, `unsafe`, `extern "C"`, … in front of an item word.
    fn qualifiers(&mut self) {
        loop {
            let next = self.c.peek(1).text;
            match self.c.peek(0).text {
                "const" if matches!(next, "fn" | "async" | "unsafe" | "extern") => self.c.i += 1,
                "default" | "async" | "unsafe" | "safe" | "auto" if next != "!" && next != ":" => self.c.i += 1,
                "extern" if next != "crate" => {
                    self.c.i += 1;
                    // a raw string has its marks in front of the quote
                    while !self.c.at_end() && matches!(self.c.peek(0).text, "r" | "#") {
                        self.c.i += 1;
                    }
                    if self.c.eat("\"") {
                        self.c.eat("\"");
                        while self.c.is("#") {
                            self.c.i += 1;
                        }
                    }
                }
                _ => return,
            }
        }
    }

    /// The name of an item; `r#type` gives `type`.
    fn name(&mut self) -> Tok<'a> {
        if self.c.is("r") && self.c.peek(1).text == "#" {
            self.c.i += 2;
        }
        if !self.c.peek(0).is_name() && !self.c.is("$") {
            self.c.partial = true;
            return self.c.peek(0);
        }
        self.c.next()
    }

    fn need(&mut self, sign: &str) {
        if !self.c.eat(sign) {
            self.c.partial = true;
        }
    }

    /// Go to the `{` or `;` that ends a head. `body`: a `=` ends it too (`trait A = B;`).
    fn seek_body(&mut self, body: bool) {
        let mut angle = 0usize;
        while !self.c.at_end() {
            let before = self.c.before().text;
            match self.c.peek(0).text {
                ";" | "}" => return,
                // `Array<{ N }>` is an argument
                "{" if angle == 0 || !matches!(before, "<" | "," | "=") => return,
                "=" if body && angle == 0 => return,
                "<" => angle += 1,
                ">" if before != "-" && before != "=" => angle = angle.saturating_sub(1),
                _ => {}
            }
            self.c.skip();
        }
    }

    fn push(&mut self, name: String, kind: &'static str, at: Tok<'_>, first: Tok<'_>, sig: &str) -> usize {
        let end = self.c.before().line;
        self.syms.push(Sym::new(&name, kind, at.line, first.line, end, clean_sig(sig)));
        self.syms.len() - 1
    }

    /// An item whose head ends here.
    fn add(&mut self, name: String, kind: &'static str, at: Tok<'_>, first: Tok<'_>, head: Tok<'_>) -> usize {
        self.push(name, kind, at, first, self.c.text_from(head.at))
    }

    fn set_end(&mut self, k: usize) {
        let end = self.c.before().line;
        if let Some(s) = self.syms.get_mut(k) {
            s.end = end;
        }
    }

    /// The body `{ … }` of a module, trait or impl, or `= …;`.
    fn scope(&mut self, k: usize, qual: &str, place: Place) {
        if self.c.eat("{") {
            self.block(qual, place);
        } else {
            self.seek_body(false);
            self.need(";");
        }
        self.set_end(k);
    }

    fn function(&mut self, qual: &str, place: Place, first: Tok<'a>, head: Tok<'a>) {
        self.c.i += 1;
        let name = self.name();
        self.seek_body(false);
        let kind = match (self.c.is("{"), place) {
            (false, _) => "decl",
            (true, Place::Module) => "func",
            (true, Place::Methods) => "method",
        };
        let k = self.add(join(qual, name.text), kind, name, first, head);
        if self.c.is("{") {
            self.c.skip_group();
        } else {
            self.need(";");
        }
        self.set_end(k);
    }

    fn data(&mut self, qual: &str, first: Tok<'a>, head: Tok<'a>) {
        let kind = match self.c.next().text {
            "struct" => "struct",
            "enum" => "enum",
            _ => "union",
        };
        let name = self.name();
        self.seek_body(false);
        let k = self.add(join(qual, name.text), kind, name, first, head);
        if self.c.is("{") {
            self.c.skip_group();
        } else {
            self.need(";");
        }
        self.set_end(k);
    }

    fn implementation(&mut self, qual: &str, first: Tok<'a>, head: Tok<'a>) {
        let word = self.c.next();
        if self.c.is("<") {
            self.skip_angles();
        }
        let start = self.c.i;
        self.seek_body(false);
        let end = self.c.i;
        self.c.i = start;
        let mut own = start;
        while self.c.i < end {
            match self.c.peek(0).text {
                "where" => break,
                "<" => {
                    self.skip_angles();
                    continue;
                }
                "for" if self.c.peek(1).text != "<" => own = self.c.i + 1,
                _ => {}
            }
            self.c.skip();
        }
        self.c.i = own;
        let name = self.type_name(end).unwrap_or(word);
        self.c.i = end;
        let qual = join(qual, name.text);
        // the check of a map looks for the name on this line
        let k = self.add(qual.clone(), "impl", name, first, head);
        self.scope(k, &qual, Place::Methods);
    }

    /// Last word of the path of a type: `&'a mut a::B<C>` → `B`.
    fn type_name(&mut self, end: usize) -> Option<Tok<'a>> {
        let mut found = None;
        while self.c.i < end {
            let t = self.c.peek(0);
            match t.text {
                "'" => self.c.i += 1, // and the name of the lifetime
                "mut" | "dyn" | "const" | "impl" | "unsafe" => {}
                "<" if found.is_some() => return found,
                "+" | "where" => return found,
                "(" if found.is_some() => return found,
                _ if t.is_name() => {
                    found = Some(t);
                    if self.c.peek(1).text != ":" {
                        return found;
                    }
                }
                _ => {}
            }
            self.c.i += 1;
        }
        found
    }

    fn skip_angles(&mut self) {
        let mut depth = 0usize;
        while !self.c.at_end() {
            let before = self.c.before().text;
            match self.c.peek(0).text {
                "<" => depth += 1,
                ">" if before != "-" && before != "=" => depth -= 1,
                ";" => return,
                _ => {}
            }
            self.c.skip();
            if depth == 0 {
                return;
            }
        }
    }

    fn macro_definition(&mut self, qual: &str, first: Tok<'a>, head: Tok<'a>) {
        let name = self.name();
        let k = self.add(join(qual, name.text), "macro", name, first, head);
        if self.c.is("(") {
            self.c.skip_group();
        }
        let block = self.c.is("{");
        if block || self.c.is("[") {
            self.c.skip_group();
        }
        if !block {
            self.c.eat(";");
        }
        self.set_end(k);
    }

    /// `a::b! { … }`; anything else is not understood.
    fn macro_call(&mut self) {
        let start = self.c.i;
        while self.c.peek(0).is_name() || self.c.is(":") {
            self.c.i += 1;
        }
        if self.c.i > start && self.c.eat("!") {
            if self.c.peek(0).is_name() {
                self.c.i += 1;
            }
            if matches!(self.c.peek(0).text, "(" | "[" | "{") {
                self.c.skip_group();
                self.c.eat(";");
                return;
            }
        }
        self.c.partial = true;
        if self.c.i == start {
            self.c.skip();
        }
    }

    /// One tree of a `use`: `a::{b, c as d}` gives `a::b` and `a::c`.
    fn use_tree(&mut self, prefix: &str) {
        let mut path = prefix.to_owned();
        while !self.c.at_end() {
            match self.c.peek(0).text {
                "{" => {
                    self.c.i += 1;
                    while !self.c.at_end() && !self.c.is("}") {
                        self.use_tree(&path);
                        if !self.c.eat(",") && !self.c.is("}") {
                            self.c.partial = true;
                            return;
                        }
                    }
                    self.need("}");
                    return;
                }
                "as" => self.c.i += 2,
                "," | "}" | ";" => break,
                "r" if self.c.peek(1).text == "#" => self.c.i += 2,
                t => {
                    path.push_str(t);
                    self.c.i += 1;
                }
            }
        }
        let path = path.strip_suffix("::self").unwrap_or(&path);
        if !path.is_empty() {
            self.uses.insert(path.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<String> {
        let (syms, partial) = symbols(text);
        assert!(!partial, "{text}");
        syms.iter().map(|s| format!("{} {} {}-{} | {}", s.kind, s.name, s.begin, s.end, s.sig)).collect()
    }

    #[test]
    fn items_of_every_kind() {
        let text = r##"#![allow(dead_code)]
/// Text with fn no() {} inside.
#[derive(Debug)]
pub(crate) struct Point<T: Copy = u8> {
    x: T,
}
struct Unit;
pub struct Pair(pub u8, u8);
enum Color { Red, Green = 2 }
union Bits { a: u32, b: f32 }
type Row<'a> = &'a [u8];
pub const LIMIT: [u8; 2] = [1, 2];
static mut COUNT: u8 = 0;
const _: () = ();
pub async unsafe fn run<F>(f: F) -> Result<(), E>
where
    F: Fn(u8) -> u8,
{
    fn inner() {}
}
macro_rules! make { ($x:expr) => { fn hidden() {} }; }
make! { fn hidden() {} }
extern "C" { fn puts(s: *const u8) -> i32; static ERR: i32; }
fn r#type() { let s = r#"" fn no() {}"#; let c = '{'; }
mod inner { pub mod deep { pub fn f() {} } }
"##;
        assert_eq!(
            rows(text),
            [
                "struct Point 3-6 | pub(crate) struct Point<T: Copy = u8>",
                "struct Unit 7-7 | struct Unit",
                "struct Pair 8-8 | pub struct Pair(pub u8, u8)",
                "enum Color 9-9 | enum Color",
                "union Bits 10-10 | union Bits",
                "type Row 11-11 | type Row<'a> = &'a [u8]",
                "const LIMIT 12-12 | pub const LIMIT: [u8; 2]",
                "const COUNT 13-13 | static mut COUNT: u8",
                "func run 15-20 | pub async unsafe fn run<F>(f: F) -> Result<(), E> where F: Fn(u8) -> u8,",
                "macro make 21-21 | macro_rules! make",
                "decl puts 23-23 | fn puts(s: *const u8) -> i32",
                "const ERR 23-23 | static ERR: i32",
                "func type 24-24 | fn r#type()",
                "namespace inner 25-25 | mod inner",
                "namespace inner::deep 25-25 | pub mod deep",
                "func inner::deep::f 25-25 | pub fn f()",
            ]
        );
    }

    #[test]
    fn traits_and_impls() {
        let text = "pub trait Shape: Clone {\n    const N: usize = 1;\n    type Out;\n    fn area(&self) -> f64;\n    \
                    fn name(&self) -> u8 { 0 }\n}\nimpl<'a, T: Fn(u8) -> u8> a::Shape for &'a mut b::Square<T> {\n    \
                    #[inline]\n    fn area(&self) -> f64 { 0.0 }\n}\nimpl Square<{ N }> { pub const fn new() -> Self { Self } }\n\
                    impl<F> Shape for F where F: for<'x> Fn(&'x u8) {}\n";
        assert_eq!(
            rows(text),
            [
                "trait Shape 1-6 | pub trait Shape: Clone",
                "const Shape::N 2-2 | const N: usize",
                "type Shape::Out 3-3 | type Out",
                "decl Shape::area 4-4 | fn area(&self) -> f64",
                "method Shape::name 5-5 | fn name(&self) -> u8",
                "impl Square 7-10 | impl<'a, T: Fn(u8) -> u8> a::Shape for &'a mut b::Square<T>",
                "method Square::area 8-9 | fn area(&self) -> f64",
                "impl Square 11-11 | impl Square<{ N }>",
                "method Square::new 11-11 | pub const fn new() -> Self",
                "impl F 12-12 | impl<F> Shape for F where F: for<'x> Fn(&'x u8)",
            ]
        );
    }

    #[test]
    fn use_paths() {
        let found = imports("use std::{fs, io::{self, Read as R}};\npub use a::r#type::*;\nmod next;\nextern crate alloc as a;\nmod x { use super::y; }\n");
        let want = ["a::type::*", "alloc", "self::next", "std::fs", "std::io", "std::io::Read", "super::y"];
        assert_eq!(found.iter().map(String::as_str).collect::<Vec<_>>(), want);
    }

    #[test]
    fn broken_code_is_partial_and_ends() {
        for (text, name) in [
            ("fn a() {}\nfn b() {", "a"),
            ("} fn a() {}", "a"),
            ("struct a { x: u8 }\nwhat is this\nfn b() {}", "a"),
            ("fn a() {}\nimpl", "a"),
            ("fn a() {}\nimpl<", "a"),
            ("fn a() {}\nuse {a, {", "a"),
        ] {
            let (syms, partial) = symbols(text);
            assert!(partial, "{text}");
            assert!(syms.iter().any(|s| s.name == name), "{text}");
        }
    }
}
