//! Declarations of a Go file: a scan of the package level. Function bodies and values are skipped.

use super::scan::{Cursor, Style, Tok, blank};
use super::util::sl;
use super::{Sym, clean_sig};
use std::collections::BTreeSet;

struct Scan<'a> {
    c: Cursor<'a>,
    source: &'a str,
    syms: Vec<Sym>,
    imports: BTreeSet<String>,
}

/// The symbols, and true when the file was read only in part.
pub fn symbols(text: &str) -> (Vec<Sym>, bool) {
    let code = blank(text, Style::Go);
    let s = scan(text, &code);
    (s.syms, s.c.partial)
}

pub fn imports(text: &str) -> BTreeSet<String> {
    scan(text, &blank(text, Style::Go)).imports
}

fn scan<'a>(source: &'a str, code: &'a str) -> Scan<'a> {
    let mut s = Scan { c: Cursor::new(code), source, syms: Vec::new(), imports: BTreeSet::new() };
    while !s.c.at_end() {
        let first = s.c.next();
        match first.text {
            "package" => s.c.i += 1,
            "import" => s.specs(first, Scan::import),
            "func" => s.function(first),
            "type" => s.specs(first, Scan::type_spec),
            "const" => s.specs(first, |s, first| s.values(first, "const")),
            "var" => s.specs(first, |s, first| s.values(first, "var")),
            ";" => {}
            _ => {
                s.c.partial = true;
                s.c.i -= 1;
                s.c.skip();
            }
        }
    }
    s
}

