//! The elements of an HTML or JSX source with their attributes and parents, for the rules QL26-QL31.
//!
//! HTML goes through the parser of `qlib`. JSX is read by a small lexer that knows strings, templates, comments, regular
//! expressions and `{…}` nesting, so markup inside a JS string is not taken for an element. A file it cannot follow
//! to the end gives no elements at all: these rules rather stay silent than guess.

use super::Lang;
use qlib::html::{self, Token};
use qlib::text;

const VOID: &[&str] =
    &["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr"];
/// Deeper nesting than this is not read (no recursion without a limit).
const DEEPEST: usize = 150;

pub struct Attr {
    /// Lower case, without a binding prefix (`:id`, `v-bind:id`, `[id]` -> `id`). An event is `on` + its name in every
    /// notation (`onClick`, `@click`, `v-on:click.prevent`, `(click)` -> `onclick`); `htmlFor` is `for`, `className` `class`.
    pub name: String,
    pub value: String,
    /// The value is code or a template placeholder: only known when the page runs.
    pub dynamic: bool,
}

pub struct Element {
    pub line: usize,
    /// As written in JSX (`Label` is a component, `label` an element), lower case in HTML.
    pub name: String,
    pub attrs: Vec<Attr>,
    /// Attributes come from elsewhere (`{...props}`, `v-bind="…"`, `<html {{ attrs }}>`): nothing can be called missing.
    pub spread: bool,
    pub parent: Option<usize>,
    /// The code of an HTML `<script>`; empty for every other element.
    pub script: String,
}

impl Element {
    pub fn get(&self, name: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| a.name == name)
    }

    /// The attribute is there and not empty.
    pub fn filled(&self, name: &str) -> bool {
        self.get(name).is_some_and(|a| a.dynamic || !text::strip(&a.value).is_empty())
    }

    pub fn is_component(&self) -> bool {
        self.name.contains('.') || self.name.starts_with(|c: char| c.is_ascii_uppercase())
    }
}

pub fn read(path: &str, lang: Lang, raw: &str) -> Vec<Element> {
    let low = path.to_lowercase();
    let file = low.rsplit(['/', '\\']).next().unwrap_or("");
    match lang {
        Lang::Css => Vec::new(),
        Lang::Html => from_html(raw),
        // `<T>x` is a type assertion in .ts: such a file cannot hold JSX. Markup in a test is shown to nobody.
        Lang::Jsx if [".ts", ".mts"].iter().any(|e| low.ends_with(e)) => Vec::new(),
        Lang::Jsx if file.contains(".test.") || file.contains(".spec.") || low.contains("__tests__") => Vec::new(),
        Lang::Jsx => from_jsx(raw),
    }
}

fn placeholder(s: &str) -> bool {
    ["{{", "{%", "<%", "<?", "${"].iter().any(|p| s.contains(p))
}

// ---------------------------------------------------------------------------------------------- HTML
fn from_html(raw: &str) -> Vec<Element> {
    let (mut out, mut open): (Vec<Element>, Vec<usize>) = (Vec::new(), Vec::new());
    for (line, token) in html::scan(raw).unwrap_or_default() {
        match token {
            Token::Start { tag, attrs, self_closing } => {
                let mut e = Element { line, name: tag, attrs: Vec::new(), spread: false, parent: open.last().copied(), script: String::new() };
                for (name, value) in attrs {
                    html_attr(&mut e, &name, value.unwrap_or_default());
                }
                if !self_closing && !VOID.contains(&e.name.as_str()) {
                    open.push(out.len());
                }
                out.push(e);
            }
            Token::End(tag) => {
                if let Some(at) = open.iter().rposition(|i| out.get(*i).is_some_and(|e| e.name == tag)) {
                    open.truncate(at);
                }
            }
            Token::Text(t) => {
                if let Some(e) = open.last().and_then(|i| out.get_mut(*i)).filter(|e| e.name == "script") {
                    e.script.push_str(&t);
                }
            }
            Token::Comment(_) => {}
        }
    }
    out
}

