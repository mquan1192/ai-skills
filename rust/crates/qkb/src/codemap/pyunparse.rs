//! `ast.unparse` of an expression, as Python 3.13 prints it.

use super::pyast::{E, Gen, Param, Params, Part};
use qlib::text;

// `ast._Precedence`
const NAMED: u8 = 1;
const TUPLE: u8 = 2;
const YIELD: u8 = 3;
const TEST: u8 = 4;
const OR: u8 = 5;
const AND: u8 = 6;
const NOT: u8 = 7;
const CMP: u8 = 8;
const EXPR: u8 = 9;
const FACTOR: u8 = 15;
const POWER: u8 = 16;
const AWAIT: u8 = 17;
const ATOM: u8 = 18;

fn binary_level(op: &str) -> u8 {
    match op {
        "|" => EXPR,
        "^" => 10,
        "&" => 11,
        "<<" | ">>" => 12,
        "+" | "-" => 13,
        "**" => POWER,
        _ => 14,
    }
}

/// `ast.unparse(e)`.
pub fn unparse(e: &E) -> String {
    let mut out = String::new();
    write(&mut out, e, TEST);
    out
}

/// Write `body` in brackets when the place asks for more than `own`.
fn group(out: &mut String, place: u8, own: u8, body: impl FnOnce(&mut String)) {
    let brackets = place > own;
    if brackets {
        out.push('(');
    }
    body(out);
    if brackets {
        out.push(')');
    }
}

fn list(out: &mut String, v: &[E]) {
    for (k, e) in v.iter().enumerate() {
        if k > 0 {
            out.push_str(", ");
        }
        write(out, e, TEST);
    }
}

/// `items_view`: one item gets a comma.
fn items_view(out: &mut String, v: &[E]) {
    list(out, v);
    if v.len() == 1 {
        out.push(',');
    }
}

