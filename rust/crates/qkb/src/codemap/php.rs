//! Declarations of a PHP file: functions, classes, interfaces, traits, enums and their members. Bodies are skipped.

use super::calls::Import;
use super::jvm::Scanned;
use super::scan::{Cursor, Tok};
use super::templates::{self, Kind};
use super::{Sym, clean_sig};

const MODIFIERS: [&str; 9] = ["public", "protected", "private", "static", "final", "abstract", "readonly", "var", "const"];

struct Scan<'a> {
    c: Cursor<'a>,
    syms: Vec<Sym>,
    imports: Vec<Import>,
}

pub fn scan(text: &str) -> Scanned {
    let code = templates::blank(text, Kind::Php);
    let mut s = Scan { c: Cursor::with_signs(&code, "$"), syms: Vec::new(), imports: Vec::new() };
    while !s.c.at_end() {
        s.statement();
    }
    Scanned { syms: s.syms, partial: s.c.partial, imports: s.imports }
}

fn import(alias: &str, module: &str, name: &str) -> Import {
    Import { alias: alias.to_owned(), module: module.to_owned(), name: name.to_owned() }
}

impl<'a> Scan<'a> {
    fn add(&mut self, owner: &str, name: Tok<'a>, kind: &'static str, first: Tok<'a>, sig: &str) -> usize {
        let full = if owner.is_empty() { name.text.to_owned() } else { format!("{owner}::{}", name.text) };
        let end = self.c.before().line.max(name.line);
        self.syms.push(Sym::new(&full, kind, name.line, first.line, end, clean_sig(sig)));
        self.syms.len() - 1
    }

    /// One step outside of classes and functions. A function can stand inside `if (!function_exists(…)) { … }`.
    fn statement(&mut self) {
        let first = self.c.peek(0);
        let first = if first.text == "#" && self.c.peek(1).text == "[" {
            self.attributes();
            first
        } else {
            first
        };
        let start = self.c.peek(0).at;
        while matches!(self.c.peek(0).text, "final" | "abstract" | "readonly") {
            self.c.i += 1;
        }
        let (word, next) = (self.c.peek(0), self.c.peek(1));
        let before = self.c.before().text;
        if matches!(before, ">" | ":" | "\\") {
            self.c.i += 1; // `->class`, `Foo::class`
            return;
        }
        match word.text {
            "namespace" if next.is_name() => {
                self.c.i += 1;
                let path = self.dotted();
                self.imports.push(import("", &path, ""));
            }
            "use" if next.is_name() || next.text == "\\" => {
                self.c.i += 1;
                self.uses();
            }
            "class" | "interface" | "trait" | "enum" if next.is_name() && matches!(self.c.peek(2).text, "{" | "extends" | "implements" | ":") => {
                self.c.i += 1;
                let kind = match word.text {
                    "interface" => "interface",
                    "trait" => "trait",
                    "enum" => "enum",
                    _ => "class",
                };
                self.class(first, start, kind);
            }
            // a class without a name, as a value
            "class" if before == "new" || before == "]" || before == "readonly" => {
                while !self.c.at_end() && !matches!(self.c.peek(0).text, "{" | ";") {
                    self.c.skip();
                }
                if self.c.is("{") {
                    self.c.skip_group();
                }
            }
            "function" => {
                self.c.i += 1;
                self.function("", first, start);
            }
            "const" if next.is_name() => {
                self.c.i += 1;
                self.constant("", first, start);
            }
            "\"" | "'" | "`" => self.c.skip(),
            _ => self.c.i += 1,
        }
    }

    /// `#[A, B(1)]`, any number of them.
    fn attributes(&mut self) {
        while self.c.is("#") && self.c.peek(1).text == "[" {
            self.c.i += 1;
            self.c.skip_group();
        }
    }

    /// `\A\B` → `A.B`
    fn dotted(&mut self) -> String {
        let mut out = String::new();
        loop {
            if self.c.eat("\\") {
                if !out.is_empty() {
                    out.push('.');
                }
            } else if !out.is_empty() && !out.ends_with('.') {
                return out;
            }
            if !self.c.peek(0).is_name() {
                return out;
            }
            out.push_str(self.c.next().text);
        }
    }