fn html_attr(e: &mut Element, name: &str, value: String) {
    let strip = |prefixes: &[&str]| prefixes.iter().find_map(|p| name.strip_prefix(p));
    if placeholder(name) || matches!(name, "v-bind" | "x-bind" | "v-on" | "th:attr") {
        e.spread = true;
        return;
    }
    let bracket = name.strip_prefix('[').and_then(|n| n.strip_suffix(']'));
    let event = strip(&["v-on:", "x-on:", "@"]).or_else(|| name.strip_prefix('(').and_then(|n| n.strip_suffix(')')));
    if let Some(event) = event {
        let (event, modifiers) = event.split_once('.').unwrap_or((event, ""));
        // a click outside the element or on a bare backdrop, or only stopped here, asks nothing of the element
        let elsewhere = modifiers.split('.').any(|m| matches!(m, "outside" | "away" | "self"));
        if !elsewhere && !text::strip(&value).is_empty() {
            e.attrs.push(Attr { name: format!("on{event}"), value, dynamic: true });
        }
        return;
    }
    let bound = strip(&["v-bind:", "x-bind:", ":", "th:"]).or(bracket);
    let name = bound.map_or(name, |b| b.strip_prefix("attr.").unwrap_or(b));
    let dynamic = bound.is_some() || placeholder(&value);
    e.attrs.push(Attr { name: if name == "htmlfor" { "for" } else { name }.to_owned(), value, dynamic });
}

// ---------------------------------------------------------------------------------------------- JSX
struct Lexer<'a> {
    s: &'a str,
    out: Vec<Element>,
    open: Vec<usize>,
    /// The start of the line last asked for: `(offset, line)`.
    mark: (usize, usize),
}

fn from_jsx(raw: &str) -> Vec<Element> {
    let mut l = Lexer { s: raw, out: Vec::new(), open: Vec::new(), mark: (0, 1) };
    match l.code(0, 0) {
        Some(end) if end >= raw.len() => l.out,
        _ => Vec::new(),
    }
}

fn is_name(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$') || c >= 0x80
}

/// A word after which an expression starts, so `<` opens an element and `/` a regular expression.
fn starts_value(word: &str) -> bool {
    matches!(word, "return" | "default" | "yield" | "await" | "case" | "else" | "do" | "typeof" | "in" | "of")
}