fn write(out: &mut String, e: &E, place: u8) {
    match e {
        E::Name(n) => out.push_str(n),
        E::Const(c) => out.push_str(c),
        E::Num(n) => out.push_str(&number(n)),
        E::Str { value, u } => {
            if *u {
                out.push('u');
            }
            out.push_str(&repr(value));
        }
        E::Bytes(b) => out.push_str(&repr_bytes(b)),
        E::Joined(parts) => out.push_str(&joined(parts)),
        E::Tuple(v) => {
            if v.is_empty() {
                out.push_str("()");
            } else {
                group(out, place, TUPLE, |o| items_view(o, v));
            }
        }
        E::List(v) => {
            out.push('[');
            list(out, v);
            out.push(']');
        }
        E::Set(v) => {
            out.push('{');
            list(out, v);
            out.push('}');
        }
        E::Dict(v) => {
            out.push('{');
            for (k, (key, value)) in v.iter().enumerate() {
                if k > 0 {
                    out.push_str(", ");
                }
                if let Some(key) = key {
                    write(out, key, TEST);
                    out.push_str(": ");
                    write(out, value, TEST);
                } else {
                    out.push_str("**");
                    write(out, value, EXPR);
                }
            }
            out.push('}');
        }
        E::Comp { open, elt, value, gens } => {
            out.push_str(open);
            write(out, elt, TEST);
            if let Some(v) = value {
                out.push_str(": ");
                write(out, v, TEST);
            }
            for g in gens {
                generator(out, g);
            }
            out.push(match *open {
                "(" => ')',
                "[" => ']',
                _ => '}',
            });
        }
        E::IfExp { body, test, orelse } => group(out, place, TEST, |o| {
            write(o, body, TEST + 1);
            o.push_str(" if ");
            write(o, test, TEST + 1);
            o.push_str(" else ");
            write(o, orelse, TEST);
        }),
        E::Unary(op, x) => {
            let own = if *op == "not" { NOT } else { FACTOR };
            group(out, place, own, |o| {
                o.push_str(op);
                if own == NOT {
                    o.push(' ');
                }
                write(o, x, own);
            });
        }
        E::Bin(a, op, b) => {
            let own = binary_level(op);
            let (left, right) = if own == POWER { (own + 1, own) } else { (own, own + 1) };
            group(out, place, own, |o| {
                write(o, a, left);
                o.push(' ');
                o.push_str(op);
                o.push(' ');
                write(o, b, right);
            });
        }
        E::Compare(a, rest) => group(out, place, CMP, |o| {
            write(o, a, CMP + 1);
            for (op, x) in rest {
                o.push(' ');
                o.push_str(op);
                o.push(' ');
                write(o, x, CMP + 1);
            }
        }),
        E::Bool(op, v) => {
            let own = if *op == "or" { OR } else { AND };
            group(out, place, own, |o| {
                // each value asks for one level more than the one before it
                for (k, x) in v.iter().enumerate() {
                    if k > 0 {
                        o.push(' ');
                        o.push_str(op);
                        o.push(' ');
                    }
                    write(o, x, own.saturating_add(u8::try_from(k + 1).unwrap_or(ATOM)).min(ATOM));
                }
            });
        }
        E::Attr(x, name) => {
            write(out, x, ATOM);
            let int = match &**x {
                E::Num(n) => is_int(n),
                E::Const(c) => matches!(*c, "True" | "False"),
                _ => false,
            };
            if int {
                out.push(' ');
            }
            out.push('.');
            out.push_str(name);
        }
        E::Call { func, args, keywords } => {
            write(out, func, ATOM);
            out.push('(');
            list(out, args);
            for (k, (name, value)) in keywords.iter().enumerate() {
                if k > 0 || !args.is_empty() {
                    out.push_str(", ");
                }
                match name {
                    Some(n) => {
                        out.push_str(n);
                        out.push('=');
                    }
                    None => out.push_str("**"),
                }
                write(out, value, TEST);
            }
            out.push(')');
        }
        E::Subscript(x, index) => {
            write(out, x, ATOM);
            out.push('[');
            match &**index {
                E::Tuple(v) if !v.is_empty() => items_view(out, v),
                other => write(out, other, TEST),
            }
            out.push(']');
        }
        E::Slice(lower, upper, step) => {
            if let Some(x) = lower {
                write(out, x, TEST);
            }
            out.push(':');
            if let Some(x) = upper {
                write(out, x, TEST);
            }
            if let Some(x) = step {
                out.push(':');
                write(out, x, TEST);
            }
        }
        E::Starred(x) => {
            out.push('*');
            write(out, x, EXPR);
        }
        E::Lambda(p, body) => group(out, place, TEST, |o| {
            o.push_str("lambda");
            let p = params(p);
            if !p.is_empty() {
                o.push(' ');
                o.push_str(&p);
            }
            o.push_str(": ");
            write(o, body, TEST);
        }),
        E::Named(a, b) => group(out, place, NAMED, |o| {
            write(o, a, ATOM);
            o.push_str(" := ");
            write(o, b, ATOM);
        }),
        E::Await(x) => group(out, place, AWAIT, |o| {
            o.push_str("await ");
            write(o, x, ATOM);
        }),
        E::Yield(x) => group(out, place, YIELD, |o| {
            o.push_str("yield");
            if let Some(x) = x {
                o.push(' ');
                write(o, x, ATOM);
            }
        }),
        E::YieldFrom(x) => group(out, place, YIELD, |o| {
            o.push_str("yield from ");
            write(o, x, ATOM);
        }),
    }
}

fn generator(out: &mut String, g: &Gen) {
    out.push_str(if g.is_async { " async for " } else { " for " });
    write(out, &g.target, TUPLE);
    out.push_str(" in ");
    write(out, &g.iter, TEST + 1);
    for x in &g.ifs {
        out.push_str(" if ");
        write(out, x, TEST + 1);
    }
}