    /// `use A\B, C\D as E;`, `use A\{B, C as D};`, `use function A\f;`
    fn uses(&mut self) {
        if matches!(self.c.peek(0).text, "function" | "const") && self.c.peek(1).text != "\\" {
            self.c.i += 1;
        }
        let mut group = String::new();
        while !self.c.at_end() && !matches!(self.c.peek(0).text, ";" | "}") {
            let start = self.c.i;
            if !group.is_empty() && matches!(self.c.peek(0).text, "function" | "const") {
                self.c.i += 1;
            }
            let path = self.dotted();
            if self.c.eat("{") {
                group = path.trim_end_matches('.').to_owned();
                continue;
            }
            let whole = if group.is_empty() { path } else { format!("{group}.{path}") };
            let (module, name) = whole.rsplit_once('.').unwrap_or(("", &whole));
            let local = if self.c.eat("as") { self.c.next().text } else { name };
            if !name.is_empty() {
                self.imports.push(import(local, module, name));
            }
            self.c.eat(",");
            if self.c.i == start {
                self.c.i += 1;
            }
        }
        self.c.eat("}");
    }

    fn class(&mut self, first: Tok<'a>, start: usize, kind: &'static str) {
        let name = self.c.next();
        while !self.c.at_end() && !matches!(self.c.peek(0).text, "{" | ";") {
            self.c.skip();
        }
        let sig = self.c.text_from(start).to_owned();
        let k = self.add("", name, kind, first, &sig);
        if !self.c.eat("{") {
            self.c.partial = true;
            return;
        }
        let mut traits: Vec<String> = Vec::new();
        while !self.c.at_end() && !self.c.is("}") {
            let at = self.c.i;
            self.member(name.text, kind == "interface", &mut traits);
            if self.c.i == at {
                self.c.partial = true;
                self.c.skip();
            }
        }
        if !self.c.eat("}") {
            self.c.partial = true;
        }
        let end = self.c.before().line;
        if let Some(s) = self.syms.get_mut(k) {
            s.end = s.end.max(end);
            if !traits.is_empty() {
                s.sig = clean_sig(&format!("{sig} use {}", traits.join(", ")));
            }
        }
    }

    fn member(&mut self, owner: &str, interface: bool, traits: &mut Vec<String>) {
        if self.c.eat(";") {
            return;
        }
        let first = self.c.peek(0);
        self.attributes();
        let start = self.c.peek(0).at;
        let mut constant = false;
        while MODIFIERS.contains(&self.c.peek(0).text) {
            constant |= self.c.next().text == "const";
            // `private(set)`
            if !constant && self.c.is("(") {
                self.c.skip_group();
            }
        }
        match self.c.peek(0).text {
            _ if constant => self.constant(owner, first, start),
            "function" => {
                self.c.i += 1;
                self.function(owner, first, start);
                if interface && let Some(s) = self.syms.last_mut() {
                    s.kind = "decl".into();
                }
            }
            "use" => {
                self.c.i += 1;
                while !self.c.at_end() && !matches!(self.c.peek(0).text, ";" | "{" | "}") {
                    let path = self.dotted();
                    if path.is_empty() {
                        self.c.i += 1;
                    } else {
                        traits.push(path.rsplit('.').next().unwrap_or("").to_owned());
                    }
                }
                if self.c.is("{") {
                    self.c.skip_group();
                }
            }
            "case" => {
                self.c.i += 1;
                self.constant(owner, first, start);
            }
            // a field: `public ?Order $order = null;`, or with `{ get => …; }`
            _ => {
                while !self.c.at_end() && !matches!(self.c.peek(0).text, ";" | "}") {
                    let hooks = self.c.is("{");
                    self.c.skip();
                    if hooks {
                        return;
                    }
                }
            }
        }
    }

    /// `A = 1, B = 2;`, `string A = 'x';`, `Open;`: the first name.
    fn constant(&mut self, owner: &str, first: Tok<'a>, start: usize) {
        let from = self.c.i;
        while !self.c.at_end() && !matches!(self.c.peek(0).text, "=" | ";" | "}") {
            self.c.skip();
        }
        let name = self.c.before();
        let sig = self.c.text_from(start);
        while !self.c.at_end() && !matches!(self.c.peek(0).text, ";" | "}") {
            self.c.skip();
        }
        if self.c.i > from && name.is_name() {
            self.add(owner, name, "const", first, sig);
        }
    }

    /// From after `function`. Without a name it is a value: its body is skipped.
    fn function(&mut self, owner: &str, first: Tok<'a>, start: usize) {
        self.c.eat("&");
        let name = Some(self.c.peek(0)).filter(|t| t.is_name() && self.c.peek(1).text == "(");
        self.c.i += usize::from(name.is_some());
        while !self.c.at_end() && !matches!(self.c.peek(0).text, "{" | ";" | "}" | ",") {
            self.c.skip();
        }
        let sig = self.c.text_from(start);
        let body = self.c.is("{");
        if body {
            self.c.skip_group();
        }
        let Some(name) = name else { return };
        let kind = match (body, owner.is_empty()) {
            _ if name.text == "__construct" => "ctor",
            (false, _) => "decl",
            (true, true) => "func",
            (true, false) => "method",
        };
        self.add(owner, name, kind, first, sig);
    }
}