impl Lexer<'_> {
    fn at(&self, i: usize) -> Option<u8> {
        self.s.as_bytes().get(i).copied()
    }

    fn cut(&self, from: usize, to: usize) -> &str {
        self.s.get(from..to).unwrap_or("")
    }

    fn skip(&self, from: usize, f: impl Fn(u8) -> bool) -> usize {
        from + self.s.as_bytes().iter().skip(from).take_while(|c| f(**c)).count()
    }

    /// The offset after the next `what`, or the end.
    fn after(&self, from: usize, what: &str) -> usize {
        self.s.get(from..).and_then(|s| s.find(what)).map_or(self.s.len(), |p| from + p + what.len())
    }

    fn line(&mut self, i: usize) -> usize {
        let (from, line) = if self.mark.0 <= i { self.mark } else { (0, 1) };
        let line = line + self.s.as_bytes().iter().skip(from).take(i - from).filter(|c| **c == b'\n').count();
        self.mark = (i, line);
        line
    }

    /// White space and comments from `i`.
    fn gap(&self, mut i: usize) -> usize {
        loop {
            i = self.skip(i, |c| c.is_ascii_whitespace());
            match (self.at(i), self.at(i + 1)) {
                (Some(b'/'), Some(b'/')) => i = self.skip(i, |c| c != b'\n'),
                (Some(b'/'), Some(b'*')) => i = self.after(i + 2, "*/"),
                _ => return i,
            }
        }
    }

    /// Read JS from `i` to the `}` that closes it and return the offset after it (or the end of the text).
    /// `None` = the text cannot be followed.
    fn code(&mut self, mut i: usize, depth: usize) -> Option<usize> {
        if depth > DEEPEST {
            return None;
        }
        let mut braces = 0_usize;
        // does an expression start here (after `(`, `=`, `return` …), not go on (after a name, `)`)?
        let mut value = true;
        loop {
            i = self.gap(i);
            let Some(c) = self.at(i) else { return Some(i) };
            match c {
                b'"' | b'\'' => (i, value) = (self.quoted(i, c), false),
                b'`' => (i, value) = (self.template(i + 1, depth)?, false),
                b'/' if value => (i, value) = (self.regex(i), false),
                b'<' if value && self.at(i + 1).is_some_and(|c| c.is_ascii_alphabetic() || c == b'>') => {
                    match self.element(i, depth + 1)? {
                        Some(end) => (i, value) = (end, false),
                        None => i += 1,
                    }
                }
                b'{' => (i, braces, value) = (i + 1, braces + 1, true),
                b'}' if braces == 0 => return Some(i + 1),
                b'}' => (i, braces, value) = (i + 1, braces - 1, true),
                _ if is_name(c) => {
                    let end = self.skip(i, is_name);
                    value = starts_value(self.cut(i, end));
                    i = end;
                }
                b'>' => {
                    // of `=>`; a plain `>` compares or closes a type
                    value = i > 0 && self.at(i - 1) == Some(b'=');
                    i += 1;
                }
                _ => {
                    value = !matches!(c, b')' | b']');
                    i += 1;
                }
            }
        }
    }

    /// The end of a string that opens at `i`; a string stops at the end of its line at the latest.
    fn quoted(&self, i: usize, quote: u8) -> usize {
        let mut k = i + 1;
        while let Some(c) = self.at(k) {
            match c {
                b'\\' => k += 1,
                b'\n' => return k,
                _ if c == quote => return k + 1,
                _ => {}
            }
            k += 1;
        }
        k
    }

    fn regex(&self, i: usize) -> usize {
        let (mut k, mut class) = (i + 1, false);
        while let Some(c) = self.at(k) {
            match c {
                b'\\' => k += 1,
                b'\n' => return i + 1, // a division after all
                b'[' => class = true,
                b']' => class = false,
                b'/' if !class => return k + 1,
                _ => {}
            }
            k += 1;
        }
        i + 1
    }

    /// The end of a template literal whose text starts at `i`; code in `${…}` is read as code.
    fn template(&mut self, mut i: usize, depth: usize) -> Option<usize> {
        while let Some(c) = self.at(i) {
            i = match c {
                b'\\' => i + 2,
                b'`' => return Some(i + 1),
                b'$' if self.at(i + 1) == Some(b'{') => self.code(i + 2, depth + 1)?,
                _ => i + 1,
            };
        }
        None
    }

    /// The element at `i` with its children: the offset after it. `Some(None)` = `<` opens no element here (a type
    /// parameter); `None` = the text cannot be followed.
    fn element(&mut self, i: usize, depth: usize) -> Option<Option<usize>> {
        if depth > DEEPEST {
            return None;
        }
        let end = self.skip(i + 1, |c| is_name(c) || matches!(c, b'-' | b'.' | b':'));
        let name = self.cut(i + 1, end).to_owned();
        // <Select<Item> items={…}>
        let after = self.gap(if self.at(end) == Some(b'<') { self.type_arguments(end)? } else { end });
        let generic = name.len() == 1 && name.starts_with(|c: char| c.is_ascii_uppercase());
        if self.at(after) == Some(b',')
            || self.cut(after, after + 8) == "extends "
            || (generic && self.at(end) == Some(b'>'))
        {
            return Some(None);
        }
        let (me, line) = (self.out.len(), self.line(i));
        let parent = self.open.last().copied();
        self.out.push(Element { line, name, attrs: Vec::new(), spread: false, parent, script: String::new() });
        self.open.push(me);
        let mut k = after;
        let children = loop {
            k = self.gap(k);
            match self.at(k)? {
                b'>' => break true,
                b'/' if self.at(k + 1) == Some(b'>') => break false,
                b'{' => {
                    // {...props}
                    k = self.code(k + 1, depth + 1)?;
                    self.out.get_mut(me)?.spread = true;
                }
                c if is_name(c) => {
                    let end = self.skip(k, |c| is_name(c) || matches!(c, b'-' | b':' | b'.'));
                    let name = self.cut(k, end).to_lowercase();
                    let equals = self.gap(end);
                    let (mut value, mut dynamic) = (String::new(), false);
                    k = end;
                    if self.at(equals) == Some(b'=') {
                        let from = self.gap(equals + 1);
                        (k, value, dynamic) = self.attr_value(from, depth)?;
                    }
                    let name = match name.as_str() {
                        "htmlfor" => "for".to_owned(),
                        "classname" => "class".to_owned(),
                        _ => name,
                    };
                    self.out.get_mut(me)?.attrs.push(Attr { name, value, dynamic });
                }
                _ => return None,
            }
        };
        let end = if children { self.children(k + 1, depth)? } else { k + 2 };
        self.open.pop();
        Some(Some(end))
    }

    /// The end of `<A, B<C>>` at `i`.
    fn type_arguments(&self, i: usize) -> Option<usize> {
        let mut depth = 0_usize;
        for (k, c) in self.s.as_bytes().iter().enumerate().skip(i).take(2000) {
            match c {
                b'<' => depth += 1,
                b'>' if self.at(k.saturating_sub(1)) != Some(b'=') => depth = depth.saturating_sub(1),
                _ => {}
            }
            if depth == 0 {
                return Some(k + 1);
            }
        }
        None
    }

    /// `(end, value, is it code?)` of the attribute value at `i`.
    fn attr_value(&mut self, i: usize, depth: usize) -> Option<(usize, String, bool)> {
        match self.at(i)? {
            q @ (b'"' | b'\'') => {
                let end = self.after(i + 1, if q == b'"' { "\"" } else { "'" });
                Some((end, self.cut(i + 1, end - 1).to_owned(), false))
            }
            b'{' => {
                let end = self.code(i + 1, depth + 1)?;
                let inner = text::strip(self.cut(i + 1, end - 1));
                let plain = ['"', '\'', '`'].iter().find_map(|q| inner.strip_prefix(*q)?.strip_suffix(*q));
                match plain.filter(|p| !p.contains(['"', '\'', '`']) && !p.contains("${")) {
                    Some(p) => Some((end, p.to_owned(), false)),
                    None => Some((end, inner.to_owned(), true)),
                }
            }
            b'<' => self.element(i, depth + 1)?.map(|end| (end, String::new(), true)),
            _ => None,
        }
    }

    /// The offset after the closing tag of the element whose children start at `i`.
    fn children(&mut self, mut i: usize, depth: usize) -> Option<usize> {
        loop {
            i = self.skip(i, |c| c != b'<' && c != b'{');
            if self.at(i)? == b'{' {
                i = self.code(i + 1, depth + 1)?;
            } else if self.at(self.gap(i + 1)) == Some(b'/') {
                return Some(self.after(i, ">"));
            } else {
                i = self.element(i, depth + 1)?.unwrap_or(i + 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(path: &str, raw: &str) -> String {
        let lang = if path.ends_with("html") { Lang::Html } else { Lang::Jsx };
        let all = read(path, lang, raw);
        let one = |e: &Element| {
            let up = e.parent.and_then(|p| all.get(p)).map_or("", |p| p.name.as_str());
            format!("{}<{}:{}", e.name, up, e.line)
        };
        all.iter().map(one).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn jsx_elements_and_not_strings() {
        let src = "// it's <a>\nconst s = '<b>', re = /<i>[/']/g, t = `<u>${x ? <p/> : \"\"}</u>`;\nfunction A<T>(x: T) {\n\
                   if (a < b || c <d) return <ul id='x'>{list.map((x) => { return <li key={x.y}>Don't {x}</li>; })}</ul>;\n\
                   return (\n<>\n  <F.G icon={<Icon/>} {...p}><input/></F.G> </>);\n}";
        assert_eq!(names("a.tsx", src), "p<:2 ul<:4 li<ul:4 <:6 F.G<:7 Icon<F.G:7 input<F.G:7");
        assert_eq!(names("a.tsx", "x = <A<B<C>, (d) => E> f={1}><b/></A>"), "A<:1 b<A:1");
        // generics; a file that breaks off gives nothing
        assert_eq!(
            names("a.tsx", "const f = <T,>(x: T) => <b/>; const g = <T extends X>(x) => 1; type H = <T>(x: T) => T"),
            "b<:1"
        );
        assert_eq!(names("a.jsx", "const a = <div><p></div>"), "");
        assert_eq!(names("a.test.jsx", "const a = <div/>"), "");
        assert_eq!(names("a.ts", "const a = <any>b"), "");
        assert_eq!(names("a.js", &"(<b>{".repeat(5000)), "");
    }

    #[test]
    fn attribute_names_and_values() {
        let list = |path: &str, raw: &str| -> Vec<String> {
            let lang = if path == "h" { Lang::Html } else { Lang::Jsx };
            let all = read(path, lang, raw);
            let show = |a: &Attr| format!("{}={}{}", a.name, a.value, if a.dynamic { "*" } else { "" });
            all.iter().flat_map(|e| e.attrs.iter().map(show).chain(e.spread.then(|| "...".to_owned()))).collect()
        };
        let jsx =
            "x = <label htmlFor={'a'} className=\"b\" tabIndex={0} onClick={() => { a({b: {c: 1}}) }} data-x {...p}/>";
        assert_eq!(
            list("j", jsx),
            ["for=a", "class=b", "tabindex=0*", "onclick=() => { a({b: {c: 1}}) }*", "data-x=", "..."]
        );
        let html = "<!-- <p a> --><p :id=\"i\" @click.stop=\"f\" @click.away=\"g\" v-on:keydown.enter=h (click)=\"k\" [attr.role]=r \
                    for=\"{{ x }}\" hidden><p v-bind=\"$attrs\"><html {{ a }}>";
        let want = [
            "id=i*",
            "onclick=f*",
            "onkeydown=h*",
            "onclick=k*",
            "role=r*",
            "for={{ x }}*",
            "hidden=",
            "...",
            "a=",
            "...",
        ];
        assert_eq!(list("h", html).iter().filter(|a| *a != "}}=").collect::<Vec<_>>(), want.iter().collect::<Vec<_>>());
    }
}