/// `visit_arguments`: the parameters of a lambda, with their defaults.
fn params(p: &Params) -> String {
    let one = |x: &Param| match &x.default {
        Some(d) => format!("{}={}", x.name, unparse(d)),
        None => x.name.clone(),
    };
    let mut v: Vec<String> = p.args.iter().map(one).collect();
    if p.posonly > 0 {
        v.insert(p.posonly, "/".into());
    }
    match &p.vararg {
        Some(x) => v.push(format!("*{}", x.name)),
        None if !p.kwonly.is_empty() => v.push("*".into()),
        None => {}
    }
    v.extend(p.kwonly.iter().map(one));
    if let Some(x) = &p.kwarg {
        v.push(format!("**{}", x.name));
    }
    v.join(", ")
}

// ---- numbers

fn is_int(n: &str) -> bool {
    let low = n.to_ascii_lowercase();
    low.starts_with("0x") || low.starts_with("0o") || low.starts_with("0b") || low.bytes().all(|b| b.is_ascii_digit() || b == b'_')
}

/// `repr` of the value of a number literal.
fn number(n: &str) -> String {
    let low = n.to_ascii_lowercase().replace('_', "");
    if is_int(&low) {
        return match low.get(..2) {
            Some("0x") => decimal(&low, 16),
            Some("0o") => decimal(&low, 8),
            Some("0b") => decimal(&low, 2),
            _ => {
                let t = low.trim_start_matches('0');
                if t.is_empty() { "0".into() } else { t.to_owned() }
            }
        };
    }
    let float = |s: &str| {
        let x: f64 = s.parse().unwrap_or(0.0);
        if x.is_infinite() { "1e309".to_owned() } else { text::py_str_f64(x) }
    };
    match low.strip_suffix('j') {
        Some(im) => {
            let s = float(im);
            format!("{}j", s.strip_suffix(".0").unwrap_or(&s))
        }
        None => float(&low),
    }
}

/// The digits after the two-character prefix, from `radix` to decimal, any length.
fn decimal(s: &str, radix: u32) -> String {
    const BASE: u64 = 1_000_000_000;
    let mut limbs: Vec<u64> = vec![0]; // lowest first
    for d in s.chars().skip(2).filter_map(|c| c.to_digit(radix)) {
        let mut carry = u64::from(d);
        for l in &mut limbs {
            let v = *l * u64::from(radix) + carry;
            *l = v % BASE;
            carry = v / BASE;
        }
        if carry > 0 {
            limbs.push(carry);
        }
    }
    let mut out = limbs.pop().unwrap_or(0).to_string();
    for l in limbs.iter().rev() {
        out.push_str(&format!("{l:09}"));
    }
    out
}

// ---- strings

/// `repr` of a string given as code points (a lone surrogate prints as `\udXXX`).
fn repr(v: &[u32]) -> String {
    let has = |c: char| v.contains(&(c as u32));
    let quote = if has('\'') && !has('"') { '"' } else { '\'' };
    let mut out = String::from(quote);
    for x in v {
        match char::from_u32(*x) {
            None => out.push_str(&format!("\\u{x:04x}")),
            Some(c) if c == quote => {
                out.push('\\');
                out.push(c);
            }
            Some(c @ ('\'' | '"')) => out.push(c),
            Some(c) => {
                let r = text::repr(c.encode_utf8(&mut [0; 4]));
                out.push_str(r.get(1..r.len() - 1).unwrap_or(""));
            }
        }
    }
    out.push(quote);
    out
}

fn repr_bytes(b: &[u8]) -> String {
    let quote = if b.contains(&b'\'') && !b.contains(&b'"') { b'"' } else { b'\'' };
    let mut out = format!("b{}", char::from(quote));
    for x in b {
        match x {
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            x if *x == quote => {
                out.push('\\');
                out.push(char::from(*x));
            }
            0x20..=0x7e => out.push(char::from(*x)),
            x => out.push_str(&format!("\\x{x:02x}")),
        }
    }
    out.push(char::from(quote));
    out
}

const QUOTES: [&str; 4] = ["'", "\"", "\"\"\"", "'''"];

fn points(s: &str) -> Vec<u32> {
    s.chars().map(u32::from).collect()
}