impl<'a> Scan<'a> {
    /// One spec, or a list in brackets. `first`: where the declaration starts; a spec of a list starts at its name.
    fn specs(&mut self, first: Tok<'a>, one: fn(&mut Self, Tok<'a>)) {
        if !self.c.eat("(") {
            return one(self, first);
        }
        while !self.c.at_end() && !self.c.is(")") {
            if self.c.eat(";") {
                continue;
            }
            let start = self.c.i;
            one(self, self.c.peek(0));
            if self.c.i == start {
                self.c.partial = true;
                self.c.skip();
            }
        }
        if !self.c.eat(")") {
            self.c.partial = true;
        }
    }

    /// Does a statement end in front of the present token? Go ends it at a line end after a word, a literal or a
    /// closing bracket.
    fn ends(&self) -> bool {
        let (before, now) = (self.c.before(), self.c.peek(0));
        // a point ends a number such as `1.`; see `selector`
        let value = before.is_word() || matches!(before.text, "." | ")" | "]" | "}" | "\"" | "`" | "'");
        self.c.at_end()
            || matches!(now.text, ";" | ")" | "}" | "]")
            || (now.line > before.line && value && !self.selector())
    }

    /// `a.` at a line end goes on with the next line; `1.` does not.
    fn selector(&self) -> bool {
        self.c.before().text == "." && !self.c.back(2).text.starts_with(|c: char| c.is_ascii_digit())
    }

    fn seek_end(&mut self) {
        while !self.ends() {
            self.c.skip();
        }
    }

    /// Go to the body of a function or the end of the statement; `struct{…}` and `interface{…}` are types.
    fn seek_body(&mut self) {
        while !self.ends() {
            if self.c.is("{") && !matches!(self.c.before().text, "struct" | "interface") {
                return;
            }
            self.c.skip();
        }
    }

    fn add(&mut self, name: &str, kind: &'static str, at: Tok<'a>, first: Tok<'a>, sig: &str) -> usize {
        let end = self.c.before().line;
        self.syms.push(Sym::new(name, kind, at.line, first.line, end, clean_sig(sig)));
        self.syms.len() - 1
    }

    fn name(&mut self) -> Option<Tok<'a>> {
        if self.c.peek(0).is_name() {
            return Some(self.c.next());
        }
        self.c.partial = true;
        None
    }

    fn import(&mut self, _: Tok<'a>) {
        if self.c.peek(0).is_name() || self.c.is(".") {
            self.c.i += 1;
        }
        let open = self.c.next();
        if !matches!(open.text, "\"" | "`") {
            self.c.partial = true;
            return;
        }
        let close = self.c.next();
        self.imports.insert(sl(self.source, open.end(), close.at).to_owned());
    }

    fn function(&mut self, first: Tok<'a>) {
        let mut receiver = "";
        if self.c.is("(") {
            // `(s *Server[T])`: the last word outside the type arguments
            let end = {
                let start = self.c.i;
                self.c.skip_group();
                std::mem::replace(&mut self.c.i, start + 1)
            };
            while self.c.i + 1 < end && !self.c.is("[") {
                let t = self.c.next();
                if t.is_name() {
                    receiver = t.text;
                }
            }
            self.c.i = end;
        }
        let Some(name) = self.name() else { return };
        self.seek_body();
        let sig = self.c.text_from(first.at);
        let body = self.c.is("{");
        if body {
            self.c.skip_group();
        }
        let full = if receiver.is_empty() { name.text.to_owned() } else { format!("{receiver}.{}", name.text) };
        let kind = match (body, receiver.is_empty()) {
            (false, _) => "decl",
            (true, true) => "func",
            (true, false) => "method",
        };
        self.add(&full, kind, name, first, sig);
    }

    fn type_spec(&mut self, first: Tok<'a>) {
        let Some(name) = self.name() else { return };
        if self.c.is("[") {
            self.type_parameters();
        }
        let head = sl(self.c.code, name.at, self.c.before().end());
        let kind = match self.c.peek(0).text {
            "struct" => "struct",
            "interface" => "interface",
            _ => "type",
        };
        if kind == "type" {
            self.seek_end();
            let sig = format!("type {}", self.c.text_from(name.at));
            self.add(name.text, kind, name, first, &sig);
            return;
        }
        let sig = format!("type {head} {kind}");
        self.c.i += 1;
        let k = self.add(name.text, kind, name, first, &sig);
        if kind == "interface" && self.c.eat("{") {
            self.interface(name.text);
        } else {
            self.c.skip();
        }
        // a type that goes on, such as a conversion, does not exist here
        let end = self.c.before().line;
        if let Some(s) = self.syms.get_mut(k) {
            s.end = end;
        }
    }

    /// `[T any]`; an array type `[4]int` or `[]int` stays for the caller.
    fn type_parameters(&mut self) {
        let inner = (self.c.peek(1), self.c.peek(2));
        if inner.0.is_name() && inner.1.text != "]" && inner.1.text != "." {
            self.c.skip_group();
        }
    }

    /// The methods of an interface; embedded types and unions are not listed.
    fn interface(&mut self, owner: &str) {
        while !self.c.at_end() && !self.c.is("}") {
            if self.c.eat(";") {
                continue;
            }
            let first = self.c.next();
            if first.is_name() && first.text != "func" && self.c.is("(") {
                self.seek_body();
                self.add(&format!("{owner}.{}", first.text), "decl", first, first, self.c.text_from(first.at));
            } else {
                self.seek_end();
            }
        }
        if !self.c.eat("}") {
            self.c.partial = true;
        }
    }

    /// `A, B T = 1, 2`
    fn values(&mut self, first: Tok<'a>, kind: &'static str) {
        let mut names = Vec::new();
        while let Some(n) = self.name() {
            names.push(n);
            if !self.c.eat(",") {
                break;
            }
        }
        let typed = self.c.i;
        while !self.ends() && !self.c.is("=") {
            self.c.skip();
        }
        let of = if self.c.i > typed { sl(self.c.code, self.c.back(self.c.i - typed).at, self.c.before().end()) } else { "" };
        self.seek_end();
        for n in names.iter().filter(|n| n.text != "_") {
            self.add(n.text, kind, *n, first, &format!("{kind} {} {of}", n.text));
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
    fn functions_and_types() {
        let text = "package p\n\nfunc Map[T any, U any](in []T, f func(T) U) (out []U) {\n\treturn nil\n}\n\
                    func (s *Server[K, V]) Run(o interface{ Do() }) struct{} {\n\ts := `}` + \"}\"\n}\nfunc (Server) Stop() {}\n\
                    func asm(x int) int\ntype (\n\tServer[K comparable, V any] struct {\n\t\ta int\n\t}\n\tID = string\n)\n\
                    type Reader interface {\n\tio.Closer\n\tRead(p []byte) (n int, err error)\n\t~int | ~string\n}\ntype Grid [4]int\ntype Fn func(a int) error\n";
        assert_eq!(
            rows(text),
            [
                "func Map 3-5 | func Map[T any, U any](in []T, f func(T) U) (out []U)",
                "method Server.Run 6-8 | func (s *Server[K, V]) Run(o interface{ Do() }) struct{}",
                "method Server.Stop 9-9 | func (Server) Stop()",
                "decl asm 10-10 | func asm(x int) int",
                "struct Server 12-14 | type Server[K comparable, V any] struct",
                "type ID 15-15 | type ID = string",
                "interface Reader 17-21 | type Reader interface",
                "decl Reader.Read 19-19 | Read(p []byte) (n int, err error)",
                "type Grid 22-22 | type Grid [4]int",
                "type Fn 23-23 | type Fn func(a int) error",
            ]
        );
    }

    #[test]
    fn constants_and_variables() {
        let text = "package p\nconst (\n\tA = iota\n\tB\n\tC, _ uint8 = 1., 2\n\tD = 0.\n\tE = 'x'\n)\nvar page = `one\ntwo` + \"x\"\n\
                    var m = map[string]int{\n\t\"a\": 1,\n}\nvar x = a.\n\tb\nvar f = func() {\n\tvar no = 1\n}\n";
        assert_eq!(
            rows(text),
            [
                "const A 3-3 | const A",
                "const B 4-4 | const B",
                "const C 5-5 | const C uint8",
                "const D 6-6 | const D",
                "const E 7-7 | const E",
                "var page 9-10 | var page",
                "var m 11-13 | var m",
                "var x 14-15 | var x",
                "var f 16-18 | var f",
            ]
        );
    }

    #[test]
    fn import_paths() {
        let found = imports("package p\nimport \"fmt\"\nimport (\n\t. \"a/b\"\n\t_ `c`; d \"e.org/d\" // \"no\"\n)\nvar s = \"import\"\n");
        assert_eq!(found.iter().map(String::as_str).collect::<Vec<_>>(), ["a/b", "c", "e.org/d", "fmt"]);
    }

    #[test]
    fn broken_code_is_partial_and_ends() {
        for text in ["func a() {}\nfunc b() {", "func a() {}\n}", "func a() {}\ntype (", "func a() {}\nimport x", "func a() {}\nvar 1"] {
            let (syms, partial) = symbols(text);
            assert!(partial, "{text}");
            assert_eq!(syms.first().map(|s| s.name.as_str()), Some("a"), "{text}");
        }
    }
}
