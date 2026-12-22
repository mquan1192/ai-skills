//! `ast.parse` for the parts of the tree that `codemap` reads: definitions, imports, decorators, module constants.
//! Every statement and expression is parsed with the grammar of Python 3.13, because a file with one wrong statement
//! must fail as a whole (`codemap` then reads it line by line). Expressions print through `pyunparse`.

use super::pylex::{Bad, FPart, Kind, Res, Tok, tokens};

/// An expression. Names follow the classes of `ast`.
#[derive(Debug, Clone, PartialEq)]
pub enum E {
    Name(String),
    /// Source text of a number.
    Num(String),
    Str { value: Vec<u32>, u: bool },
    Bytes(Vec<u8>),
    Joined(Vec<Part>),
    /// `None`, `True`, `False`, `...`.
    Const(&'static str),
    Tuple(Vec<E>),
    List(Vec<E>),
    Set(Vec<E>),
    Dict(Vec<(Option<E>, E)>),
    Comp { open: &'static str, elt: Box<E>, value: Option<Box<E>>, gens: Vec<Gen> },
    IfExp { body: Box<E>, test: Box<E>, orelse: Box<E> },
    Unary(&'static str, Box<E>),
    Bin(Box<E>, &'static str, Box<E>),
    Compare(Box<E>, Vec<(&'static str, E)>),
    Bool(&'static str, Vec<E>),
    Attr(Box<E>, String),
    Call { func: Box<E>, args: Vec<E>, keywords: Vec<(Option<String>, E)> },
    Subscript(Box<E>, Box<E>),
    Slice(Option<Box<E>>, Option<Box<E>>, Option<Box<E>>),
    Starred(Box<E>),
    Lambda(Box<Params>, Box<E>),
    Named(Box<E>, Box<E>),
    Await(Box<E>),
    Yield(Option<Box<E>>),
    YieldFrom(Box<E>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gen {
    pub is_async: bool,
    pub target: E,
    pub iter: E,
    pub ifs: Vec<E>,
}

/// A part of an f-string.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Text(Vec<u32>),
    Field { value: E, conv: Option<char>, spec: Option<Vec<Part>> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub annotation: Option<E>,
    pub default: Option<E>,
}

/// `ast.arguments`; `args` starts with the `posonly` positional-only ones.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Params {
    pub args: Vec<Param>,
    pub posonly: usize,
    pub vararg: Option<Param>,
    pub kwonly: Vec<Param>,
    pub kwarg: Option<Param>,
}

/// A `def` or `class`. `begin` is the first line with its decorators.
#[derive(Debug, Clone, PartialEq)]
pub struct Def {
    pub name: String,
    pub is_async: bool,
    /// `None` for a class.
    pub params: Option<Params>,
    pub returns: Option<E>,
    pub bases: Vec<E>,
    pub decorators: Vec<E>,
    pub line: usize,
    pub begin: usize,
    pub end: usize,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Def(Box<Def>),
    /// An assignment with or without an annotation: the plain names among its targets.
    Assign { names: Vec<String>, line: usize, end: usize },
    /// `import a.b, c`.
    Import(Vec<String>),
    /// `from ..a import b`: the module with its dots.
    ImportFrom(String),
    /// Any other statement, with the statements inside it.
    Other(Vec<Stmt>),
}

/// Nested expressions or blocks; CPython gives up at a similar depth.
const MAX_DEPTH: usize = 3000;

const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or",
    "pass", "raise", "return", "try", "while", "with", "yield",
];

const AUG: [&str; 13] = ["+=", "-=", "*=", "/=", "//=", "%=", "@=", "&=", "|=", "^=", "<<=", ">>=", "**="];

/// Binary operators from loose to tight.
const BINARY: [&[&str]; 6] = [&["|"], &["^"], &["&"], &["<<", ">>"], &["+", "-"], &["*", "/", "//", "%", "@"]];

static END: Tok = Tok { kind: Kind::End, line: 0, end_line: 0 };

struct Parser<'a> {
    t: &'a [Tok],
    i: usize,
    depth: usize,
}

/// `ast.parse(source).body`.
pub fn parse(source: &str) -> Res<Vec<Stmt>> {
    let t = tokens(source)?;
    let mut p = Parser { t: &t, i: 0, depth: 0 };
    let mut body = Vec::new();
    while p.tok().kind != Kind::End {
        p.statement(&mut body)?;
    }
    Ok(body)
}

/// May `e` stand left of `=` (`star` = `*x` is allowed)?
fn is_target(e: &E, star: bool) -> bool {
    match e {
        E::Name(_) | E::Attr(..) | E::Subscript(..) => true,
        E::Tuple(v) | E::List(v) => v.iter().all(|x| is_target(x, star)),
        E::Starred(x) => star && !matches!(**x, E::Starred(_)) && is_target(x, star),
        _ => false,
    }
}

fn is_single_target(e: &E) -> bool {
    matches!(e, E::Name(_) | E::Attr(..) | E::Subscript(..))
}

impl<'a> Parser<'a> {
    fn tok(&self) -> &'a Tok {
        self.t.get(self.i).unwrap_or(&END)
    }
    fn peek(&self, k: usize) -> &'a Tok {
        self.t.get(self.i + k).unwrap_or(&END)
    }
    fn is_op(&self, op: &str) -> bool {
        matches!(self.tok().kind, Kind::Op(o) if o == op)
    }
    fn is_word(&self, w: &str) -> bool {
        matches!(&self.tok().kind, Kind::Name(n) if n == w)
    }
    fn op(&mut self, op: &str) -> bool {
        let hit = self.is_op(op);
        self.i += usize::from(hit);
        hit
    }
    fn word(&mut self, w: &str) -> bool {
        let hit = self.is_word(w);
        self.i += usize::from(hit);
        hit
    }
    fn need_op(&mut self, op: &str) -> Res<()> {
        if self.op(op) { Ok(()) } else { Err(Bad) }
    }
    fn need_word(&mut self, w: &str) -> Res<()> {
        if self.word(w) { Ok(()) } else { Err(Bad) }
    }
    fn kind(&mut self, k: &Kind) -> bool {
        let hit = self.tok().kind == *k;
        self.i += usize::from(hit);
        hit
    }
    /// A name that is no keyword.
    fn name(&mut self) -> Res<String> {
        match &self.tok().kind {
            Kind::Name(n) if !KEYWORDS.contains(&n.as_str()) => {
                self.i += 1;
                Ok(n.clone())
            }
            _ => Err(Bad),
        }
    }
    fn at_name(&self, k: usize) -> bool {
        matches!(&self.peek(k).kind, Kind::Name(n) if !KEYWORDS.contains(&n.as_str()))
    }
    /// Line of the last token taken that is not a line end or an indentation.
    fn end_line(&self) -> usize {
        let done = self.t.get(..self.i).unwrap_or_default();
        let last = done.iter().rev().find(|t| !matches!(t.kind, Kind::Newline | Kind::Indent | Kind::Dedent));
        last.map_or(0, |t| t.end_line)
    }
    fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> Res<T>) -> Res<T> {
        if self.depth >= MAX_DEPTH {
            return Err(Bad);
        }
        self.depth += 1;
        let r = f(self);
        self.depth -= 1;
        r
    }

    // ---- statements

    fn statement(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        self.nested(|p| p.statement_inner(out))
    }

    fn statement_inner(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        let word = match &self.tok().kind {
            Kind::Name(n) => n.as_str(),
            Kind::Op("@") => "@",
            _ => "",
        };
        let mut inner = Vec::new();
        match word {
            "def" | "class" | "@" => {
                out.push(self.definition()?);
                return Ok(());
            }
            "async" if matches!(&self.peek(1).kind, Kind::Name(n) if n == "def") => {
                out.push(self.definition()?);
                return Ok(());
            }
            "async" => {
                self.i += 1;
                match &self.tok().kind {
                    Kind::Name(n) if n == "for" => self.for_statement(&mut inner)?,
                    Kind::Name(n) if n == "with" => self.with_statement(&mut inner)?,
                    _ => return Err(Bad),
                }
            }
            "for" => self.for_statement(&mut inner)?,
            "with" => self.with_statement(&mut inner)?,
            "if" => {
                self.i += 1;
                self.named_expression()?;
                self.block(&mut inner)?;
                while self.word("elif") {
                    self.named_expression()?;
                    self.block(&mut inner)?;
                }
                self.else_block(&mut inner)?;
            }
            "while" => {
                self.i += 1;
                self.named_expression()?;
                self.block(&mut inner)?;
                self.else_block(&mut inner)?;
            }
            "try" => self.try_statement(&mut inner)?,
            "match" => {
                let start = self.i;
                match self.match_head() {
                    Ok(()) => self.match_cases(&mut inner)?,
                    Err(Bad) => {
                        // `match` as a plain name
                        self.i = start;
                        return self.simple_statements(out);
                    }
                }
            }
            _ => return self.simple_statements(out),
        }
        out.push(Stmt::Other(inner));
        Ok(())
    }

    /// `:` and the statements of a block.
    fn block(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        self.need_op(":")?;
        if !self.kind(&Kind::Newline) {
            return self.simple_statements(out);
        }
        if !self.kind(&Kind::Indent) {
            return Err(Bad);
        }
        while !self.kind(&Kind::Dedent) {
            if self.tok().kind == Kind::End {
                return Err(Bad);
            }
            self.statement(out)?;
        }
        Ok(())
    }

    fn else_block(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        if self.word("else") { self.block(out) } else { Ok(()) }
    }

    fn definition(&mut self) -> Res<Stmt> {
        let mut decorators = Vec::new();
        let mut begin = usize::MAX;
        while self.op("@") {
            let from = self.i;
            let e = self.named_expression()?;
            begin = begin.min(self.start_line(from, &e));
            decorators.push(e);
            if !self.kind(&Kind::Newline) {
                return Err(Bad);
            }
        }
        let line = self.tok().line;
        let is_async = self.word("async");
        let class = !is_async && self.word("class");
        if !class {
            self.need_word("def")?;
        }
        let name = self.name()?;
        self.type_params()?;
        let (mut params, mut returns, mut bases) = (None, None, Vec::new());
        if class {
            if self.op("(") {
                bases = self.call_args(false)?.0;
            }
        } else {
            self.need_op("(")?;
            params = Some(self.params(")", true)?);
            self.need_op(")")?;
            if self.op("->") {
                returns = Some(self.expression()?);
            }
        }
        let mut body = Vec::new();
        self.block(&mut body)?;
        let end = self.end_line();
        let begin = begin.min(line);
        Ok(Stmt::Def(Box::new(Def { name, is_async, params, returns, bases, decorators, line, begin, end, body })))
    }

    /// `lineno` of the expression that starts at token `from`: brackets that only group do not count.
    fn start_line(&self, from: usize, e: &E) -> usize {
        let mut from = from;
        if !matches!(e, E::Tuple(_) | E::Comp { open: "(", .. }) {
            let mut to = self.i.saturating_sub(1);
            while from < to && self.closing(from) == Some(to) {
                from += 1;
                to -= 1;
            }
        }
        self.t.get(from).map_or(0, |t| t.line)
    }

    /// Index of the bracket that closes the `(` at `open`.
    fn closing(&self, open: usize) -> Option<usize> {
        if self.t.get(open)?.kind != Kind::Op("(") {
            return None;
        }
        let mut depth = 0usize;
        for (k, t) in self.t.iter().enumerate().skip(open) {
            match t.kind {
                Kind::Op("(" | "[" | "{") => depth += 1,
                Kind::Op(")" | "]" | "}") => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(k);
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn type_params(&mut self) -> Res<()> {
        if !self.op("[") {
            return Ok(());
        }
        loop {
            let star = self.op("*");
            let plain = !star && !self.op("**");
            self.name()?;
            if plain && self.op(":") {
                self.expression()?;
            }
            if self.op("=") {
                if star { self.star_expression()? } else { self.expression()? };
            }
            if self.op("]") {
                return Ok(());
            }
            self.need_op(",")?;
            if self.op("]") {
                return Ok(());
            }
        }
    }

    fn for_statement(&mut self, inner: &mut Vec<Stmt>) -> Res<()> {
        self.need_word("for")?;
        self.star_targets()?;
        self.need_word("in")?;
        self.star_expressions()?;
        self.block(inner)?;
        self.else_block(inner)
    }

    fn with_statement(&mut self, inner: &mut Vec<Stmt>) -> Res<()> {
        self.need_word("with")?;
        let start = self.i;
        if self.op("(") && self.with_items(true).is_ok() && self.op(")") && self.is_op(":") {
            return self.block(inner);
        }
        self.i = start;
        self.with_items(false)?;
        self.block(inner)
    }

    fn with_items(&mut self, bracket: bool) -> Res<()> {
        loop {
            self.expression()?;
            if self.word("as") {
                self.star_target()?;
            }
            if !self.op(",") || (bracket && self.is_op(")")) {
                return Ok(());
            }
        }
    }

    fn try_statement(&mut self, inner: &mut Vec<Stmt>) -> Res<()> {
        self.need_word("try")?;
        self.block(inner)?;
        let mut star = None;
        while self.word("except") {
            let group = self.op("*");
            if star.is_some_and(|s| s != group) {
                return Err(Bad);
            }
            star = Some(group);
            if group || !self.is_op(":") {
                self.expression()?;
                if self.word("as") {
                    self.name()?;
                }
            }
            self.block(inner)?;
        }
        if star.is_some() {
            self.else_block(inner)?;
        }
        if self.word("finally") {
            return self.block(inner);
        }
        if star.is_some() { Ok(()) } else { Err(Bad) }
    }

    /// `match subject:` up to the first `case`.
    fn match_head(&mut self) -> Res<()> {
        self.need_word("match")?;
        self.star_named_list(":")?;
        self.need_op(":")?;
        if self.kind(&Kind::Newline) && self.kind(&Kind::Indent) && self.is_word("case") { Ok(()) } else { Err(Bad) }
    }

    fn match_cases(&mut self, inner: &mut Vec<Stmt>) -> Res<()> {
        while !self.kind(&Kind::Dedent) {
            self.need_word("case")?;
            if self.is_op(":") || self.is_word("if") {
                return Err(Bad);
            }
            self.patterns(None)?;
            if self.word("if") {
                self.named_expression()?;
            }
            self.block(inner)?;
        }
        Ok(())
    }

    /// Patterns with commas up to `close` (`None` = the `:` or `if` of a case). `*x` alone needs `[…]` or a comma.
    fn patterns(&mut self, close: Option<&str>) -> Res<()> {
        let (mut starred, mut comma) = (false, false);
        while !close.map_or_else(|| self.is_op(":") || self.is_word("if"), |c| self.is_op(c)) {
            if self.op("*") {
                self.name()?;
                starred = true;
            } else {
                self.pattern()?;
            }
            if !self.op(",") {
                break;
            }
            comma = true;
        }
        if starred && !comma && close != Some("]") { Err(Bad) } else { Ok(()) }
    }

    fn pattern(&mut self) -> Res<()> {
        self.nested(|p| {
            p.closed_pattern()?;
            while p.op("|") {
                p.closed_pattern()?;
            }
            if p.word("as") && p.name()? == "_" {
                return Err(Bad);
            }
            Ok(())
        })
    }

    fn closed_pattern(&mut self) -> Res<()> {
        if self.op("(") {
            self.patterns(Some(")"))?;
            return self.need_op(")");
        }
        if self.op("[") {
            self.patterns(Some("]"))?;
            return self.need_op("]");
        }
        if self.op("{") {
            while !self.op("}") {
                if self.op("**") {
                    self.name()?;
                    self.op(",");
                    return self.need_op("}");
                } else {
                    self.pattern_value()?;
                    self.need_op(":")?;
                    self.pattern()?;
                }
                if !self.op(",") {
                    return self.need_op("}");
                }
            }
            return Ok(());
        }
        if !self.pattern_value()? || !self.op("(") {
            return Ok(());
        }
        let mut keyword = false;
        while !self.op(")") {
            if self.at_name(0) && self.peek(1).kind == Kind::Op("=") {
                self.i += 2;
                keyword = true;
            } else if keyword {
                return Err(Bad);
            }
            self.pattern()?;
            if !self.op(",") {
                return self.need_op(")");
            }
        }
        Ok(())
    }

    /// A literal, a name or a dotted name; true for a name.
    fn pattern_value(&mut self) -> Res<bool> {
        if self.at_name(0) {
            self.name()?;
            while self.op(".") {
                self.name()?;
            }
            return Ok(true);
        }
        let minus = self.op("-");
        match &self.tok().kind {
            Kind::Num(_) => {
                self.i += 1;
                if self.op("+") || self.op("-") {
                    match &self.tok().kind {
                        Kind::Num(n) if n.ends_with(['j', 'J']) => self.i += 1,
                        _ => return Err(Bad),
                    }
                }
            }
            Kind::Str { .. } | Kind::Bytes(_) | Kind::FStr(_) if !minus => {
                self.strings()?;
            }
            Kind::Name(n) if !minus && ["None", "True", "False"].contains(&n.as_str()) => self.i += 1,
            _ => return Err(Bad),
        }
        Ok(false)
    }

    fn simple_statements(&mut self, out: &mut Vec<Stmt>) -> Res<()> {
        loop {
            let s = self.simple_statement()?;
            out.push(s);
            let more = self.op(";");
            if self.kind(&Kind::Newline) {
                return Ok(());
            }
            if !more {
                return Err(Bad);
            }
        }
    }

    fn at_end(&self) -> bool {
        matches!(self.tok().kind, Kind::Newline | Kind::Op(";"))
    }

    fn simple_statement(&mut self) -> Res<Stmt> {
        let other = Ok(Stmt::Other(Vec::new()));
        let word = match &self.tok().kind {
            Kind::Name(n) => n.as_str(),
            _ => return self.assignment(),
        };
        match word {
            "pass" | "break" | "continue" => self.i += 1,
            "return" => {
                self.i += 1;
                if !self.at_end() {
                    self.star_expressions()?;
                }
            }
            "raise" => {
                self.i += 1;
                if !self.at_end() {
                    self.expression()?;
                    if self.word("from") {
                        self.expression()?;
                    }
                }
            }
            "global" | "nonlocal" => {
                self.i += 1;
                self.name()?;
                while self.op(",") {
                    self.name()?;
                }
            }
            "assert" => {
                self.i += 1;
                self.expression()?;
                if self.op(",") {
                    self.expression()?;
                }
            }
            "del" => {
                self.i += 1;
                loop {
                    if !is_target(&self.binary(0)?, false) {
                        return Err(Bad);
                    }
                    if !self.op(",") || self.at_end() {
                        break;
                    }
                }
            }
            "import" => {
                self.i += 1;
                let mut names = Vec::new();
                loop {
                    names.push(self.dotted_name()?);
                    if self.word("as") {
                        self.name()?;
                    }
                    if !self.op(",") {
                        return Ok(Stmt::Import(names));
                    }
                }
            }
            "from" => return self.import_from(),
            "type" if self.at_name(1) => {
                self.i += 1;
                self.name()?;
                self.type_params()?;
                self.need_op("=")?;
                self.expression()?;
            }
            _ => return self.assignment(),
        }
        other
    }

    fn dotted_name(&mut self) -> Res<String> {
        let mut s = self.name()?;
        while self.op(".") {
            s.push('.');
            s.push_str(&self.name()?);
        }
        Ok(s)
    }

    fn import_from(&mut self) -> Res<Stmt> {
        self.need_word("from")?;
        let mut module = String::new();
        loop {
            if self.op(".") {
                module.push('.');
            } else if self.op("...") {
                module.push_str("...");
            } else {
                break;
            }
        }
        if module.is_empty() || !self.is_word("import") {
            module.push_str(&self.dotted_name()?);
        }
        self.need_word("import")?;
        if !self.op("*") {
            let bracket = self.op("(");
            loop {
                self.name()?;
                if self.word("as") {
                    self.name()?;
                }
                if !self.op(",") || (bracket && self.is_op(")")) {
                    break;
                }
            }
            if bracket {
                self.need_op(")")?;
            }
        }
        Ok(Stmt::ImportFrom(module))
    }

    /// An assignment or an expression statement.
    fn assignment(&mut self) -> Res<Stmt> {
        let line = self.tok().line;
        let mut names = Vec::new();
        let mut e = self.yield_or_star()?;
        if self.op(":") {
            if !is_single_target(&e) {
                return Err(Bad);
            }
            if let E::Name(n) = e {
                names.push(n);
            }
            self.expression()?;
            if self.op("=") {
                self.yield_or_star()?;
            }
            return Ok(Stmt::Assign { names, line, end: self.end_line() });
        }
        if let Kind::Op(op) = self.tok().kind
            && AUG.contains(&op)
        {
            self.i += 1;
            if !is_single_target(&e) {
                return Err(Bad);
            }
            self.yield_or_star()?;
            return Ok(Stmt::Other(Vec::new()));
        }
        let mut assigned = false;
        while self.op("=") {
            assigned = true;
            if !is_target(&e, true) {
                return Err(Bad);
            }
            if let E::Name(n) = e {
                names.push(n);
            }
            e = self.yield_or_star()?;
        }
        if assigned { Ok(Stmt::Assign { names, line, end: self.end_line() }) } else { Ok(Stmt::Other(Vec::new())) }
    }

    // ---- expressions

    fn yield_or_star(&mut self) -> Res<E> {
        if self.is_word("yield") { self.yield_expr() } else { self.star_expressions() }
    }

    fn yield_expr(&mut self) -> Res<E> {
        self.need_word("yield")?;
        if self.word("from") {
            return Ok(E::YieldFrom(Box::new(self.expression()?)));
        }
        let stop = matches!(
            self.tok().kind,
            Kind::Newline | Kind::End | Kind::Op(";" | ")" | "=" | "]" | "}" | ":" | ",")
        );
        if stop { Ok(E::Yield(None)) } else { Ok(E::Yield(Some(Box::new(self.star_expressions()?)))) }
    }

    /// Can an expression start here? Decides about a comma at the end of a tuple.
    fn starts_expression(&self) -> bool {
        match &self.tok().kind {
            Kind::Name(n) => {
                !KEYWORDS.contains(&n.as_str()) || ["None", "True", "False", "not", "lambda", "await"].contains(&n.as_str())
            }
            Kind::Num(_) | Kind::Str { .. } | Kind::Bytes(_) | Kind::FStr(_) => true,
            Kind::Op(o) => ["(", "[", "{", "-", "+", "~", "...", "*"].contains(o),
            _ => false,
        }
    }

    fn star_expression(&mut self) -> Res<E> {
        if self.op("*") { Ok(E::Starred(Box::new(self.binary(0)?))) } else { self.expression() }
    }

    fn star_expressions(&mut self) -> Res<E> {
        let first = self.star_expression()?;
        if !self.is_op(",") {
            return Ok(first);
        }
        let mut v = vec![first];
        while self.op(",") && self.starts_expression() {
            v.push(self.star_expression()?);
        }
        Ok(E::Tuple(v))
    }

    fn star_target(&mut self) -> Res<E> {
        let e = if self.op("*") { E::Starred(Box::new(self.binary(0)?)) } else { self.binary(0)? };
        if is_target(&e, true) { Ok(e) } else { Err(Bad) }
    }

    fn star_targets(&mut self) -> Res<E> {
        let first = self.star_target()?;
        if !self.is_op(",") {
            return Ok(first);
        }
        let mut v = vec![first];
        while self.op(",") && self.starts_expression() {
            v.push(self.star_target()?);
        }
        Ok(E::Tuple(v))
    }

    fn named_expression(&mut self) -> Res<E> {
        if self.at_name(0) && self.peek(1).kind == Kind::Op(":=") {
            let name = self.name()?;
            self.i += 1;
            return Ok(E::Named(Box::new(E::Name(name)), Box::new(self.expression()?)));
        }
        self.expression()
    }

    fn star_named(&mut self) -> Res<E> {
        if self.is_op("*") { self.star_expression() } else { self.named_expression() }
    }

    /// The subject of `match`: a tuple needs a comma, `*x` alone is wrong.
    fn star_named_list(&mut self, close: &str) -> Res<E> {
        let first = self.star_named()?;
        if !self.is_op(",") {
            return if matches!(first, E::Starred(_)) { Err(Bad) } else { Ok(first) };
        }
        let mut v = vec![first];
        while self.op(",") && !self.is_op(close) {
            v.push(self.star_named()?);
        }
        Ok(E::Tuple(v))
    }

    fn expression(&mut self) -> Res<E> {
        self.nested(|p| {
            if p.word("lambda") {
                let params = p.params(":", false)?;
                p.need_op(":")?;
                return Ok(E::Lambda(Box::new(params), Box::new(p.expression()?)));
            }
            let body = p.or_test()?;
            if !p.word("if") {
                return Ok(body);
            }
            let test = p.or_test()?;
            p.need_word("else")?;
            let orelse = p.expression()?;
            Ok(E::IfExp { body: Box::new(body), test: Box::new(test), orelse: Box::new(orelse) })
        })
    }

    fn or_test(&mut self) -> Res<E> {
        let first = self.and_test()?;
        if !self.is_word("or") {
            return Ok(first);
        }
        let mut v = vec![first];
        while self.word("or") {
            v.push(self.and_test()?);
        }
        Ok(E::Bool("or", v))
    }

    fn and_test(&mut self) -> Res<E> {
        let first = self.not_test()?;
        if !self.is_word("and") {
            return Ok(first);
        }
        let mut v = vec![first];
        while self.word("and") {
            v.push(self.not_test()?);
        }
        Ok(E::Bool("and", v))
    }

    fn not_test(&mut self) -> Res<E> {
        if self.word("not") {
            return self.nested(|p| Ok(E::Unary("not", Box::new(p.not_test()?))));
        }
        let left = self.binary(0)?;
        let mut rest = Vec::new();
        while let Some(op) = self.comparison() {
            rest.push((op, self.binary(0)?));
        }
        if rest.is_empty() { Ok(left) } else { Ok(E::Compare(Box::new(left), rest)) }
    }

    fn comparison(&mut self) -> Option<&'static str> {
        if let Kind::Op(op) = self.tok().kind {
            if ["==", "!=", "<", "<=", ">", ">="].contains(&op) {
                self.i += 1;
                return Some(op);
            }
            return None;
        }
        if self.word("in") {
            return Some("in");
        }
        if self.word("is") {
            return Some(if self.word("not") { "is not" } else { "is" });
        }
        if self.is_word("not") && matches!(&self.peek(1).kind, Kind::Name(n) if n == "in") {
            self.i += 2;
            return Some("not in");
        }
        None
    }

    /// `bitwise_or` and tighter (`level` 0 = `|`).
    fn binary(&mut self, level: usize) -> Res<E> {
        let Some(ops) = BINARY.get(level) else { return self.unary() };
        let mut left = self.binary(level + 1)?;
        while let Kind::Op(op) = self.tok().kind {
            if !ops.contains(&op) {
                break;
            }
            self.i += 1;
            left = E::Bin(Box::new(left), op, Box::new(self.binary(level + 1)?));
        }
        Ok(left)
    }

    fn unary(&mut self) -> Res<E> {
        for op in ["-", "+", "~"] {
            if self.op(op) {
                return self.nested(|p| Ok(E::Unary(op, Box::new(p.unary()?))));
            }
        }
        let base = if self.word("await") { E::Await(Box::new(self.primary()?)) } else { self.primary()? };
        if self.op("**") {
            return self.nested(|p| Ok(E::Bin(Box::new(base), "**", Box::new(p.unary()?))));
        }
        Ok(base)
    }

    fn primary(&mut self) -> Res<E> {
        let mut e = self.nested(Self::atom)?;
        loop {
            if self.op(".") {
                e = E::Attr(Box::new(e), self.name()?);
            } else if self.op("(") {
                let (args, keywords) = self.call_args(true)?;
                e = E::Call { func: Box::new(e), args, keywords };
            } else if self.op("[") {
                e = E::Subscript(Box::new(e), Box::new(self.slices()?));
            } else {
                return Ok(e);
            }
        }
    }

    fn slices(&mut self) -> Res<E> {
        let first = self.slice()?;
        if !matches!(first, E::Starred(_)) && self.op("]") {
            return Ok(first);
        }
        let mut v = vec![first];
        while self.op(",") && !self.is_op("]") {
            v.push(self.slice()?);
        }
        self.need_op("]")?;
        Ok(E::Tuple(v))
    }

    fn slice(&mut self) -> Res<E> {
        if self.op("*") {
            return Ok(E::Starred(Box::new(self.expression()?)));
        }
        let mut lower = None;
        if !self.is_op(":") {
            let e = self.named_expression()?;
            if !self.is_op(":") {
                return Ok(e);
            }
            if matches!(e, E::Named(..)) {
                return Err(Bad);
            }
            lower = Some(Box::new(e));
        }
        self.need_op(":")?;
        let part = |p: &mut Self| -> Res<Option<Box<E>>> {
            if p.is_op(":") || p.is_op(",") || p.is_op("]") { Ok(None) } else { Ok(Some(Box::new(p.expression()?))) }
        };
        let upper = part(self)?;
        let step = if self.op(":") { part(self)? } else { None };
        Ok(E::Slice(lower, upper, step))
    }

    /// Arguments after `(`, up to and with `)`. `generator`: `f(x for x in y)` is allowed.
    #[allow(clippy::type_complexity)]
    fn call_args(&mut self, generator: bool) -> Res<(Vec<E>, Vec<(Option<String>, E)>)> {
        let (mut args, mut keywords) = (Vec::new(), Vec::new());
        let mut double = false;
        while !self.op(")") {
            if self.op("**") {
                keywords.push((None, self.expression()?));
                double = true;
            } else if self.op("*") {
                if double {
                    return Err(Bad);
                }
                args.push(E::Starred(Box::new(self.expression()?)));
            } else if self.at_name(0) && self.peek(1).kind == Kind::Op("=") {
                let name = self.name()?;
                self.i += 1;
                keywords.push((Some(name), self.expression()?));
            } else {
                if !keywords.is_empty() {
                    return Err(Bad);
                }
                let e = self.named_expression()?;
                if self.at_comprehension() {
                    if !generator || !args.is_empty() {
                        return Err(Bad);
                    }
                    let gens = self.generators()?;
                    self.need_op(")")?;
                    args.push(E::Comp { open: "(", elt: Box::new(e), value: None, gens });
                    return Ok((args, keywords));
                }
                args.push(e);
            }
            if !self.op(",") {
                self.need_op(")")?;
                break;
            }
            if self.is_op(",") {
                return Err(Bad);
            }
        }
        Ok((args, keywords))
    }

    fn at_comprehension(&self) -> bool {
        self.is_word("for") || (self.is_word("async") && matches!(&self.peek(1).kind, Kind::Name(n) if n == "for"))
    }

    fn generators(&mut self) -> Res<Vec<Gen>> {
        let mut gens = Vec::new();
        while self.at_comprehension() {
            let is_async = self.word("async");
            self.need_word("for")?;
            let target = self.star_targets()?;
            self.need_word("in")?;
            let iter = self.or_test()?;
            let mut ifs = Vec::new();
            while self.word("if") {
                ifs.push(self.or_test()?);
            }
            gens.push(Gen { is_async, target, iter, ifs });
        }
        Ok(gens)
    }

    fn atom(&mut self) -> Res<E> {
        match &self.tok().kind {
            Kind::Name(n) => {
                for c in ["None", "True", "False"] {
                    if n == c {
                        self.i += 1;
                        return Ok(E::Const(c));
                    }
                }
                Ok(E::Name(self.name()?))
            }
            Kind::Num(n) => {
                self.i += 1;
                Ok(E::Num(n.clone()))
            }
            Kind::Str { .. } | Kind::Bytes(_) | Kind::FStr(_) => self.strings(),
            Kind::Op("...") => {
                self.i += 1;
                Ok(E::Const("..."))
            }
            Kind::Op("(") => {
                self.i += 1;
                self.round()
            }
            Kind::Op("[") => {
                self.i += 1;
                if self.op("]") {
                    return Ok(E::List(Vec::new()));
                }
                let first = self.star_named()?;
                self.items(first, "[", "]")
            }
            Kind::Op("{") => {
                self.i += 1;
                self.curly()
            }
            _ => Err(Bad),
        }
    }

    /// After `(`: a tuple, a generator or a grouped expression.
    fn round(&mut self) -> Res<E> {
        if self.op(")") {
            return Ok(E::Tuple(Vec::new()));
        }
        if self.is_word("yield") {
            let e = self.yield_expr()?;
            self.need_op(")")?;
            return Ok(e);
        }
        let first = self.star_named()?;
        if self.op(")") {
            return if matches!(first, E::Starred(_)) { Err(Bad) } else { Ok(first) };
        }
        self.items(first, "(", ")")
    }

    /// The rest of a display after its first item: a comprehension, or more items up to `close`.
    fn items(&mut self, first: E, open: &'static str, close: &str) -> Res<E> {
        if self.at_comprehension() {
            if matches!(first, E::Starred(_)) {
                return Err(Bad);
            }
            let gens = self.generators()?;
            self.need_op(close)?;
            return Ok(E::Comp { open, elt: Box::new(first), value: None, gens });
        }
        let mut v = vec![first];
        while self.op(",") && !self.is_op(close) {
            v.push(self.star_named()?);
        }
        self.need_op(close)?;
        Ok(match open {
            "(" => E::Tuple(v),
            "[" => E::List(v),
            _ => E::Set(v),
        })
    }

    fn curly(&mut self) -> Res<E> {
        if self.op("}") {
            return Ok(E::Dict(Vec::new()));
        }
        let mut v = Vec::new();
        if !self.is_op("**") {
            let first = self.star_named()?;
            if !self.is_op(":") {
                return self.items(first, "{", "}");
            }
            if matches!(first, E::Starred(_) | E::Named(..)) {
                return Err(Bad);
            }
            self.need_op(":")?;
            let value = self.expression()?;
            if self.at_comprehension() {
                let gens = self.generators()?;
                self.need_op("}")?;
                return Ok(E::Comp { open: "{", elt: Box::new(first), value: Some(Box::new(value)), gens });
            }
            v.push((Some(first), value));
            if !self.op(",") {
                self.need_op("}")?;
                return Ok(E::Dict(v));
            }
        }
        while !self.op("}") {
            if self.op("**") {
                v.push((None, self.binary(0)?));
            } else {
                let key = self.expression()?;
                self.need_op(":")?;
                v.push((Some(key), self.expression()?));
            }
            if !self.op(",") {
                self.need_op("}")?;
                break;
            }
        }
        Ok(E::Dict(v))
    }

    /// Adjacent string literals.
    fn strings(&mut self) -> Res<E> {
        let mut parts: Vec<Part> = Vec::new();
        let mut bytes: Option<Vec<u8>> = None;
        let (mut text, mut formatted, mut kind_u) = (false, false, None);
        loop {
            match &self.tok().kind {
                Kind::Str { value, u } => {
                    text = true;
                    kind_u.get_or_insert(*u);
                    add_text(&mut parts, value);
                }
                Kind::Bytes(b) => bytes.get_or_insert_default().extend(b),
                Kind::FStr(f) => {
                    formatted = true;
                    for p in self.fparts(f)? {
                        match p {
                            Part::Text(t) => add_text(&mut parts, &t),
                            field => parts.push(field),
                        }
                    }
                }
                _ => break,
            }
            self.i += 1;
        }
        if let Some(b) = bytes {
            return if text || formatted { Err(Bad) } else { Ok(E::Bytes(b)) };
        }
        if formatted {
            return Ok(E::Joined(parts));
        }
        let value = parts.into_iter().flat_map(|p| if let Part::Text(t) = p { t } else { Vec::new() }).collect();
        Ok(E::Str { value, u: kind_u == Some(true) })
    }

    fn fparts(&self, f: &[FPart]) -> Res<Vec<Part>> {
        let mut out = Vec::new();
        for p in f {
            match p {
                FPart::Text(t) => add_text(&mut out, t),
                FPart::Field { toks, conv, spec } => {
                    let mut sub = Parser { t: toks, i: 0, depth: self.depth + 1 };
                    if sub.depth >= MAX_DEPTH {
                        return Err(Bad);
                    }
                    let value = sub.yield_or_star()?;
                    if sub.i != toks.len() {
                        return Err(Bad);
                    }
                    let spec = spec.as_ref().map(|s| self.fparts(s)).transpose()?;
                    out.push(Part::Field { value, conv: *conv, spec });
                }
            }
        }
        Ok(out)
    }

    /// Parameters up to `close` (left in place). `annotated`: a `def`, not a `lambda`.
    fn params(&mut self, close: &str, annotated: bool) -> Res<Params> {
        let mut p = Params::default();
        let (mut star, mut default_seen) = (false, false);
        while !self.is_op(close) {
            if p.kwarg.is_some() {
                return Err(Bad);
            }
            if self.op("/") {
                if star || p.posonly > 0 || p.args.is_empty() {
                    return Err(Bad);
                }
                p.posonly = p.args.len();
            } else if self.op("**") {
                if star && p.vararg.is_none() && p.kwonly.is_empty() {
                    return Err(Bad);
                }
                p.kwarg = Some(self.param(annotated, false, false)?);
            } else if self.op("*") {
                if star {
                    return Err(Bad);
                }
                star = true;
                if self.is_op(",") {
                    if !self.at_name(1) {
                        return Err(Bad);
                    }
                } else {
                    p.vararg = Some(self.param(annotated, false, true)?);
                }
            } else {
                let one = self.param(annotated, true, false)?;
                if star {
                    p.kwonly.push(one);
                } else {
                    if default_seen && one.default.is_none() {
                        return Err(Bad);
                    }
                    default_seen |= one.default.is_some();
                    p.args.push(one);
                }
            }
            if !self.op(",") {
                break;
            }
        }
        if self.is_op(close) { Ok(p) } else { Err(Bad) }
    }

    fn param(&mut self, annotated: bool, default: bool, star: bool) -> Res<Param> {
        let name = self.name()?;
        let mut annotation = None;
        if annotated && self.op(":") {
            annotation = Some(if star { self.star_expression()? } else { self.expression()? });
        }
        let default = if default && self.op("=") { Some(self.expression()?) } else { None };
        Ok(Param { name, annotation, default })
    }
}

fn add_text(parts: &mut Vec<Part>, t: &[u32]) {
    if t.is_empty() {
        return;
    }
    if let Some(Part::Text(last)) = parts.last_mut() {
        last.extend(t);
    } else {
        parts.push(Part::Text(t.to_vec()));
    }
}