/// The text of the parts of an f-string (`_write_fstring_inner`).
fn fstring_inner(out: &mut String, parts: &[Part], in_spec: bool) {
    for p in parts {
        match p {
            Part::Text(t) => {
                for c in t.iter().map(|x| char::from_u32(*x).unwrap_or('\u{fffd}')) {
                    match c {
                        '{' => out.push_str("{{"),
                        '}' => out.push_str("}}"),
                        '\\' | '\'' | '"' if in_spec => {
                            out.push('\\');
                            out.push(c);
                        }
                        '\n' if in_spec => out.push_str("\\n"),
                        c => out.push(c),
                    }
                }
            }
            Part::Field { value, conv, spec } => {
                out.push('{');
                let mut inner = String::new();
                write(&mut inner, value, TEST + 1);
                if inner.starts_with('{') {
                    out.push(' ');
                }
                out.push_str(&inner);
                if let Some(c) = conv {
                    out.push('!');
                    out.push(*c);
                }
                if let Some(s) = spec {
                    out.push(':');
                    fstring_inner(out, s, true);
                }
                out.push('}');
            }
        }
    }
}

/// `_str_literal_helper` with `escape_special_whitespace`: the text and the quotes that can go around it.
fn str_literal(s: &str, quotes: &[&'static str]) -> (String, Vec<&'static str>) {
    let mut escaped = String::new();
    for c in s.chars() {
        if c == '\\' || !text::is_printable(c) {
            let r = text::repr(c.encode_utf8(&mut [0; 4]));
            escaped.push_str(r.get(1..r.len() - 1).unwrap_or(""));
        } else {
            escaped.push(c);
        }
    }
    let mut fit: Vec<&'static str> = quotes.iter().copied().filter(|q| !escaped.contains(q)).collect();
    if fit.is_empty() {
        let r = repr(&points(s));
        let first = r.get(..1).unwrap_or("'");
        let q = quotes.iter().copied().find(|q| q.contains(first)).unwrap_or(if first == "\"" { "\"" } else { "'" });
        return (r.get(1..r.len() - 1).unwrap_or("").to_owned(), vec![q]);
    }
    if let Some(last) = escaped.chars().last() {
        fit.sort_by_key(|q| q.starts_with(last));
        if fit.first().is_some_and(|q| q.starts_with(last)) {
            escaped.pop();
            escaped.push('\\');
            escaped.push(last);
        }
    }
    (escaped, fit)
}

/// `visit_JoinedStr`.
fn joined(parts: &[Part]) -> String {
    let raw: Vec<(String, bool)> = parts
        .iter()
        .map(|p| {
            let mut s = String::new();
            fstring_inner(&mut s, std::slice::from_ref(p), false);
            (s, matches!(p, Part::Text(_)))
        })
        .collect();
    let mut quotes: Vec<&'static str> = QUOTES.to_vec();
    let mut body = String::new();
    for (value, constant) in &raw {
        if *constant {
            let (text, fit) = str_literal(value, &quotes);
            if !fit.iter().any(|q| quotes.contains(q)) {
                return joined_repr(&raw);
            }
            quotes = fit;
            body.push_str(&text);
        } else {
            if value.contains('\n') {
                quotes.retain(|q| q.len() == 3);
            }
            let fit: Vec<&'static str> = quotes.iter().copied().filter(|q| !value.contains(q)).collect();
            if !fit.is_empty() {
                quotes = fit;
            }
            body.push_str(value);
        }
    }
    let q = quotes.first().copied().unwrap_or("'''");
    format!("f{q}{body}{q}")
}

/// No quote fits every part: `repr` of the constants, in `'''`.
fn joined_repr(raw: &[(String, bool)]) -> String {
    let mut body = String::new();
    for (value, constant) in raw {
        if *constant {
            let r = repr(&points(&format!("\"{value}")));
            body.push_str(r.get(2..r.len() - 1).unwrap_or(""));
        } else {
            body.push_str(value);
        }
    }
    format!("f'''{body}'''")
}
